// تصدير التقارير لملفات Excel (.xlsx) — مشترك بين الواجهتين.
//
// الشكل مأخوذ من قواعد تنسيق «نظام الأتمتة والمعالجة المجمعة»:
// ألوان هادئة (شريط تاريخ أزرق رمادي، عناوين أقسام أزرق فولاذي، رؤوس أعمدة أزرق فاتح،
// تظليل صفوف متبادل، عمود رصيد كريمي، إجمالي أخضر مريمي)، حدود رفيعة على كل خلية،
// أرقام بفاصلة آلاف من غير كسور، عرض أعمدة محسوب من المحتوى، وإعداد طباعة يلائم العرض في صفحة واحدة.

use chrono::NaiveDate;
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook, Worksheet, XlsxError};

use crate::model::{Db, ALL_TR, OTHER_TR};
use crate::stock::StockRow;
use crate::treasury::{statement_data, Stmt};

// ====================== ثيم التقرير ======================
const DATE_FILL: u32 = 0xE8EEF4; // شريط التاريخ
const DATE_FONT: u32 = 0x1F3547;
const TITLE_FILL: u32 = 0x4A6B82; // عناوين الأقسام
const TITLE_FONT: u32 = 0xFFFFFF;
const HEAD_FILL: u32 = 0xDCE6EE; // رؤوس الأعمدة
const HEAD_FONT: u32 = 0x1F3547;
const ROW_A: u32 = 0xFFFFFF; // الصفوف الفردية
const ROW_B: u32 = 0xF4F7FA; // الصفوف الزوجية
const TOTAL_FILL: u32 = 0xE4EEE7;
const TOTAL_FONT: u32 = 0x1E3D2B;
const BAL_FILL: u32 = 0xFFF8E1; // عمود الرصيد
const TEXT_FONT: u32 = 0x2D3748;
const NEG_FONT: u32 = 0xB03A2E; // الأرقام السالبة
const BORDER: u32 = 0xCBD5DE;

const TITLE_REDUCTION: f64 = 7.0; // تصغير خط العناوين الرئيسية (بالنقاط)
const MIN_TITLE_SIZE: f64 = 8.0;
const NOTES_MAX_PX: f64 = 360.0; // أقصى عرض لعمود الملاحظات
const EXTRA_PADDING_PX: f64 = 10.0; // 5 بكسل يمين + 5 بكسل يسار
const INNER_MARGIN_PX: f64 = 4.0; // هامش إكسل الداخلي
const NUM_FMT: &str = "#,##0";
// تقدير عرض الحروف في السكربت تقريبي لأنه بيعتمد على AutoFit بتاع إكسل بعد كده؛
// إحنا بنكتب العرض النهائي في الملف، فبنزوّد هامش أمان بسيط عشان النص ما يتقصّش.
const WIDTH_SAFETY: f64 = 1.12;

// ====================== الخطوط ======================
fn seg(size: f64) -> Format {
    Format::new().set_font_name("Segoe UI").set_font_size(size)
}

fn title_font(size: f64) -> Format {
    let s = (size - TITLE_REDUCTION).max(MIN_TITLE_SIZE);
    Format::new()
        .set_font_name("justagain DIN")
        .set_font_size(s)
        .set_bold()
        .set_font_color(Color::RGB(TITLE_FONT))
        .set_background_color(Color::RGB(TITLE_FILL))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
}

fn bordered(f: Format) -> Format {
    f.set_border_top(FormatBorder::Thin)
        .set_border_bottom(FormatBorder::Thin)
        .set_border_left(FormatBorder::Thin)
        .set_border_right(FormatBorder::Thin)
        .set_border_top_color(Color::RGB(BORDER))
        .set_border_bottom_color(Color::RGB(BORDER))
        .set_border_left_color(Color::RGB(BORDER))
        .set_border_right_color(Color::RGB(BORDER))
}

// عنوان التقرير الكبير (كان 26 → 19)
fn f_page_title() -> Format {
    title_font(26.0)
}

