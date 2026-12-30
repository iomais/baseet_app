// تصدير التقارير لملفات Excel (.xlsx) — مشترك بين الواجهتين.

use chrono::NaiveDate;
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook, Worksheet, XlsxError};

use crate::model::{Db, ALL_TR, OTHER_TR};
use crate::stock::StockRow;
use crate::treasury::{statement_data, Stmt};

// ====================== شكل التقرير (مطابق لملفات التصدير القديمة) ======================
// العنوان: خط «justagain DIN» 26 عريض، وكل الباقي Segoe UI 9.
// صف العناوين وسطر الإجمالي: عريض + تعبئة رمادية + خط رفيع فوق وتحت.
// خلايا الأرقام: من غير حدود، بعشرين عشري وفاصلة آلاف، ومحاذاة يمين.
// الفرق الوحيد عن القديم: التواريخ يوم/شهر/سنة، وعنوان لعمود الترقيم.
const GRAY_FILL: u32 = 0xD9D9D9;
const LINE_GRAY: u32 = 0xBFBFBF;

fn seg(size: f64) -> Format {
    Format::new().set_font_name("Segoe UI").set_font_size(size)
}

fn f_title() -> Format {
    // عنوان التصدير: خط «justagain DIN» بحجم 26 (اسم الخط مكتوب بالحرف زي ما المستخدم عايزه)
    Format::new()
        .set_font_name("justagain DIN")
        .set_font_size(26.0)
        .set_bold()
        .set_align(FormatAlign::Right)
}

fn f_sub() -> Format {
    seg(9.0).set_align(FormatAlign::Right)
}

fn bordered(f: Format) -> Format {
    f.set_border_top(FormatBorder::Thin)
        .set_border_bottom(FormatBorder::Thin)
        .set_border_top_color(Color::RGB(LINE_GRAY))
        .set_border_bottom_color(Color::RGB(LINE_GRAY))
}

fn f_head() -> Format {
    bordered(seg(9.0).set_bold().set_background_color(Color::RGB(GRAY_FILL)))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
}

fn f_cell_center() -> Format {
    bordered(seg(9.0)).set_align(FormatAlign::Center).set_align(FormatAlign::VerticalCenter)
}

fn f_cell_right() -> Format {
    bordered(seg(9.0)).set_align(FormatAlign::Right).set_align(FormatAlign::VerticalCenter)
}

// نفس خلية النص بس بتلتف على أكتر من سطر (عمود الملاحظات لما يوصل الحد الأقصى)
fn f_cell_wrap() -> Format {
    bordered(seg(9.0))
        .set_align(FormatAlign::Right)
        .set_align(FormatAlign::VerticalCenter)
        .set_text_wrap()
}

fn f_cell_date() -> Format {
    f_cell_right()
}

// الأرقام في التقارير: فاصلة آلاف من غير كسور (6,664,500 مش 6,664,500.00).
// الفلوس والكميات الاتنين بنفس الشكل؛ القيمة نفسها بتفضل زي ما هي، الشكل بس.
fn f_int() -> Format {
    seg(9.0).set_num_format("#,##0").set_align(FormatAlign::Right)
}

fn f_total() -> Format {
    bordered(seg(9.0).set_bold().set_background_color(Color::RGB(GRAY_FILL)))
        .set_align(FormatAlign::Right)
        .set_align(FormatAlign::VerticalCenter)
        .set_num_format("#,##0")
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

fn write_date_cell(
    ws: &mut rust_xlsxwriter::Worksheet,
    row: u32,
    col: u16,
    text: &str,
    _fallback: &Format,
) -> Result<(), XlsxError> {
    ws.write_string_with_format(row, col, date_ltr(text), &f_cell_date())?;
    Ok(())
}

// -0 بتتكتب 0 عشان إكسل مايعرضش «-0»
fn z(v: f64) -> f64 {
    if v == 0.0 { 0.0 } else { v }
}

// ====================== عرض الأعمدة على قد المحتوى ======================
// كل عمود بياخد عرض أطول نص جواه (زي ما إكسل بيعرضه: فاصلة آلاف وكسور حسب
// تنسيق العمود)، + هامش صغير، وبحد أدنى عشان العناوين القصيرة تفضل مقروءة.

pub(crate) fn num_text(v: f64, decimals: usize) -> String {
    let neg = v < 0.0;
    let s = if decimals > 0 {
        format!("{:.*}", decimals, v.abs())
    } else {
        format!("{:.0}", v.abs())
    };
    let (int_part, frac) = if let Some((a, b)) = s.split_once('.') {
        (a.to_string(), Some(b.to_string()))
    } else {
        (s.clone(), None)
    };
    let mut rev = String::new();
    for (i, ch) in int_part.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            rev.push(',');
        }
        rev.push(ch);
    }
    let mut out: String = rev.chars().rev().collect();
    if let Some(f) = frac {
        out.push('.');
        out.push_str(&f);
    }
    if neg {
        out.insert(0, '-');
    }
    out
}

// ====================== عروض الأعمدة ======================
// نفس نموذج الملف المرجعي: عرض تقريبي لكل حرف (em) × مقاس الخط × 96/72 (× 1.07 لو عريض)،
// + هامش داخلي 4 بكسل + هامش إضافي 10 بكسل (5 يمين + 5 شمال)،
// والتحويل لوحدات إكسل: العرض = (البكسل - 5) / 7.
// عمود «ملاحظات» بيتحدّد بحد أقصى 360 بكسل والنص بيلتف جواه.
struct ColFit {
    max_px: [f64; 8],
}

