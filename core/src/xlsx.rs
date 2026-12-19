// تصدير التقارير لملفات Excel (.xlsx) — مشترك بين الواجهتين.

use chrono::NaiveDate;
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook, XlsxError};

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

fn f_cell_date() -> Format {
    f_cell_right()
}

fn f_num() -> Format {
    seg(9.0).set_num_format("#,##0.00").set_align(FormatAlign::Right)
}

fn f_total() -> Format {
    bordered(seg(9.0).set_bold().set_background_color(Color::RGB(GRAY_FILL)))
        .set_align(FormatAlign::Right)
        .set_align(FormatAlign::VerticalCenter)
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
        ws.write_number_with_format(row, 3, z(r.opening), &f_num())?;
        ws.write_number_with_format(row, 4, z(r.sales), &f_num())?;
        ws.write_number_with_format(row, 5, z(r.purchases), &f_num())?;
        ws.write_number_with_format(row, 6, z(r.balance), &f_num())?;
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

    // العرض في rust_xlsxwriter بيزيد 0.71 عن اللي بيتخزن، فبنطرحه عشان يطابق ملف القديم بالظبط
    for (c, w) in [5.5703125, 13.0, 25.0, 12.5, 10.0, 10.0, 12.5].iter().enumerate() {
        ws.set_column_width(c as u16, w - 0.7109375)?;
    }
    wb.save(path)
}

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
            Some(v) => { sum_in += v; ws.write_number_with_format(row, 3, z(v), &f_num())?; }
            None => { ws.write_number_with_format(row, 3, 0.0, &f_num())?; }
        }
        match r.outgo {
            Some(v) => { sum_out += v; ws.write_number_with_format(row, 4, z(v), &f_num())?; }
            None => { ws.write_number_with_format(row, 4, 0.0, &f_num())?; }
        }
        match r.balance {
            Some(v) => { ws.write_number_with_format(row, 5, z(v), &f_num())?; }
            None => { ws.write_number_with_format(row, 5, 0.0, &f_num())?; }
        }
        ws.write_string_with_format(row, 6, &r.account, &f_cell_right())?;
        ws.write_string_with_format(row, 7, &r.notes, &f_cell_right())?;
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

    for (c, w) in [5.5703125, 15.0, 12.5, 12.5, 12.5, 12.5, 15.875, 33.125].iter().enumerate() {
        ws.set_column_width(c as u16, w - 0.7109375)?;
    }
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

// ====================== تصدير الحساب (ملف واحد: خزينة + مخزن + بنك) ======================
// الشكل مطابق لصورة البرنامج القديم: شريط كحلي لكل قسم، صف عناوين أزرق فاتح،
// عمود «الرصيد» أصفر فاتح، وسطر إجمالي أخضر في جدولي الخزينة.

const NAVY_BAR: u32 = 0x4B6B82;
const HEAD_BLUE: u32 = 0xDCE6EF;
const TOTAL_GREEN: u32 = 0xE4EDE8;
const BAL_YELLOW: u32 = 0xFEF8E0;
const CELL_LINE: u32 = 0xB7C4CC;

fn f_report_title() -> Format {
    Format::new()
        .set_font_name("Segoe UI")
        .set_font_size(11.0)
        .set_bold()
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
}

fn f_bar() -> Format {
    // عناوين الأقسام في تصدير الحصحصة بنفس خط عناوين التصدير في الملفات التانية
    Format::new()
        .set_font_name("justagain DIN")
        .set_font_size(14.0)
        .set_bold()
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(NAVY_BAR))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
}

fn boxed(f: Format) -> Format {
    f.set_border_top(FormatBorder::Thin)
        .set_border_bottom(FormatBorder::Thin)
        .set_border_left(FormatBorder::Thin)
        .set_border_right(FormatBorder::Thin)
        .set_border_top_color(Color::RGB(CELL_LINE))
        .set_border_bottom_color(Color::RGB(CELL_LINE))
        .set_border_left_color(Color::RGB(CELL_LINE))
        .set_border_right_color(Color::RGB(CELL_LINE))
}