// شريط قسم داخل التقرير المجمع (كان 14 → 8)
fn f_bar() -> Format {
    title_font(14.0)
}

// سطر التاريخ: نفس حجم المصدر، عريض، في النص، على شريط أزرق فاتح
fn f_date(size: f64) -> Format {
    seg(size)
        .set_bold()
        .set_font_color(Color::RGB(DATE_FONT))
        .set_background_color(Color::RGB(DATE_FILL))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
}

// سطر عادي (اسم الخزينة فوق الجدول) — من غير تعبئة
fn f_subtitle() -> Format {
    seg(9.0)
        .set_bold()
        .set_font_color(Color::RGB(DATE_FONT))
        .set_align(FormatAlign::Right)
        .set_align(FormatAlign::VerticalCenter)
}

fn f_head() -> Format {
    bordered(seg(9.0).set_bold())
        .set_font_color(Color::RGB(HEAD_FONT))
        .set_background_color(Color::RGB(HEAD_FILL))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
}

#[derive(Clone, Copy)]
enum Al {
    Center,
    Right,
}

fn align(a: Al) -> FormatAlign {
    match a {
        Al::Center => FormatAlign::Center,
        Al::Right => FormatAlign::Right,
    }
}

// خلية بيانات: تعبئة الصف (أو كريمي لعمود الرصيد)، نص عادي أو أحمر للسالبة، حد رفيع
fn f_data(a: Al, fill: u32, neg: bool, num: bool, wrap: bool) -> Format {
    let mut f = bordered(seg(9.0))
        .set_font_color(Color::RGB(if neg { NEG_FONT } else { TEXT_FONT }))
        .set_background_color(Color::RGB(fill))
        .set_align(align(a))
        .set_align(FormatAlign::VerticalCenter);
    if num {
        f = f.set_num_format(NUM_FMT);
    }
    if wrap {
        f = f.set_text_wrap();
    }
    f
}

fn f_total(a: Al, num: bool) -> Format {
    let mut f = bordered(seg(9.0).set_bold())
        .set_font_color(Color::RGB(TOTAL_FONT))
        .set_background_color(Color::RGB(TOTAL_FILL))
        .set_align(align(a))
        .set_align(FormatAlign::VerticalCenter);
    if num {
        f = f.set_num_format(NUM_FMT);
    }
    f
}

// ====================== حساب عرض الأعمدة من المحتوى ======================
// تقدير عرض الحرف بوحدة em (نفس تقدير سكربت الأتمتة)
fn char_em(ch: char) -> f64 {
    let o = ch as u32;
    if (0x064B..=0x065F).contains(&o) || o == 0x0670 {
        0.0
    } else if ch == ' ' || ch == '\u{00a0}' {
        0.28
    } else if ch.is_ascii_digit() {
        0.56
    } else if (0x0600..=0x06FF).contains(&o) || (0x0750..=0x077F).contains(&o) || (0xFB50..=0xFEFF).contains(&o) {
        0.52
    } else if ".,:;|!'\"".contains(ch) {
        0.30
    } else if "-–/()".contains(ch) {
        0.36
    } else if ch.is_uppercase() {
        0.66
    } else {
        0.55
    }
}

fn thousands(n: i64) -> String {
    let neg = n < 0;
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if neg {
        format!("-{}", out)
    } else {
        out
    }
}

fn num_text(v: f64) -> String {
    thousands(v.round() as i64)
}

struct Widths {
    px: Vec<f64>,
}

impl Widths {
    fn new(cols: usize) -> Self {
        Self { px: vec![0.0; cols] }
    }

    fn add(&mut self, col: usize, text: &str, size: f64, bold: bool) {
        if col >= self.px.len() || text.is_empty() {
            return;
        }
        let factor = size * 96.0 / 72.0 * if bold { 1.07 } else { 1.0 };
        let w: f64 = text.chars().map(char_em).sum::<f64>() * factor;
        if w > self.px[col] {
            self.px[col] = w;
        }
    }