impl ColFit {
    fn new() -> Self {
        ColFit { max_px: [0.0; 8] }
    }
    fn note(&mut self, c: usize, text: &str) {
        self.note_styled(c, text, false);
    }
    fn note_bold(&mut self, c: usize, text: &str) {
        self.note_styled(c, text, true);
    }
    fn note_styled(&mut self, c: usize, text: &str, bold: bool) {
        // عرض النص الحقيقي بخط الخلية (12 بكسل = 9pt)، مش تقدير بعدد الحروف
        let w = crate::fontmetrics::width_px(text, 12.0, bold);
        if w > self.max_px[c] {
            self.max_px[c] = w;
        }
    }
    fn note_num(&mut self, c: usize, v: f64, decimals: usize) {
        self.note(c, &num_text(v, decimals));
    }
    fn note_num_bold(&mut self, c: usize, v: f64, decimals: usize) {
        self.note_bold(c, &num_text(v, decimals));
    }
    // التاريخ في إكسل بيتعرض 00/00/0000
    fn note_date(&mut self, c: usize) {
        self.note(c, "00/00/0000");
    }
    fn apply(&self, ws: &mut Worksheet, notes_cols: &[usize]) -> Result<(), XlsxError> {
        for (c, px) in self.max_px.iter().enumerate() {
            if *px <= 0.0 {
                continue;
            }
            let mut px = *px
                + crate::fontmetrics::EXCEL_INNER_MARGIN_PX
                + crate::fontmetrics::EXTRA_PADDING_PX;
            if notes_cols.contains(&c) {
                px = px.min(crate::fontmetrics::NOTES_MAX_WIDTH_PX);
            }
            let w = ((px - 5.0) / 7.0).max(2.0);
            let w = (w * 100.0).round() / 100.0;
            // المكتبة بتزود 0.7109375 وقت الكتابة، فبنشيلها عشان الملف يطلع بالعرض المطلوب
            ws.set_column_width(c as u16, (w - 0.7109375).max(0.1))?;
        }
        Ok(())
    }
}

fn setup_sheet(ws: &mut rust_xlsxwriter::Worksheet, name: &str) -> Result<(), XlsxError> {
    ws.set_name(name)?;
    ws.set_right_to_left(true);
    ws.set_default_row_height(14.25);
    ws.set_print_fit_to_pages(1, 0);
    // نفس إعداد الورق في الملفات القديمة: A4 عرضي وهوامش ضيقة
    ws.set_paper_size(9);
    ws.set_landscape();
    ws.set_margins(0.1968, 0.1968, 0.1968, 0.3937, 0.1968, 0.1968);
    Ok(())
}

fn write_stock_xlsx(
    path: &std::path::Path,
    from: NaiveDate,
    to: NaiveDate,
    rows: &[StockRow],
) -> Result<(), XlsxError> {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    setup_sheet(ws, "حركة المخزن")?;

    ws.set_row_height(0, 42.75)?;
    ws.write_string_with_format(0, 0, "تقرير حركة مخزن", &f_title())?;
    ws.set_row_height(1, 12.0)?;
    let a2 = format!("التاريخ :   {} - {}", from.format("%d/%m/%Y"), to.format("%d/%m/%Y"));
    ws.write_string_with_format(1, 0, &a2, &f_sub())?;
    ws.set_row_height(2, 12.0)?;

    ws.set_row_height(3, 12.0)?;
    let heads = ["م", "رقم الصنف", "اسم الصنف", "رصيد سابق", "بيع", "شراء", "الرصيد"];
    for (c, h) in heads.iter().enumerate() {
        ws.write_string_with_format(3, c as u16, *h, &f_head())?;
    }

    let (mut s_open, mut s_sales, mut s_buy, mut s_bal) = (0.0, 0.0, 0.0, 0.0);
    for (k, r) in rows.iter().enumerate() {
        let row = (4 + k) as u32;
        ws.set_row_height(row, 12.0)?;
        ws.write_number_with_format(row, 0, (k + 1) as f64, &f_cell_center())?;
        ws.write_number_with_format(row, 1, r.code as f64, &f_cell_right())?;
        ws.write_string_with_format(row, 2, &r.name, &f_cell_right())?;
        ws.write_number_with_format(row, 3, z(r.opening), &f_int())?;
        ws.write_number_with_format(row, 4, z(r.sales), &f_int())?;
        ws.write_number_with_format(row, 5, z(r.purchases), &f_int())?;
        ws.write_number_with_format(row, 6, z(r.balance), &f_int())?;
        s_open += r.opening;
        s_sales += r.sales;
        s_buy += r.purchases;
        s_bal += r.balance;
    }

    let tr = (4 + rows.len()) as u32;
    ws.set_row_height(tr, 12.0)?;
    ws.write_string_with_format(tr, 0, "", &f_total())?;
    ws.write_string_with_format(tr, 1, "", &f_total())?;
    ws.write_string_with_format(tr, 2, "الإجمالي", &f_total())?;
    for (c, v) in [s_open, s_sales, s_buy, s_bal].iter().enumerate() {
        ws.write_number_with_format(tr, (3 + c) as u16, z(*v), &f_total())?;
    }

    // عرض كل عمود على قد أطول نص جواه
    let mut fit = ColFit::new();
    for (c, h) in heads.iter().enumerate() {
        fit.note_bold(c, h);
    }
    for (k, r) in rows.iter().enumerate() {
        fit.note(0, &(k + 1).to_string());
        fit.note(1, &r.code.to_string());
        fit.note(2, &r.name);
        for (c, v) in [(3usize, r.opening), (4, r.sales), (5, r.purchases), (6, r.balance)] {
            fit.note_num(c, v, 0);
        }
    }
    fit.note_num_bold(3, s_open, 0);
    fit.note_num_bold(4, s_sales, 0);
    fit.note_num_bold(5, s_buy, 0);
    fit.note_num_bold(6, s_bal, 0);
    // مفيش عمود ملاحظات في تصدير المخزن
    fit.apply(ws, &[])?;
    wb.save(path)
}