fn f_r_head() -> Format {
    boxed(
        Format::new()
            .set_font_name("Segoe UI")
            .set_font_size(9.0)
            .set_bold()
            .set_font_color(Color::RGB(0x1F3A4D))
            .set_background_color(Color::RGB(HEAD_BLUE)),
    )
    .set_align(FormatAlign::Center)
    .set_align(FormatAlign::VerticalCenter)
}

fn f_r_txt() -> Format {
    boxed(Format::new().set_font_name("Segoe UI").set_font_size(9.0))
        .set_align(FormatAlign::Right)
        .set_align(FormatAlign::VerticalCenter)
}

fn f_r_center() -> Format {
    boxed(Format::new().set_font_name("Segoe UI").set_font_size(9.0))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
}

fn f_r_num() -> Format {
    boxed(
        Format::new()
            .set_font_name("Segoe UI")
            .set_font_size(9.0)
            .set_num_format("#,##0.##"),
    )
    .set_align(FormatAlign::Right)
    .set_align(FormatAlign::VerticalCenter)
}

// عمود الرصيد: أصفر فاتح زي الصورة
fn f_r_bal() -> Format {
    f_r_num().set_background_color(Color::RGB(BAL_YELLOW))
}

fn f_r_total_num() -> Format {
    boxed(
        Format::new()
            .set_font_name("Segoe UI")
            .set_font_size(9.0)
            .set_bold()
            .set_num_format("#,##0.##")
            .set_background_color(Color::RGB(TOTAL_GREEN)),
    )
    .set_align(FormatAlign::Right)
    .set_align(FormatAlign::VerticalCenter)
}

fn f_r_total_txt() -> Format {
    boxed(
        Format::new()
            .set_font_name("Segoe UI")
            .set_font_size(9.0)
            .set_bold()
            .set_background_color(Color::RGB(TOTAL_GREEN)),
    )
    .set_align(FormatAlign::Center)
    .set_align(FormatAlign::VerticalCenter)
}

const TREASURY_HEADS: [&str; 8] = ["م", "الحركة", "التاريخ", "وارد", "منصرف", "الرصيد", "الحساب", "ملاحظات"];
const STOCK_HEADS: [&str; 6] = ["م", "اسم الصنف", "رصيد سابق", "توزيع", "شراء", "الرصيد"];

// جدول حركة خزينة: بيرجع رقم الصف اللي بعده
fn write_treasury_block(
    ws: &mut rust_xlsxwriter::Worksheet,
    mut row: u32,
    rows: &[Stmt],
) -> Result<u32, XlsxError> {
    ws.set_row_height(row, 18.0)?;
    for (c, h) in TREASURY_HEADS.iter().enumerate() {
        ws.write_string_with_format(row, c as u16, *h, &f_r_head())?;
    }
    row += 1;

    let (mut sum_in, mut sum_out) = (0.0, 0.0);
    let mut last_bal = 0.0;
    for r in rows {
        ws.set_row_height(row, 16.5)?;
        ws.write_number_with_format(row, 0, r.serial as f64, &f_r_center())?;
        ws.write_string_with_format(row, 1, &r.movement, &f_r_txt())?;
        ws.write_string_with_format(row, 2, date_ltr(&r.date), &f_r_txt())?;
        match r.income {
            Some(v) => {
                sum_in += v;
                ws.write_number_with_format(row, 3, z(v), &f_r_num())?;
            }
            None => {
                ws.write_string_with_format(row, 3, "", &f_r_num())?;
            }
        }
        match r.outgo {
            Some(v) => {
                sum_out += v;
                ws.write_number_with_format(row, 4, z(v), &f_r_num())?;
            }
            None => {
                ws.write_string_with_format(row, 4, "", &f_r_num())?;
            }
        }
        match r.balance {
            Some(v) => {
                last_bal = v;
                ws.write_number_with_format(row, 5, z(v), &f_r_bal())?;
            }
            None => {
                ws.write_string_with_format(row, 5, "", &f_r_bal())?;
            }
        }
        ws.write_string_with_format(row, 6, &r.account, &f_r_txt())?;
        ws.write_string_with_format(row, 7, &r.notes, &f_r_txt())?;
        row += 1;
    }

    // سطر الإجمالي: وارد، منصرف، والرصيد الختامي
    ws.set_row_height(row, 17.0)?;
    for c in 0..3u16 {
        ws.write_string_with_format(row, c, "", &f_r_total_txt())?;
    }
    ws.write_number_with_format(row, 3, z(sum_in), &f_r_total_num())?;
    ws.write_number_with_format(row, 4, z(sum_out), &f_r_total_num())?;
    ws.write_number_with_format(row, 5, z(last_bal), &f_r_total_num())?;
    for c in 6..8u16 {
        ws.write_string_with_format(row, c, "", &f_r_total_txt())?;
    }
    Ok(row + 1)
}