    fn add_num(&mut self, col: usize, v: f64, size: f64, bold: bool) {
        self.add(col, &num_text(v), size, bold);
    }

    // بيرجّع مجموع العرض بالبكسل (لاختيار اتجاه الصفحة)
    fn finish(&self, ws: &mut Worksheet, notes_cols: &[usize]) -> Result<f64, XlsxError> {
        let mut total = 0.0;
        for (c, max_px) in self.px.iter().enumerate() {
            if *max_px == 0.0 {
                total += 64.0;
                continue;
            }
            let mut px = max_px + INNER_MARGIN_PX + EXTRA_PADDING_PX;
            if notes_cols.contains(&c) {
                px = px.min(NOTES_MAX_PX);
            }
            let width = (2.0f64).max((px * WIDTH_SAFETY - 5.0) / 7.0);
            // rust_xlsxwriter بيخزّن العرض بزيادة 0.7109375 عن القيمة المطلوبة، فبنطرحها
            // عشان القيمة المحفوظة في الملف تبقى هي نفسها عرض العمود المحسوب.
            let stored = ((width * 100.0).round() / 100.0 - 0.7109375).max(0.1);
            ws.set_column_width(c as u16, stored)?;
            total += px;
        }
        Ok(total)
    }
}

// ====================== إعداد الورقة والطباعة ======================
fn setup_sheet(ws: &mut Worksheet, name: &str) -> Result<(), XlsxError> {
    ws.set_name(name)?;
    ws.set_right_to_left(true);
    ws.set_default_row_height(14.25);
    ws.set_screen_gridlines(false);
    ws.set_print_gridlines(false);
    ws.set_print_fit_to_pages(1, 0);
    ws.set_print_center_horizontally(true);
    ws.set_paper_size(9); // A4
    ws.set_margins(0.4, 0.4, 0.5, 0.5, 0.3, 0.3);
    Ok(())
}

// بعد حساب الأعمدة: اتجاه الصفحة عمودي لو التصغير المطلوب 75% أو أكتر، وإلا أفقي
fn finish_sheet(
    ws: &mut Worksheet,
    widths: &Widths,
    notes_cols: &[usize],
) -> Result<(), XlsxError> {
    let total_px = widths.finish(ws, notes_cols)?;
    if 717.0 / total_px.max(1.0) >= 0.75 {
        ws.set_portrait();
    } else {
        ws.set_landscape();
    }
    Ok(())
}

// علامة اتجاه من الشمال لليمين: بتتكتب قبل التاريخ عشان في ورقة عربية
// مايتقلبش لسنة/شهر/يوم، ويظهر دايمًا يوم/شهر/سنة من الشمال لليمين.
pub const LRM: &str = "\u{200E}";

// «2026-12-13» أو «13/12/2026» → نص يوم/شهر/سنة ثابت الشكل. لو مش مفهوم بيترجع زي ما هو.
pub fn date_ltr(text: &str) -> String {
    for f in ["%Y-%m-%d", "%d/%m/%Y", "%d-%m-%Y"] {
        if let Ok(d) = NaiveDate::parse_from_str(text.trim(), f) {
            return format!("{}{}", LRM, d.format("%d/%m/%Y"));
        }
    }
    format!("{}{}", LRM, text.trim())
}

// -0 بتتكتب 0 عشان إكسل مايعرضش «-0»
fn z(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v }
}

fn band_fill(data_index: usize) -> u32 {
    if data_index % 2 == 1 {
        ROW_A
    } else {
        ROW_B
    }
}