fn write_xlsx(
    path: &std::path::Path,
    subtitle: &str,
    from: NaiveDate,
    to: NaiveDate,
    rows: &[Stmt],
    main_account: Option<&str>,
) -> Result<(), XlsxError> {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    setup_sheet(ws, "حركة الخزينة")?;

    ws.set_row_height(0, 42.75)?;
    ws.write_string_with_format(0, 0, "حركة الخزينة", &f_title())?;
    ws.set_row_height(1, 12.0)?;
    ws.write_string_with_format(1, 0, subtitle, &f_sub())?;
    ws.set_row_height(2, 12.0)?;
    let a3 = format!("التاريخ :  {} - {}", from.format("%d/%m/%Y"), to.format("%d/%m/%Y"));
    ws.write_string_with_format(2, 0, &a3, &f_sub())?;
    ws.set_row_height(3, 12.0)?;

    ws.set_row_height(4, 12.0)?;
    let heads = ["م", "الحركة", "التاريخ", "وارد", "منصرف", "الرصيد", "الحساب", "ملاحظات"];
    for (c, h) in heads.iter().enumerate() {
        ws.write_string_with_format(4, c as u16, *h, &f_head())?;
    }

    let (mut sum_in, mut sum_out) = (0.0, 0.0);
    for (k, r) in rows.iter().enumerate() {
        let row = (5 + k) as u32;
        ws.set_row_height(row, 12.0)?;
        ws.write_number_with_format(row, 0, r.serial as f64, &f_cell_center())?;
        ws.write_string_with_format(row, 1, &r.movement, &f_cell_right())?;
        write_date_cell(ws, row, 2, &r.date, &f_cell_right())?;
        match r.income {
            Some(v) => { sum_in += v; ws.write_number_with_format(row, 3, z(v), &f_int())?; }
            None => { ws.write_number_with_format(row, 3, 0.0, &f_int())?; }
        }
        match r.outgo {
            Some(v) => { sum_out += v; ws.write_number_with_format(row, 4, z(v), &f_int())?; }
            None => { ws.write_number_with_format(row, 4, 0.0, &f_int())?; }
        }
        match r.balance {
            Some(v) => { ws.write_number_with_format(row, 5, z(v), &f_int())?; }
            None => { ws.write_number_with_format(row, 5, 0.0, &f_int())?; }
        }
        ws.write_string_with_format(row, 6, shown_account(&r.account, main_account), &f_cell_right())?;
        // عمود الملاحظات بيلتف لو النص أطول من الحد الأقصى للعرض
        let notes_f = if crate::fontmetrics::width_px(&r.notes, 12.0, false) + 14.0
            > crate::fontmetrics::NOTES_MAX_WIDTH_PX
        {
            let lines = ((crate::fontmetrics::width_px(&r.notes, 12.0, false) + 14.0)
                / crate::fontmetrics::NOTES_MAX_WIDTH_PX)
                .ceil();
            ws.set_row_height(row, A_DEFAULT_ROW_HEIGHT * lines)?;
            f_cell_wrap()
        } else {
            f_cell_right()
        };
        ws.write_string_with_format(row, 7, &r.notes, &notes_f)?;
    }

    let sum_bal = sum_in - sum_out;
    let tr = (5 + rows.len()) as u32;
    ws.set_row_height(tr, 12.0)?;
    ws.write_string_with_format(tr, 0, "", &f_total())?;
    ws.write_string_with_format(tr, 1, "الإجمالي", &f_total())?;
    ws.write_string_with_format(tr, 2, "", &f_total())?;
    ws.write_number_with_format(tr, 3, z(sum_in), &f_total())?;
    ws.write_number_with_format(tr, 4, z(sum_out), &f_total())?;
    ws.write_number_with_format(tr, 5, z(sum_bal), &f_total())?;
    ws.write_string_with_format(tr, 6, "", &f_total())?;
    ws.write_string_with_format(tr, 7, "", &f_total())?;

    // عرض كل عمود على قد أطول نص جواه
    let mut fit = ColFit::new();
    for (c, h) in heads.iter().enumerate() {
        fit.note_bold(c, h);
    }
    for r in rows.iter() {
        fit.note(0, &r.serial.to_string());
        fit.note(1, &r.movement);
        fit.note_date(2);
        if let Some(v) = r.income {
            fit.note_num(3, v, 0);
        }
        if let Some(v) = r.outgo {
            fit.note_num(4, v, 0);
        }
        if let Some(v) = r.balance {
            fit.note_num(5, v, 0);
        }
        fit.note(6, shown_account(&r.account, main_account));
        fit.note(7, &r.notes);
    }
    fit.note_num_bold(3, sum_in, 0);
    fit.note_num_bold(4, sum_out, 0);
    fit.note_num_bold(5, sum_bal, 0);
    fit.apply(ws, &[7])?;
    wb.save(path)
}

// ====================== مداخل جاهزة للواجهة الجديدة ======================

pub(crate) fn parse_day(s: &str) -> Result<NaiveDate, String> {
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
    let main_name = main_account_name(db);
    write_xlsx(path, &subtitle, f, t, &rows, main_name.as_deref())
        .map_err(|e| format!("تعذّر حفظ الملف: {}", e))
}

// ====================== تصدير الحصحصة (ملف واحد: خزينة + مخزن + بنك) ======================
// التنسيق مأخوذ حرفيًا من الملف المرجعي (تقرير مجمّع بتاريخ 19/12/2026):
// شرائط أقسام «justagain DIN» 19 أبيض عريض، والباقي «justagain Segoe UI» 9،
// تظليل صفوف متبادل، عمود رصيد كريمي، إجمالي أخضر، حدود رفيعة CBD5DE،
// أرقام #,##0 (من غير كسور في الفلوس)، والتواريخ تواريخ إكسل حقيقية بتنسيق قصير.

const A_DATE_FILL: u32 = 0xE8EEF4; // شريط التاريخ
const A_DATE_FONT: u32 = 0x1F3547;
const A_TITLE_FILL: u32 = 0x4A6B82; // عناوين الأقسام
const A_TITLE_FONT: u32 = 0xFFFFFF;
const A_HEAD_FILL: u32 = 0xDCE6EE; // رؤوس الأعمدة
const A_HEAD_FONT: u32 = 0x1F3547;
const A_ROW_A: u32 = 0xFFFFFF; // الصفوف الفردية
const A_ROW_B: u32 = 0xF4F7FA; // الصفوف الزوجية
const A_TOTAL_FILL: u32 = 0xE4EEE7;
const A_TOTAL_FONT: u32 = 0x1E3D2B;
const A_BAL_FILL: u32 = 0xFFF8E1; // عمود الرصيد
const A_TEXT_FONT: u32 = 0x2D3748;
const A_NEG_FONT: u32 = 0xB03A2E; // الأرقام السالبة
const A_BORDER: u32 = 0xCBD5DE;