// جدول حركة المخزن: بيرجع رقم الصف اللي بعده
fn write_stock_block(
    ws: &mut rust_xlsxwriter::Worksheet,
    mut row: u32,
    rows: &[StockRow],
) -> Result<u32, XlsxError> {
    ws.set_row_height(row, 18.0)?;
    for (c, h) in STOCK_HEADS.iter().enumerate() {
        ws.write_string_with_format(row, c as u16, *h, &f_r_head())?;
    }
    row += 1;
    for (k, r) in rows.iter().enumerate() {
        ws.set_row_height(row, 16.5)?;
        ws.write_number_with_format(row, 0, (k + 1) as f64, &f_r_center())?;
        ws.write_string_with_format(row, 1, &r.name, &f_r_txt())?;
        ws.write_number_with_format(row, 2, z(r.opening), &f_r_num())?;
        ws.write_number_with_format(row, 3, z(r.sales), &f_r_num())?;
        ws.write_number_with_format(row, 4, z(r.purchases), &f_r_num())?;
        ws.write_number_with_format(row, 5, z(r.balance), &f_r_bal())?;
        row += 1;
    }
    Ok(row)
}

fn bar(ws: &mut rust_xlsxwriter::Worksheet, row: u32, last_col: u16, text: &str) -> Result<(), XlsxError> {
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

    for (c, w) in [6.0, 20.0, 14.0, 14.0, 14.0, 14.0, 16.0, 34.0].iter().enumerate() {
        ws.set_column_width(c as u16, w - 0.7109375)?;
    }

    let mut row = 0u32;
    ws.set_row_height(row, 20.0)?;
    let head = format!("التاريخ :  {} - {}", date_ltr(&f.format("%Y-%m-%d").to_string()), date_ltr(&t.format("%Y-%m-%d").to_string()));
    ws.merge_range(row, 0, row, 7, head.as_str(), &f_report_title())?;
    row += 1;

    // ١) حركة الخزينة (درج النقدية)
    // القسم الأول: حركة درج النقدية (بعنوان «حركة الخزينة» زي الصورة بالحرف)
    let drawer_rows = match drawer_treasury(db) {
        Some(tid) => statement_data(db, tid, f, t),
        None => Vec::new(),
    };
    bar(ws, row, 7, "حركة الخزينة")?;
    row += 1;
    row = write_treasury_block(ws, row, &drawer_rows)?;

    // ٢) تقرير حركة مخزن
    let stock_rows = crate::stock::rows(db, f, t);
    bar(ws, row, 5, "تقرير حركة مخزن")?;
    row += 1;
    row = write_stock_block(ws, row, &stock_rows)?;

    // ٣) الخزينة: البنك
    row += 1; // سطر فاضي زي الصورة
    let bank_rows = match bank_treasury(db) {
        Some(tid) => statement_data(db, tid, f, t),
        None => Vec::new(),
    };
    bar(ws, row, 7, "الخزينة: البنك")?;
    row += 1;
    write_treasury_block(ws, row, &bank_rows)?;
    wb.save(path)
}