// ====================== تصدير حركة المخزن ======================
fn write_stock_xlsx(
    path: &std::path::Path,
    from: NaiveDate,
    to: NaiveDate,
    rows: &[StockRow],
) -> Result<(), XlsxError> {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    setup_sheet(ws, "حركة المخزن")?;
    let ncols: u16 = 7;
    let mut w = Widths::new(ncols as usize);

    ws.set_row_height(0, 42.75)?;
    ws.merge_range(0, 0, 0, ncols - 1, "تقرير حركة مخزن", &f_page_title())?;

    ws.set_row_height(1, 14.0)?;
    let a2 = format!(
        "التاريخ :   {} - {}",
        date_ltr(&from.format("%Y-%m-%d").to_string()),
        date_ltr(&to.format("%Y-%m-%d").to_string())
    );
    ws.merge_range(1, 0, 1, ncols - 1, a2.as_str(), &f_date(9.0))?;

    ws.set_row_height(2, 12.0)?;
    ws.set_row_height(3, 18.0)?;
    let heads = ["م", "رقم الصنف", "اسم الصنف", "رصيد سابق", "بيع", "شراء", "الرصيد"];
    for (c, h) in heads.iter().enumerate() {
        ws.write_string_with_format(3, c as u16, *h, &f_head())?;
        w.add(c, h, 9.0, true);
    }

    let (mut s_open, mut s_sales, mut s_buy, mut s_bal) = (0.0, 0.0, 0.0, 0.0);
    for (k, r) in rows.iter().enumerate() {
        let row = (4 + k) as u32;
        ws.set_row_height(row, 16.5)?;
        let fill = band_fill(k + 1);

        let serial = (k + 1) as f64;
        ws.write_number_with_format(row, 0, serial, &f_data(Al::Center, fill, false, false, false))?;
        w.add_num(0, serial, 9.0, false);

        ws.write_number_with_format(row, 1, r.code as f64, &f_data(Al::Right, fill, false, false, false))?;
        w.add_num(1, r.code as f64, 9.0, false);

        ws.write_string_with_format(row, 2, &r.name, &f_data(Al::Right, fill, false, false, false))?;
        w.add(2, &r.name, 9.0, false);

        for (c, v) in [(3usize, r.opening), (4, r.sales), (5, r.purchases)] {
            let v = z(v);
            ws.write_number_with_format(
                row,
                c as u16,
                v,
                &f_data(Al::Right, fill, v < 0.0, true, false),
            )?;
            w.add_num(c, v, 9.0, false);
        }

        let bal = z(r.balance);
        ws.write_number_with_format(
            row,
            6,
            bal,
            &f_data(Al::Right, BAL_FILL, bal < 0.0, true, false),
        )?;
        w.add_num(6, bal, 9.0, false);

        s_open += r.opening;
        s_sales += r.sales;
        s_buy += r.purchases;
        s_bal += r.balance;
    }

    let tr = (4 + rows.len()) as u32;
    ws.set_row_height(tr, 17.0)?;
    ws.write_string_with_format(tr, 0, "", &f_total(Al::Center, false))?;
    ws.write_string_with_format(tr, 1, "", &f_total(Al::Right, false))?;
    ws.write_string_with_format(tr, 2, "الإجمالي", &f_total(Al::Right, false))?;
    w.add(2, "الإجمالي", 9.0, true);
    for (c, v) in [s_open, s_sales, s_buy, s_bal].iter().enumerate() {
        let v = z(*v);
        ws.write_number_with_format(tr, (3 + c) as u16, v, &f_total(Al::Right, true))?;
        w.add_num(3 + c, v, 9.0, true);
    }

    finish_sheet(ws, &w, &[])?;
    wb.save(path)
}