// أسماء الخطوط زي ما هي مكتوبة في الملف المرجعي
const A_FONT: &str = "justagain Segoe UI";
const A_FONT_BAR: &str = "justagain DIN";
// عمود الرصيد في جدول المخزن في الملف المرجعي بخط «Segoe UI» عريض (أثر من خطوة قديمة في السكربت)
const A_FONT_STOCK_BAL: &str = "Segoe UI";
const A_BAR_SIZE: f64 = 19.0;
const A_BAR_ROW_HEIGHT: f64 = 29.25;
const A_DEFAULT_ROW_HEIGHT: f64 = 15.0;

// تنسيقات الأرقام المدمجة في إكسل (نفس أرقامها في الملف المرجعي)
const NUM_INT: u8 = 3; // #,##0
// تاريخ مكتوب بالكود بدل التنسيق المدمج (اللي بيتبع إعدادات الويندوز)،
// وباتجاه قراءة من الشمال لليمين عشان مايتقلبش جوه ورقة عربية
const NUM_DATE_LTR: &str = "dd/mm/yyyy";

fn a_bordered(f: Format) -> Format {
    f.set_border_top(FormatBorder::Thin)
        .set_border_bottom(FormatBorder::Thin)
        .set_border_left(FormatBorder::Thin)
        .set_border_right(FormatBorder::Thin)
        .set_border_top_color(Color::RGB(A_BORDER))
        .set_border_bottom_color(Color::RGB(A_BORDER))
        .set_border_left_color(Color::RGB(A_BORDER))
        .set_border_right_color(Color::RGB(A_BORDER))
}

fn a_font(name: &str, size: f64, bold: bool, color: u32) -> Format {
    let mut f = Format::new()
        .set_font_name(name)
        .set_font_size(size)
        .set_font_color(Color::RGB(color));
    if bold {
        f = f.set_bold();
    }
    f
}

// شريط قسم: «justagain DIN» 19 عريض أبيض على أزرق فولاذي
fn f_bar() -> Format {
    a_bordered(a_font(A_FONT_BAR, A_BAR_SIZE, true, A_TITLE_FONT))
        .set_background_color(Color::RGB(A_TITLE_FILL))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
}

// سطر التاريخ: «justagain Segoe UI» 9 عريض على شريط أزرق فاتح
fn f_report_date() -> Format {
    a_bordered(a_font(A_FONT, 9.0, true, A_DATE_FONT))
        .set_background_color(Color::RGB(A_DATE_FILL))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
}

fn f_a_head() -> Format {
    a_bordered(a_font(A_FONT, 9.0, true, A_HEAD_FONT))
        .set_background_color(Color::RGB(A_HEAD_FILL))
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
fn f_a_data(a: Al, fill: u32, neg: bool, num: Option<u8>, wrap: bool, font: &str, bold: bool) -> Format {
    let mut f = a_bordered(a_font(
        font,
        9.0,
        bold,
        if neg { A_NEG_FONT } else { A_TEXT_FONT },
    ))
    .set_background_color(Color::RGB(fill))
    .set_align(align(a))
    .set_align(FormatAlign::VerticalCenter);
    if let Some(idx) = num {
        f = f.set_num_format_index(idx);
    }
    if wrap {
        f = f.set_text_wrap();
    }
    f
}

// خلية تاريخ: dd/mm/yyyy من الشمال لليمين على أي جهاز
fn f_a_date(fill: u32) -> Format {
    a_bordered(a_font(A_FONT, 9.0, false, A_TEXT_FONT))
        .set_background_color(Color::RGB(fill))
        .set_align(FormatAlign::Right)
        .set_align(FormatAlign::VerticalCenter)
        .set_num_format(NUM_DATE_LTR)
        .set_reading_direction(1) // 1 = من الشمال لليمين
}

fn f_a_total(a: Al, num: Option<u8>) -> Format {
    let mut f = a_bordered(a_font(A_FONT, 9.0, true, A_TOTAL_FONT))
        .set_background_color(Color::RGB(A_TOTAL_FILL))
        .set_align(align(a))
        .set_align(FormatAlign::VerticalCenter);
    if let Some(idx) = num {
        f = f.set_num_format_index(idx);
    }
    f
}

fn setup_account_sheet(ws: &mut Worksheet, name: &str) -> Result<(), XlsxError> {
    ws.set_name(name)?;
    ws.set_right_to_left(true);
    ws.set_default_row_height(A_DEFAULT_ROW_HEIGHT);
    ws.set_screen_gridlines(false);
    ws.set_print_gridlines(false);
    ws.set_print_fit_to_pages(1, 0);
    ws.set_print_center_horizontally(true);
    ws.set_paper_size(9); // A4
    ws.set_margins(0.4, 0.4, 0.5, 0.5, 0.5, 0.5);
    ws.set_portrait();
    // عروض الأعمدة بتتحسب من المحتوى في آخر التصدير (ColFit)
    Ok(())
}

fn band_fill(data_index: usize) -> u32 {
    if data_index % 2 == 1 {
        A_ROW_A
    } else {
        A_ROW_B
    }
}

// تاريخ «2026-12-19» أو «19/12/2026» → رقم تاريخ إكسل (زي الملف المرجعي)
fn excel_serial(text: &str) -> Option<f64> {
    let s = text.trim().trim_start_matches(LRM);
    for f in ["%Y-%m-%d", "%d/%m/%Y", "%d-%m-%Y"] {
        if let Ok(d) = NaiveDate::parse_from_str(s, f) {
            let base = NaiveDate::from_ymd_opt(1899, 12, 30)?;
            return Some((d - base).num_days() as f64);
        }
    }
    None
}

fn bar(ws: &mut Worksheet, row: u32, last_col: u16, text: &str) -> Result<(), XlsxError> {
    ws.set_row_height(row, A_BAR_ROW_HEIGHT)?;
    ws.merge_range(row, 0, row, last_col, text, &f_bar())?;
    Ok(())
}

// خزينة البنك: أول خزينة اسمها «خزينة البنك» أو «البنك»
pub(crate) fn bank_treasury(db: &Db) -> Option<u32> {
    db.treasuries
        .iter()
        .find(|t| crate::model::BANK_NAMES.contains(&t.name.as_str()))
        .map(|t| t.id)
}

// درج النقدية: أول خزينة اسمها «درج النقدية» (الافتراضية)
pub(crate) fn drawer_treasury(db: &Db) -> Option<u32> {
    db.treasuries
        .iter()
        .find(|t| t.name == crate::model::DEFAULT_TREASURY)
        .map(|t| t.id)
        .or_else(|| db.treasuries.first().map(|t| t.id))
}

pub(crate) const TREASURY_HEADS: [&str; 8] = ["م", "الحركة", "التاريخ", "وارد", "منصرف", "الرصيد", "الحساب", "ملاحظات"];
pub(crate) const STOCK_HEADS: [&str; 6] = ["م", "اسم الصنف", "رصيد سابق", "توزيع", "شراء", "الرصيد"];

// جدول حركة خزينة: بيرجع رقم الصف اللي بعده
// اسم الحساب الرئيسي (اللي بيتكتب فاضي في عمود الحساب).
// الرئيسي هو الحساب المعلَّم «رئيسي» في البيانات الأساسية، مش حساب باسم معيّن.
// لو مفيش حساب معلَّم، مفيش تعليم على أي صف وكل الأسماء بتتكتب زي ما هي.
pub(crate) fn main_account_name(db: &Db) -> Option<String> {
    db.main_account
        .filter(|id| db.accounts.iter().any(|a| a.id == *id))
        .and_then(|id| db.accounts.iter().find(|a| a.id == id).map(|a| a.name.clone()))
}

// النص اللي بيتكتب فعلًا في عمود الحساب:
// صف الحساب الرئيسي نفسه بس بيبقى فاضي. الحساب الفرعي بيتكتب بمساره الكامل «الأب / الفرعي»
pub(crate) fn shown_account<'a>(name: &'a str, main: Option<&str>) -> &'a str {
    match main {
        Some(m) if name == m => "",
        _ => name,
    }
}