// ====================== تصدير حركة الخزينة ======================
fn write_xlsx(
    path: &std::path::Path,
    subtitle: &str,
    from: NaiveDate,
    to: NaiveDate,
    rows: &[Stmt],
) -> Result<(), XlsxError> {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    setup_sheet(ws, "حركة الخزينة")?;
    let ncols: u16 = 8;
    let mut w = Widths::new(ncols as usize);
    let notes_cols = [7usize];

    ws.set_row_height(0, 42.75)?;
    ws.merge_range(0, 0, 0, ncols - 1, "حركة الخزينة", &f_page_title())?;

    ws.set_row_height(1, 14.0)?;
    ws.merge_range(1, 0, 1, ncols - 1, subtitle, &f_subtitle())?;

    ws.set_row_height(2, 14.0)?;
    let a3 = format!(
        "التاريخ :  {} - {}",
        date_ltr(&from.format("%Y-%m-%d").to_string()),
        date_ltr(&to.format("%Y-%m-%d").to_string())
    );
    ws.merge_range(2, 0, 2, ncols - 1, a3.as_str(), &f_date(9.0))?;

    ws.set_row_height(3, 12.0)?;
    ws.set_row_height(4, 18.0)?;
    let heads = ["م", "الحركة", "التاريخ", "وارد", "منصرف", "الرصيد", "الحساب", "ملاحظات"];
    for (c, h) in heads.iter().enumerate() {
        ws.write_string_with_format(4, c as u16, *h, &f_head())?;
        w.add(c, h, 9.0, true);
    }

    let (mut sum_in, mut sum_out) = (0.0, 0.0);
    for (k, r) in rows.iter().enumerate() {
        let row = (5 + k) as u32;
        ws.set_row_height(row, 16.5)?;
        let fill = band_fill(k + 1);

        ws.write_number_with_format(row, 0, r.serial as f64, &f_data(Al::Center, fill, false, false, false))?;
        w.add_num(0, r.serial as f64, 9.0, false);

        ws.write_string_with_format(row, 1, &r.movement, &f_data(Al::Right, fill, false, false, false))?;
        w.add(1, &r.movement, 9.0, false);

        let d = date_ltr(&r.date);
        ws.write_string_with_format(row, 2, &d, &f_data(Al::Right, fill, false, false, false))?;
        w.add(2, &d, 9.0, false);

        for (c, v) in [(3usize, r.income), (4, r.outgo)] {
            match v {
                Some(v) => {
                    let v = z(v);
                    if c == 3 {
                        sum_in += v;
                    } else {
                        sum_out += v;
                    }
                    ws.write_number_with_format(
                        row,
                        c as u16,
                        v,
                        &f_data(Al::Right, fill, v < 0.0, true, false),
                    )?;
                    w.add_num(c, v, 9.0, false);
                }
                None => {
                    ws.write_string_with_format(
                        row,
                        c as u16,
                        "",
                        &f_data(Al::Right, fill, false, true, false),
                    )?;
                }
            }
        }

        match r.balance {
            Some(v) => {
                let v = z(v);
                ws.write_number_with_format(
                    row,
                    5,
                    v,
                    &f_data(Al::Right, BAL_FILL, v < 0.0, true, false),
                )?;
                w.add_num(5, v, 9.0, false);
            }
            None => {
                ws.write_string_with_format(
                    row,
                    5,
                    "",
                    &f_data(Al::Right, BAL_FILL, false, true, false),
                )?;
            }
        }

        ws.write_string_with_format(row, 6, &r.account, &f_data(Al::Right, fill, false, false, false))?;
        w.add(6, &r.account, 9.0, false);

        ws.write_string_with_format(row, 7, &r.notes, &f_data(Al::Right, fill, false, false, true))?;
        w.add(7, &r.notes, 9.0, false);
    }

    let sum_bal = sum_in - sum_out;
    let tr = (5 + rows.len()) as u32;
    ws.set_row_height(tr, 17.0)?;
    ws.write_string_with_format(tr, 0, "", &f_total(Al::Center, false))?;
    ws.write_string_with_format(tr, 1, "الإجمالي", &f_total(Al::Right, false))?;
    w.add(1, "الإجمالي", 9.0, true);
    ws.write_string_with_format(tr, 2, "", &f_total(Al::Right, false))?;
    for (c, v) in [sum_in, sum_out, sum_bal].iter().enumerate() {
        let v = z(*v);
        ws.write_number_with_format(tr, (3 + c) as u16, v, &f_total(Al::Right, true))?;
        w.add_num(3 + c, v, 9.0, true);
    }
    for c in 6..8u16 {
        ws.write_string_with_format(tr, c, "", &f_total(Al::Right, false))?;
    }

    finish_sheet(ws, &w, &notes_cols)?;
    wb.save(path)
}

// ====================== مداخل جاهزة للواجهة الجديدة ======================