// hide_balance: عمود الرصيد يبقى فاضي في كل صفوف الحركة، ويفضل بس في «رصيد سابق» والإجمالي
fn write_treasury_block(
    ws: &mut Worksheet,
    mut row: u32,
    rows: &[Stmt],
    hide_balance: bool,
    main_account: Option<&str>,
) -> Result<u32, XlsxError> {
    for (c, h) in TREASURY_HEADS.iter().enumerate() {
        ws.write_string_with_format(row, c as u16, *h, &f_a_head())?;
    }
    row += 1;

    let (mut sum_in, mut sum_out) = (0.0, 0.0);
    let mut last_bal = 0.0;
    for (k, r) in rows.iter().enumerate() {
        let fill = band_fill(k + 1);
        let d = f_a_data(Al::Right, fill, false, None, false, A_FONT, false);
        let n = |neg: bool| f_a_data(Al::Right, fill, neg, Some(NUM_INT), false, A_FONT, false);
        let bal_f = |neg: bool| f_a_data(Al::Right, A_BAL_FILL, neg, Some(NUM_INT), false, A_FONT, false);

        ws.write_number_with_format(
            row,
            0,
            r.serial as f64,
            &f_a_data(Al::Center, fill, false, None, false, A_FONT, false),
        )?;

        ws.write_string_with_format(row, 1, &r.movement, &d)?;

        match excel_serial(&r.date) {
            Some(serial) => {
                ws.write_number_with_format(row, 2, serial, &f_a_date(fill))?;
            }
            None => {
                ws.write_string_with_format(row, 2, &date_ltr(&r.date), &d)?;
            }
        }

        match r.income {
            Some(v) => {
                let v = z(v);
                sum_in += v;
                ws.write_number_with_format(row, 3, v, &n(v < 0.0))?;
            }
            None => {
                ws.write_string_with_format(row, 3, "", &n(false))?;
            }
        }
        match r.outgo {
            Some(v) => {
                let v = z(v);
                sum_out += v;
                ws.write_number_with_format(row, 4, v, &n(v < 0.0))?;
            }
            None => {
                ws.write_string_with_format(row, 4, "", &n(false))?;
            }
        }
        match r.balance {
            Some(v) => {
                let v = z(v);
                last_bal = v;
                if hide_balance && r.movement.trim() != "رصيد سابق" {
                    // الرصيد بيتعرض في صف «رصيد سابق» وفي الإجمالي بس
                    ws.write_string_with_format(row, 5, "", &bal_f(false))?;
                } else {
                    ws.write_number_with_format(row, 5, v, &bal_f(v < 0.0))?;
                }
            }
            None => {
                ws.write_string_with_format(row, 5, "", &bal_f(false))?;
            }
        }

        // الحساب الرئيسي مايتكتبش في عمود الحساب
        ws.write_string_with_format(row, 6, shown_account(&r.account, main_account), &d)?;
        // الملاحظات: عمود العرض على قد أطول نص، واللي يطول عن الحد الأقصى بيلتف
        // وبنزوّد ارتفاع الصف على قد عدد السطور عشان النص ما يتقصّش
        let notes_px =
            crate::fontmetrics::width_px(&r.notes, 12.0, false)
                + crate::fontmetrics::EXTRA_PADDING_PX
                + crate::fontmetrics::EXCEL_INNER_MARGIN_PX;
        if notes_px > crate::fontmetrics::NOTES_MAX_WIDTH_PX {
            let lines = (notes_px / crate::fontmetrics::NOTES_MAX_WIDTH_PX).ceil();
            ws.set_row_height(row, A_DEFAULT_ROW_HEIGHT * lines)?;
        }
        ws.write_string_with_format(
            row,
            7,
            &r.notes,
            &f_a_data(Al::Right, fill, false, None, true, A_FONT, false),
        )?;
        row += 1;
    }

    // سطر الإجمالي: وارد، منصرف، والرصيد الختامي
    for c in 0..3u16 {
        ws.write_string_with_format(row, c, "", &f_a_total(Al::Right, None))?;
    }
    for (c, v) in [sum_in, sum_out, last_bal].iter().enumerate() {
        let v = z(*v);
        ws.write_number_with_format(row, (3 + c) as u16, v, &f_a_total(Al::Right, Some(NUM_INT)))?;
    }
    for c in 6..8u16 {
        ws.write_string_with_format(row, c, "", &f_a_total(Al::Right, None))?;
    }
    Ok(row + 1)
}