fn parse_day(s: &str) -> Result<NaiveDate, String> {
    let s = s.trim();
    for f in ["%Y-%m-%d", "%d/%m/%Y", "%d-%m-%Y"] {
        if let Ok(d) = NaiveDate::parse_from_str(s, f) {
            return Ok(d);
        }
    }
    Err(format!("تاريخ غير صالح: {}", s))
}

fn treasury_name(db: &Db, tid: u32) -> String {
    if tid == ALL_TR {
        return "الكل".to_string();
    }
    if tid == OTHER_TR {
        return "أخرى".to_string();
    }
    db.treasuries
        .iter()
        .find(|n| n.id == tid)
        .map(|n| n.name.clone())
        .unwrap_or_default()
}

fn safe_name(name: &str) -> String {
    name.chars()
        .map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c })
        .collect()
}

pub fn stock_file_name(from: &str, to: &str) -> Result<String, String> {
    let (f, t) = (parse_day(from)?, parse_day(to)?);
    Ok(format!(
        "تقرير حركة المخزن - {} إلى {}.xlsx",
        f.format("%Y-%m-%d"),
        t.format("%Y-%m-%d")
    ))
}

pub fn export_stock(db: &Db, from: &str, to: &str, path: &std::path::Path) -> Result<(), String> {
    let (f, t) = (parse_day(from)?, parse_day(to)?);
    let rows = crate::stock::rows(db, f, t);
    write_stock_xlsx(path, f, t, &rows).map_err(|e| format!("تعذّر حفظ الملف: {}", e))
}

pub fn statement_file_name(db: &Db, tid: u32, from: &str, to: &str) -> Result<String, String> {
    let (f, t) = (parse_day(from)?, parse_day(to)?);
    Ok(safe_name(&format!(
        "حركة الخزينة - {} - {} إلى {}.xlsx",
        treasury_name(db, tid),
        f.format("%Y-%m-%d"),
        t.format("%Y-%m-%d")
    )))
}

pub fn export_statement(
    db: &Db,
    tid: u32,
    from: &str,
    to: &str,
    path: &std::path::Path,
) -> Result<(), String> {
    let (f, t) = (parse_day(from)?, parse_day(to)?);
    let rows = statement_data(db, tid, f, t);
    let subtitle = format!("الخزينة: {}", treasury_name(db, tid));
    write_xlsx(path, &subtitle, f, t, &rows).map_err(|e| format!("تعذّر حفظ الملف: {}", e))
}

// ====================== تصدير الحصحصة (ملف واحد: خزينة + مخزن + بنك) ======================
// نفس شكل صورة البرنامج القديم، بألوان وحدود الثيم: شريط كحلي لكل قسم، صف عناوين أزرق فاتح،
// عمود «الرصيد» كريمي، وتظليل صفوف متبادل.

fn f_report_date() -> Format {
    f_date(11.0)
}

fn bar(ws: &mut Worksheet, row: u32, last_col: u16, text: &str) -> Result<(), XlsxError> {
    ws.set_row_height(row, 26.0)?;
    ws.merge_range(row, 0, row, last_col, text, &f_bar())?;
    Ok(())
}

// خزينة البنك: أول خزينة اسمها «خزينة البنك» أو «البنك»
fn bank_treasury(db: &Db) -> Option<u32> {
    db.treasuries
        .iter()
        .find(|t| crate::model::BANK_NAMES.contains(&t.name.as_str()))
        .map(|t| t.id)
}

// درج النقدية: أول خزينة اسمها «درج النقدية» (الافتراضية)
fn drawer_treasury(db: &Db) -> Option<u32> {
    db.treasuries
        .iter()
        .find(|t| t.name == crate::model::DEFAULT_TREASURY)
        .map(|t| t.id)
        .or_else(|| db.treasuries.first().map(|t| t.id))
}

const TREASURY_HEADS: [&str; 8] = ["م", "الحركة", "التاريخ", "وارد", "منصرف", "الرصيد", "الحساب", "ملاحظات"];
const STOCK_HEADS: [&str; 6] = ["م", "اسم الصنف", "رصيد سابق", "توزيع", "شراء", "الرصيد"];