// جدول حركة المخزن: بيرجع رقم الصف اللي بعده
fn write_stock_block(ws: &mut Worksheet, mut row: u32, rows: &[StockRow]) -> Result<u32, XlsxError> {
    for (c, h) in STOCK_HEADS.iter().enumerate() {
        ws.write_string_with_format(row, c as u16, *h, &f_a_head())?;
    }
    // زي الملف المرجعي: رؤوس الأعمدة الزيادة بعد «الرصيد» بتفضل فاضية لكن بلون الهيدر والحدود
    for c in STOCK_HEADS.len()..8usize {
        ws.write_string_with_format(row, c as u16, "", &f_a_head())?;
    }
    row += 1;
    for (k, r) in rows.iter().enumerate() {
        let fill = band_fill(k + 1);
        let d = f_a_data(Al::Right, fill, false, None, false, A_FONT, false);
        let n = |neg: bool| f_a_data(Al::Right, fill, neg, Some(NUM_INT), false, A_FONT, false);

        ws.write_number_with_format(
            row,
            0,
            (k + 1) as f64,
            &f_a_data(Al::Center, fill, false, None, false, A_FONT, false),
        )?;
        ws.write_string_with_format(row, 1, &r.name, &d)?;

        for (c, v) in [(2usize, r.opening), (3, r.sales), (4, r.purchases)] {
            let v = z(v);
            ws.write_number_with_format(row, c as u16, v, &n(v < 0.0))?;
        }

        let bal = z(r.balance);
        ws.write_number_with_format(
            row,
            5,
            bal,
            &f_a_data(
                Al::Right,
                A_BAL_FILL,
                bal < 0.0,
                Some(NUM_INT),
                false,
                A_FONT_STOCK_BAL,
                true,
            ),
        )?;
        // الأعمدة الزيادة بعد «الرصيد»: خلايا فاضية بنفس تعبئة الصف وحدوده (زي المرجع)
        for c in 6..8u16 {
            ws.write_string_with_format(row, c, "", &f_a_data(Al::Right, fill, false, None, false, A_FONT, false))?;
        }
        row += 1;
    }
    Ok(row)
}


// بيانات الأقسام الثلاثة كما تظهر في التصدير: حركة الخزينة، تقرير حركة مخزن، الخزينة البنك.
// صفوف «بيع» تُحذف وإعادة الترقيم، والحساب الرئيسي المعلَّم «رئيسي» يُحسب هنا.
pub(crate) struct AccountSections {
    pub drawer: Vec<Stmt>,
    pub stock: Vec<StockRow>,
    pub bank: Vec<Stmt>,
    pub main_name: Option<String>,
}

// حسابات «نثريات» (الحساب نفسه أو أي فرع تحته): الملاحظات بتتفضّى في تصدير الحصصة
pub(crate) fn is_misc_account(account: &str) -> bool {
    account.split('/').any(|part| part.trim() == "نثريات")
}

pub(crate) fn account_sections(db: &Db, f: NaiveDate, t: NaiveDate) -> AccountSections {
    let prep = |tid: Option<u32>| {
        let mut rows = match tid {
            Some(id) => statement_data(db, id, f, t),
            None => Vec::new(),
        };
        rows.retain(|r| r.movement.trim() != "بيع");
        // حساب «نثريات»: ملاحظاته ما تطلعش في تصدير الحصصة — الخانة تفضل فاضية
        for r in rows.iter_mut() {
            if is_misc_account(&r.account) {
                r.notes.clear();
            }
        }
        for (i, r) in rows.iter_mut().enumerate() {
            r.serial = i + 1;
        }
        rows
    };
    let drawer = prep(drawer_treasury(db));
    let bank = prep(bank_treasury(db));
    AccountSections {
        drawer,
        stock: crate::stock::rows(db, f, t),
        bank,
        main_name: main_account_name(db),
    }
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
    setup_account_sheet(ws, "تصدير الحساب")?;
    let sec = account_sections(db, f, t);
    let main_name = sec.main_name.clone();
    let ncols: u16 = 8;

    let mut row = 0u32;
    // علامة LTR قبل كل تاريخ عشان مايتقلبش ترتيبه في ورقة عربية
    let head = format!(
        "التاريخ :   {} - {}",
        date_ltr(&f.format("%Y-%m-%d").to_string()),
        date_ltr(&t.format("%Y-%m-%d").to_string())
    );
    ws.merge_range(row, 0, row, ncols - 1, head.as_str(), &f_report_date())?;
    row += 1;

    // ١) حركة الخزينة (درج النقدية)
    let drawer_rows = sec.drawer.clone();
    bar(ws, row, 7, "حركة الخزينة")?;
    row += 1;
    // قسم «حركة الخزينة» بس: عمود الرصيد فاضي في صفوف الحركة، ويفضل في «رصيد سابق» والإجمالي
    row = write_treasury_block(ws, row, &drawer_rows, true, main_name.as_deref())?;

    // ٢) تقرير حركة مخزن
    let stock_rows = sec.stock.clone();
    bar(ws, row, 7, "تقرير حركة مخزن")?;
    row += 1;
    row = write_stock_block(ws, row, &stock_rows)?;

    // ٣) الخزينة: البنك
    row += 1; // سطر فاضي زي المرجع
    let bank_rows = sec.bank.clone();
    bar(ws, row, 7, "الخزينة: البنك")?;
    row += 1;
    // ونفس الحاجة في «الخزينة: البنك»
    write_treasury_block(ws, row, &bank_rows, true, main_name.as_deref())?;

    // عرض كل عمود على قد أطول نص جواه (الاتنين جدولين + عناوينهم)
    let mut fit = ColFit::new();
    for (c, h) in TREASURY_HEADS.iter().enumerate() {
        fit.note_bold(c, h);
    }
    for (c, h) in STOCK_HEADS.iter().enumerate() {
        fit.note_bold(c, h);
    }
    for r in drawer_rows.iter().chain(bank_rows.iter()) {
        fit.note(0, &r.serial.to_string());
        fit.note(1, &r.movement);
        fit.note_date(2);
        if let Some(v) = r.income {
            fit.note_num(3, v, 0);
        }
        if let Some(v) = r.outgo {
            fit.note_num(4, v, 0);
        }
        if let Some(v) = r.balance {
            fit.note_num(5, v, 0);
        }
        fit.note(6, shown_account(&r.account, main_name.as_deref()));
        fit.note(7, &r.notes);
    }
    for (k, r) in stock_rows.iter().enumerate() {
        fit.note(0, &(k + 1).to_string());
        fit.note(1, &r.name);
        fit.note_num(2, r.opening, 0);
        fit.note_num(3, r.sales, 0);
        fit.note_num(4, r.purchases, 0);
        // عمود الرصيد في جدول المخزن عريض في الشيت
        fit.note_num_bold(5, r.balance, 0);
    }
    // سطر الإجمالي في كل جدول خزينة: مجموعه ممكن يكون أطول من أي صف
    for rows in [&drawer_rows, &bank_rows] {
        let (mut s_in, mut s_out, mut last) = (0.0, 0.0, 0.0);
        for r in rows.iter() {
            if let Some(v) = r.income {
                s_in += v;
            }
            if let Some(v) = r.outgo {
                s_out += v;
            }
            if let Some(v) = r.balance {
                last = v;
            }
        }
        fit.note_num_bold(3, s_in, 0);
        fit.note_num_bold(4, s_out, 0);
        fit.note_num_bold(5, last, 0);
    }
    fit.apply(ws, &[7])?;
    wb.save(path)
}