// جدول حركة خزينة: بيرجع رقم الصف اللي بعده
fn write_treasury_block(
    ws: &mut Worksheet,
    mut row: u32,
    rows: &[Stmt],
    w: &mut Widths,
) -> Result<u32, XlsxError> {
    ws.set_row_height(row, 18.0)?;
    for (c, h) in TREASURY_HEADS.iter().enumerate() {
        ws.write_string_with_format(row, c as u16, *h, &f_head())?;
        w.add(c, h, 9.0, true);
    }
    row += 1;

    let (mut sum_in, mut sum_out) = (0.0, 0.0);
    let mut last_bal = 0.0;
    for (k, r) in rows.iter().enumerate() {
        ws.set_row_height(row, 16.5)?;
        let fill = band_fill(k + 1);

        ws.write_number_with_format(row, 0, r.serial as f64, &f_data(Al::Center, fill, false, false, false))?;
        w.add_num(0, r.serial as f64, 9.0, false);

        ws.write_string_with_format(row, 1, &r.movement, &f_data(Al::Right, fill, false, false, false))?;
        w.add(1, &r.movement, 9.0, false);

        let d = date_ltr(&r.date);
        ws.write_string_with_format(row, 2, &d, &f_data(Al::Right, fill, false, false, false))?;
        w.add(2, &d, 9.0, false);

        match r.income {
            Some(v) => {
                let v = z(v);
                sum_in += v;
                ws.write_number_with_format(row, 3, v, &f_data(Al::Right, fill, v < 0.0, true, false))?;
                w.add_num(3, v, 9.0, false);
            }
            None => {
                ws.write_string_with_format(row, 3, "", &f_data(Al::Right, fill, false, true, false))?;
            }
        }
        match r.outgo {
            Some(v) => {
                let v = z(v);
                sum_out += v;
                ws.write_number_with_format(row, 4, v, &f_data(Al::Right, fill, v < 0.0, true, false))?;
                w.add_num(4, v, 9.0, false);
            }
            None => {
                ws.write_string_with_format(row, 4, "", &f_data(Al::Right, fill, false, true, false))?;
            }
        }
        match r.balance {
            Some(v) => {
                let v = z(v);
                last_bal = v;
                ws.write_number_with_format(row, 5, v, &f_data(Al::Right, BAL_FILL, v < 0.0, true, false))?;
                w.add_num(5, v, 9.0, false);
            }
            None => {
                ws.write_string_with_format(row, 5, "", &f_data(Al::Right, BAL_FILL, false, true, false))?;
            }
        }

        ws.write_string_with_format(row, 6, &r.account, &f_data(Al::Right, fill, false, false, false))?;
        w.add(6, &r.account, 9.0, false);

        ws.write_string_with_format(row, 7, &r.notes, &f_data(Al::Right, fill, false, false, true))?;
        w.add(7, &r.notes, 9.0, false);
        row += 1;
    }

    // سطر الإجمالي: وارد، منصرف، والرصيد الختامي
    ws.set_row_height(row, 17.0)?;
    for c in 0..3u16 {
        ws.write_string_with_format(row, c, "", &f_total(if c == 0 { Al::Center } else { Al::Right }, false))?;
    }
    for (c, v) in [sum_in, sum_out, last_bal].iter().enumerate() {
        let v = z(*v);
        ws.write_number_with_format(row, (3 + c) as u16, v, &f_total(Al::Right, true))?;
        w.add_num(3 + c, v, 9.0, true);
    }
    for c in 6..8u16 {
        ws.write_string_with_format(row, c, "", &f_total(Al::Right, false))?;
    }
    Ok(row + 1)
}