// ====================== تصدير كشف الحساب (تبويب الحسابات) ======================

// اسم الحساب زي ما بيتعرض في عنوان الكشف
fn account_title(db: &Db, acc: u32, sub: u32) -> String {
    if acc == 0 {
        return "كل الحسابات".to_string();
    }
    match db.accounts.iter().find(|a| a.id == acc) {
        Some(a) if sub == 0 => a.name.clone(),
        Some(a) => a
            .subs
            .iter()
            .find(|s| s.id == sub)
            .map(|s| format!("{} / {}", a.name, s.name))
            .unwrap_or_else(|| a.name.clone()),
        None => String::new(),
    }
}

pub fn account_statement_file_name(
    db: &Db,
    acc: u32,
    sub: u32,
    from: &str,
    to: &str,
) -> Result<String, String> {
    let (f, t) = (parse_day(from)?, parse_day(to)?);
    Ok(safe_name(&format!(
        "كشف حساب - {} - {} إلى {}.xlsx",
        account_title(db, acc, sub),
        f.format("%Y-%m-%d"),
        t.format("%Y-%m-%d")
    )))
}

pub fn export_account_statement(
    db: &Db,
    acc: u32,
    sub: u32,
    from: &str,
    to: &str,
    path: &std::path::Path,
) -> Result<(), String> {
    let st = crate::accounts::account_statement(db, acc, sub, from, to)?;
    write_account_statement_xlsx(path, &st).map_err(|e| format!("تعذّر حفظ الملف: {}", e))
}

// كشف الحساب: نفس أعمدة الشاشة بالترتيب (التاريخ، البيان، الحساب، الخزينة، الملاحظات،
// مدين، دائن، الرصيد) + سطر إجمالي في الآخر
fn write_account_statement_xlsx(
    path: &std::path::Path,
    st: &crate::accounts::AccountStmt,
) -> Result<(), XlsxError> {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    setup_sheet(ws, "كشف حساب")?;

    ws.set_row_height(0, 42.75)?;
    ws.write_string_with_format(0, 0, "كشف حساب", &f_title())?;
    ws.set_row_height(1, 12.0)?;
    ws.write_string_with_format(1, 0, &st.title, &f_sub())?;
    ws.set_row_height(2, 12.0)?;
    let range = format!(
        "التاريخ :  {} - {}",
        date_ltr(&st.from),
        date_ltr(&st.to)
    );
    ws.write_string_with_format(2, 0, &range, &f_sub())?;
    ws.set_row_height(3, 12.0)?;

    let heads = [
        "التاريخ",
        "البيان",
        "الحساب",
        "الخزينة",
        "الملاحظات",
        "مدين (عليه)",
        "دائن (له)",
        "الرصيد",
    ];
    for (c, h) in heads.iter().enumerate() {
        ws.write_string_with_format(4, c as u16, *h, &f_head())?;
    }

    let num = |s: &str| crate::text::parse_num(s).unwrap_or(0.0);
    let mut fit = ColFit::new();
    for (c, h) in heads.iter().enumerate() {
        fit.note_bold(c, h);
    }

    for (k, r) in st.rows.iter().enumerate() {
        let row = (5 + k) as u32;
        ws.set_row_height(row, 12.0)?;
        write_date_cell(ws, row, 0, &r.date, &f_cell_date())?;
        ws.write_string_with_format(row, 1, &r.movement, &f_cell_right())?;
        ws.write_string_with_format(row, 2, &r.account, &f_cell_right())?;
        ws.write_string_with_format(row, 3, &r.treasury, &f_cell_right())?;
        ws.write_string_with_format(row, 4, &r.notes, &f_cell_right())?;
        ws.write_number_with_format(row, 5, z(num(&r.debit)), &f_int())?;
        ws.write_number_with_format(row, 6, z(num(&r.credit)), &f_int())?;
        ws.write_number_with_format(row, 7, z(num(&r.balance)), &f_int())?;

        fit.note_date(0);
        fit.note(1, &r.movement);
        fit.note(2, &r.account);
        fit.note(3, &r.treasury);
        fit.note(4, &r.notes);
        fit.note_num(5, num(&r.debit), 0);
        fit.note_num(6, num(&r.credit), 0);
        fit.note_num(7, num(&r.balance), 0);
    }

    let tr = (5 + st.rows.len()) as u32;
    ws.set_row_height(tr, 12.0)?;
    ws.write_string_with_format(tr, 0, "", &f_total())?;
    ws.write_string_with_format(tr, 1, "الإجمالي", &f_total())?;
    ws.write_string_with_format(tr, 2, "", &f_total())?;
    ws.write_string_with_format(tr, 3, "", &f_total())?;
    ws.write_string_with_format(tr, 4, "", &f_total())?;
    ws.write_number_with_format(tr, 5, z(st.debit_total), &f_total())?;
    ws.write_number_with_format(tr, 6, z(st.credit_total), &f_total())?;
    ws.write_number_with_format(tr, 7, z(st.balance), &f_total())?;
    fit.note_num_bold(5, st.debit_total, 0);
    fit.note_num_bold(6, st.credit_total, 0);
    fit.note_num_bold(7, st.balance, 0);

    fit.apply(ws, &[4])?;
    wb.save(path)
}