// جدول حركة المخزن: بيرجع رقم الصف اللي بعده
fn write_stock_block(
    ws: &mut Worksheet,
    mut row: u32,
    rows: &[StockRow],
    w: &mut Widths,
) -> Result<u32, XlsxError> {
    ws.set_row_height(row, 18.0)?;
    for (c, h) in STOCK_HEADS.iter().enumerate() {
        ws.write_string_with_format(row, c as u16, *h, &f_head())?;
        w.add(c, h, 9.0, true);
    }
    row += 1;
    for (k, r) in rows.iter().enumerate() {
        ws.set_row_height(row, 16.5)?;
        let fill = band_fill(k + 1);

        let serial = (k + 1) as f64;
        ws.write_number_with_format(row, 0, serial, &f_data(Al::Center, fill, false, false, false))?;
        w.add_num(0, serial, 9.0, false);

        ws.write_string_with_format(row, 1, &r.name, &f_data(Al::Right, fill, false, false, false))?;
        w.add(1, &r.name, 9.0, false);

        for (c, v) in [(2usize, r.opening), (3, r.sales), (4, r.purchases)] {
            let v = z(v);
            ws.write_number_with_format(row, c as u16, v, &f_data(Al::Right, fill, v < 0.0, true, false))?;
            w.add_num(c, v, 9.0, false);
        }

        let bal = z(r.balance);
        ws.write_number_with_format(row, 5, bal, &f_data(Al::Right, BAL_FILL, bal < 0.0, true, false))?;
        w.add_num(5, bal, 9.0, false);
        row += 1;
    }
    Ok(row)
}

pub fn account_file_name(from: &str, to: &str) -> Result<String, String> {
    let (f, t) = (parse_day(from)?, parse_day(to)?);
    Ok(safe_name(&format!(
        "تصدير الحساب - {} إلى {}.xlsx",
        f.format("%Y-%m-%d"),
        t.format("%Y-%m-%d")
    )))
}

// الملف الشامل: حركة الخزينة، تقرير حركة مخزن، والخزينة: البنك — تحت بعض في ورقة واحدة
pub fn export_account(db: &Db, from: &str, to: &str, path: &std::path::Path) -> Result<(), String> {
    let (f, t) = (parse_day(from)?, parse_day(to)?);
    write_account_xlsx(db, f, t, path).map_err(|e| format!("تعذّر حفظ الملف: {}", e))
}

fn write_account_xlsx(
    db: &Db,
    f: NaiveDate,
    t: NaiveDate,
    path: &std::path::Path,
) -> Result<(), XlsxError> {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    setup_sheet(ws, "تصدير الحساب")?;
    let ncols: u16 = 8;
    let mut w = Widths::new(ncols as usize);
    let notes_cols = [7usize];

    let mut row = 0u32;
    ws.set_row_height(row, 20.0)?;
    let head = format!(
        "التاريخ :  {} - {}",
        date_ltr(&f.format("%Y-%m-%d").to_string()),
        date_ltr(&t.format("%Y-%m-%d").to_string())
    );
    ws.merge_range(row, 0, row, ncols - 1, head.as_str(), &f_report_date())?;
    row += 1;

    // ١) حركة الخزينة (درج النقدية)
    let drawer_rows = match drawer_treasury(db) {
        Some(tid) => statement_data(db, tid, f, t),
        None => Vec::new(),
    };
    bar(ws, row, 7, "حركة الخزينة")?;
    row += 1;
    row = write_treasury_block(ws, row, &drawer_rows, &mut w)?;

    // ٢) تقرير حركة مخزن
    let stock_rows = crate::stock::rows(db, f, t);
    bar(ws, row, 5, "تقرير حركة مخزن")?;
    row += 1;
    row = write_stock_block(ws, row, &stock_rows, &mut w)?;

    // ٣) الخزينة: البنك
    row += 1; // سطر فاضي زي الصورة
    let bank_rows = match bank_treasury(db) {
        Some(tid) => statement_data(db, tid, f, t),
        None => Vec::new(),
    };
    bar(ws, row, 7, "الخزينة: البنك")?;
    row += 1;
    write_treasury_block(ws, row, &bank_rows, &mut w)?;

    finish_sheet(ws, &w, &notes_cols)?;
    wb.save(path)
}