// ====================== تصدير الفاتورة (شراء / بيع) ======================

pub fn invoice_file_name(v: &crate::invoice::InvoiceView) -> String {
    let kind = if v.kind == 1 { "بيع" } else { "شراء" };
    safe_name(&format!(
        "فاتورة {} رقم {} - {}.xlsx",
        kind,
        v.no,
        date_ltr(&v.date)
    ))
}

pub fn export_invoice(
    db: &Db,
    v: &crate::invoice::InvoiceView,
    path: &std::path::Path,
) -> Result<(), String> {
    write_invoice_xlsx(path, db, v).map_err(|e| format!("تعذّر حفظ الملف: {}", e))
}

// كميات ممكن تبقى بكسر، والفلوس بتطلع من غير كسور زي باقي التقارير
fn f_qty() -> Format {
    seg(9.0).set_num_format("#,##0.###").set_align(FormatAlign::Right)
}

fn write_invoice_xlsx(
    path: &std::path::Path,
    db: &Db,
    v: &crate::invoice::InvoiceView,
) -> Result<(), XlsxError> {
    let title = if v.kind == 1 { "فاتورة بيع" } else { "فاتورة شراء" };
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    setup_sheet(ws, title)?;

    ws.set_row_height(0, 42.75)?;
    ws.write_string_with_format(0, 0, title, &f_title())?;
    ws.set_row_height(1, 12.0)?;
    let line1 = format!("رقم الفاتورة: {} - التاريخ: {}", v.no, date_ltr(&v.date));
    ws.write_string_with_format(1, 0, &line1, &f_sub())?;
    ws.set_row_height(2, 12.0)?;
    let account = crate::lists::account_text(&db.accounts, v.account, v.sub);
    let treasury = db
        .treasuries
        .iter()
        .find(|t| Some(t.id) == v.treasury)
        .map(|t| t.name.clone())
        .unwrap_or_default();
    let pay = if v.credit { "آجل" } else { "نقدي" };
    let line2 = format!(
        "الحساب: {} - الخزينة: {} - الدفع: {}",
        if account.is_empty() { "—" } else { &account },
        if treasury.is_empty() { "—" } else { &treasury },
        pay
    );
    ws.write_string_with_format(2, 0, &line2, &f_sub())?;
    ws.set_row_height(3, 12.0)?;

    let heads = ["رقم الصنف", "اسم الصنف", "الكمية", "السعر", "الإجمالي", "المتاح"];
    for (c, h) in heads.iter().enumerate() {
        ws.write_string_with_format(4, c as u16, *h, &f_head())?;
    }

    let mut fit = ColFit::new();
    for (c, h) in heads.iter().enumerate() {
        fit.note_bold(c, h);
    }
    for (k, l) in v.lines.iter().enumerate() {
        let row = (5 + k) as u32;
        ws.set_row_height(row, 12.0)?;
        ws.write_number_with_format(row, 0, (l.row + 1) as f64, &f_cell_center())?;
        ws.write_string_with_format(row, 1, &l.name, &f_cell_right())?;
        ws.write_number_with_format(row, 2, z(l.qty), &f_qty())?;
        ws.write_number_with_format(row, 3, z(l.price), &f_int())?;
        ws.write_number_with_format(row, 4, z(l.total), &f_int())?;
        if l.service {
            ws.write_string_with_format(row, 5, "—", &f_cell_center())?;
        } else {
            ws.write_number_with_format(row, 5, z(l.stock), &f_qty())?;
        }
        fit.note(0, &(l.row + 1).to_string());
        fit.note(1, &l.name);
        fit.note_num(2, l.qty, 0);
        fit.note_num(3, l.price, 0);
        fit.note_num(4, l.total, 0);
        fit.note(5, if l.service { "—" } else { "" });
    }

    let tr = (5 + v.lines.len()) as u32;
    ws.set_row_height(tr, 12.0)?;
    ws.write_string_with_format(tr, 0, "", &f_total())?;
    ws.write_string_with_format(tr, 1, "إجمالي الفاتورة", &f_total())?;
    ws.write_string_with_format(tr, 2, "", &f_total())?;
    ws.write_string_with_format(tr, 3, "", &f_total())?;
    ws.write_number_with_format(tr, 4, z(v.total), &f_total())?;
    ws.write_string_with_format(tr, 5, "", &f_total())?;
    fit.note_num_bold(4, v.total, 0);

    if !v.notes.trim().is_empty() {
        let nr = tr + 1;
        ws.set_row_height(nr, 12.0)?;
        ws.write_string_with_format(nr, 0, &format!("ملاحظات: {}", v.notes), &f_cell_right())?;
        fit.note(0, &v.notes);
    }

    fit.apply(ws, &[1])?;
    wb.save(path)
}
