// تصدير الحصحصة بصيغتين إضافيتين بنفس محتوى ملف Excel:
//   • PDF على ورق A4 (عمودي، بنفس هوامش وإعداد الطباعة في الورقة)
//   • صورة PNG مقصوصة على حدود الجدول بالضبط، من غير أي هامش حواليه
// الرسم بيتم عن طريق SVG واحد: resvg بيحوّله صورة، وsvg2pdf بيحوّله PDF متجهي
// (النص بيتحوّل مسارات، فلا يعتمد على وجود خط على جهاز المستخدم).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use chrono::NaiveDate;

use crate::model::Db;
use crate::stock::StockRow;
use crate::treasury::Stmt;
use crate::xlsx::{self, num_text};

// ====================== مقاسات الورق والنص (نقطة = 1/72 بوصة) ======================
const A4_W: f64 = 595.28;
const A4_H: f64 = 841.89;
const MARGIN_X: f64 = 28.8; // 0.4 بوصة — نفس هامش ورقة Excel
const MARGIN_Y: f64 = 36.0; // 0.5 بوصة
const PRINT_W: f64 = A4_W - 2.0 * MARGIN_X;
const PRINT_H: f64 = A4_H - 2.0 * MARGIN_Y;

/// خطوط التصدير مضمَّنة داخل البرنامج بنفس الملفات اللي بيستخدمها ملف Excel:
/// «justagain Segoe UI» لكل النصوص و«justagain DIN» لشرائط الأقسام.
/// لازم اسم عائلة واحد في كل نص: قائمة عائلات في SVG بتخلّي بعض الرموز (زي *)
/// تتجه لخط بديل ناقص، فتطلع مربعات.
const FONT_SEGOE: &[u8] = include_bytes!("../assets/fonts/JustagainSegoeUI-Regular.ttf");
const FONT_DIN: &[u8] = include_bytes!("../assets/fonts/JustagainDIN-Regular.ttf");
const FAM_SEGOE: &str = "justagain Segoe UI";
const FAM_DIN: &str = "justagain DIN";
const F_CELL: f64 = 9.0;
const F_BAR: f64 = 19.0;
const ROW_H: f64 = 15.0;
const BAR_H: f64 = 29.25;
const CELL_PAD: f64 = 3.0;
/// 96dpi (اللي عروض الأعمدة محسوبة عليه) → 72dpi (نقاط الطباعة)
const PX_TO_PT: f64 = 0.75;
/// حشو الخلية زي ورقة Excel: هامش داخلي 4 + هامش إضافي 10 بكسل
const CELL_EXTRA_PT: f64 = 14.0 * 0.75;
/// مقياس صورة PNG (2 = 192dpi)
const PNG_SCALE: f64 = 2.0;

// ألوان ورقة Excel نفسها
const C_DATE_FILL: &str = "#E8EEF4";
const C_DATE_FONT: &str = "#1F3547";
const C_TITLE_FILL: &str = "#4A6B82";
const C_TITLE_FONT: &str = "#FFFFFF";
const C_HEAD_FILL: &str = "#DCE6EE";
const C_HEAD_FONT: &str = "#1F3547";
const C_ROW_A: &str = "#FFFFFF";
const C_ROW_B: &str = "#F4F7FA";
const C_TOTAL_FILL: &str = "#E4EEE7";
const C_TOTAL_FONT: &str = "#1E3D2B";
const C_BAL_FILL: &str = "#FFF8E1";
const C_TEXT: &str = "#2D3748";
const C_NEG: &str = "#B03A2E";
const C_BORDER: &str = "#CBD5DE";

#[derive(Clone, Copy, PartialEq)]
enum Align {
    Center,
    Right,
}

#[derive(Clone)]
struct Cell {
    text: String,
    align: Align,
    bold: bool,
    neg: bool,
    /// عمود الرصيد: خلفية صفراء فاتحة
    bal: bool,
    /// أسطر النص بعد اللف (عمود الملاحظات)؛ فاضية معناها سطر واحد = text
    lines: Vec<String>,
    /// نص بيتحسب في عرض العمود بس ومابيترسمش (زي الرصيد في صفوف الحركة)
    hidden: bool,
}

impl Cell {
    fn text(text: impl Into<String>, align: Align) -> Self {
        Cell { text: text.into(), align, bold: false, neg: false, bal: false, lines: Vec::new(), hidden: false }
    }
    fn num(v: Option<f64>) -> Self {
        match v {
            Some(v) => Cell {
                text: num_text(v, 0),
                align: Align::Right,
                bold: false,
                neg: v < 0.0,
                bal: false,
                lines: Vec::new(),
                hidden: false,
            },
            None => Cell::text("", Align::Right),
        }
    }
    fn empty() -> Self {
        Cell::text("", Align::Right)
    }
}

#[derive(Clone, PartialEq)]
enum Kind {
    DateBar,
    Section,
    Head,
    Data { band: bool },
    Total,
    Spacer,
}

#[derive(Clone)]
struct Row {
    kind: Kind,
    h: f64,
    /// نص الشريط (تاريخ/عنوان قسم)
    text: String,
    cells: Vec<Cell>,
}

impl Row {
    fn bar(kind: Kind, text: impl Into<String>) -> Self {
        let h = if kind == Kind::Section { BAR_H } else { ROW_H };
        Row { kind, h, text: text.into(), cells: Vec::new() }
    }
}

struct Col {
    w: f64,
}

// ====================== بناء الصفوف ======================

fn day_text(raw: &str) -> String {
    let s = raw.trim();
    for f in ["%Y-%m-%d", "%d/%m/%Y", "%d-%m-%Y"] {
        if let Ok(d) = NaiveDate::parse_from_str(s, f) {
            return d.format("%d/%m/%Y").to_string();
        }
    }
    s.to_string()
}

/// يقسّم النص على أسطر بحيث كل سطر يدخل في عرض العمود
fn wrap_text(text: &str, col_w: f64) -> Vec<String> {
    let usable = (col_w - 2.0 * CELL_PAD).max(1.0);
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let cand = if cur.is_empty() { word.to_string() } else { format!("{} {}", cur, word) };
        let w = measure(&cand, F_CELL, false);
        if w <= usable || cur.is_empty() {
            cur = cand;
        } else {
            lines.push(std::mem::take(&mut cur));
            cur = word.to_string();
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn notes_lines(text: &str, col_w: f64) -> usize {
    let w = measure(text, F_CELL, false);
    let usable = (col_w - 2.0 * CELL_PAD).max(1.0);
    ((w / usable).ceil() as usize).max(1)
}

fn head_row(heads: &[&str]) -> Row {
    Row {
        kind: Kind::Head,
        h: ROW_H,
        text: String::new(),
        cells: heads
            .iter()
            .map(|h| Cell { text: (*h).to_string(), align: Align::Center, bold: true, neg: false, bal: false, lines: Vec::new(), hidden: false })
            .collect(),
    }
}

fn treasury_rows(rows: &[Stmt], main: Option<&str>, notes_w: f64) -> Vec<Row> {
    let mut out = vec![head_row(&xlsx::TREASURY_HEADS)];
    let (mut sum_in, mut sum_out, mut last_bal) = (0.0, 0.0, 0.0);
    for (k, r) in rows.iter().enumerate() {
        if let Some(v) = r.income {
            sum_in += v;
        }
        if let Some(v) = r.outgo {
            sum_out += v;
        }
        if let Some(v) = r.balance {
            last_bal = v;
        }
        // قاعدة التصدير: عمود الرصيد بيظهر في صف «رصيد سابق» وفي الإجمالي بس،
        // وباقي صفوف الحركة بتفضل فاضية (والقيمة بتتحسب في عرض العمود بس عشان
        // عرضه يفضل زي ملف Excel بالظبط).
        let mut bal = Cell::num(r.balance);
        bal.bal = true;
        if r.movement.trim() != "رصيد سابق" {
            bal.hidden = true;
        }
        let wrapped = wrap_text(&r.notes, notes_w);
        let lines = wrapped.len();
        out.push(Row {
            kind: Kind::Data { band: k % 2 == 1 },
            h: ROW_H * lines as f64,
            text: String::new(),
            cells: vec![
                Cell::text(r.serial.to_string(), Align::Center),
                Cell::text(r.movement.clone(), Align::Right),
                Cell::text(day_text(&r.date), Align::Center),
                Cell::num(r.income),
                Cell::num(r.outgo),
                bal,
                Cell::text(xlsx::shown_account(&r.account, main).to_string(), Align::Right),
                Cell { text: r.notes.clone(), align: Align::Right, bold: false, neg: false, bal: false, lines: wrapped, hidden: false },
            ],
        });
    }
    let mut total = vec![
        Cell::empty(),
        Cell::empty(),
        Cell::empty(),
        Cell::num(Some(sum_in)),
        Cell::num(Some(sum_out)),
        Cell::num(Some(last_bal)),
        Cell::empty(),
        Cell::empty(),
    ];
    for c in total.iter_mut() {
        c.bold = true;
    }
    out.push(Row { kind: Kind::Total, h: ROW_H, text: String::new(), cells: total });
    out
}

fn stock_rows(rows: &[StockRow]) -> Vec<Row> {
    let mut out = vec![head_row(&xlsx::STOCK_HEADS)];
    for (k, r) in rows.iter().enumerate() {
        out.push(Row {
            kind: Kind::Data { band: k % 2 == 1 },
            h: ROW_H,
            text: String::new(),
            cells: vec![
                Cell::text((k + 1).to_string(), Align::Center),
                Cell::text(r.name.clone(), Align::Right),
                Cell::num(Some(r.opening)),
                Cell::num(Some(r.sales)),
                Cell::num(Some(r.purchases)),
                Cell {
                    text: num_text(r.balance, 0),
                    align: Align::Right,
                    bold: true,
                    neg: r.balance < 0.0,
                    bal: false,
                    lines: Vec::new(),
                    hidden: false,
                },
            ],
        });
    }
    out
}

// ====================== عرض الأعمدة ======================
// نفس منطق ورقة Excel: أوسع نص في كل عمود + الحشو، وعمود الملاحظات بحد أقصى.
fn columns(rows: &[Row]) -> Vec<Col> {
    let n = xlsx::TREASURY_HEADS.len();
    let mut px = vec![0.0f64; n];
    for r in rows {
        for (c, cell) in r.cells.iter().enumerate().take(n) {
            if cell.text.is_empty() {
                continue;
            }
            let w = measure(&cell.text, F_CELL, false);
            if w > px[c] {
                px[c] = w;
            }
        }
    }
    // عمود الترقيم والتاريخ على الأقل بحجم العنوان
    for (c, h) in xlsx::TREASURY_HEADS.iter().enumerate() {
        let w = measure(h, F_CELL, true);
        if w > px[c] {
            px[c] = w;
        }
    }
    let mut cols = Vec::with_capacity(n);
    for (c, p) in px.iter().enumerate() {
        let mut w = p + CELL_EXTRA_PT;
        if c == 7 {
            w = w.min(crate::fontmetrics::NOTES_MAX_WIDTH_PX * PX_TO_PT);
        }
        cols.push(Col { w: w.max(18.0) });
    }
    cols
}

// ====================== التقسيم على صفحات A4 ======================
/// يرجع صفحات، كل صفحة قائمة (ارتفاع الصف، الصف) بإحداثيات من أعلى الصفحة.
fn paginate(rows: Vec<Row>, page_h: f64) -> Vec<Vec<(f64, Row)>> {
    let mut pages: Vec<Vec<(f64, Row)>> = Vec::new();
    let mut cur: Vec<(f64, Row)> = Vec::new();
    let mut y = 0.0;
    let mut section_head: Option<Row> = None;
    for row in rows {
        if matches!(row.kind, Kind::Head) {
            section_head = Some(row.clone());
        }
        let need_break = y + row.h > page_h && !cur.is_empty();
        if need_break {
            pages.push(std::mem::take(&mut cur));
            y = 0.0;
            // رأس الأعمدة بيتكرر أعلى الصفحة الجديدة
            if matches!(row.kind, Kind::Data { .. } | Kind::Total) {
                if let Some(h) = &section_head {
                    y += h.h;
                    cur.push((0.0, h.clone()));
                }
            }
        }
        cur.push((y, row.clone()));
        y += row.h;
    }
    if !cur.is_empty() {
        pages.push(cur);
    }
    pages
}

// ====================== رسم SVG ======================
fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in clean(s).chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn rect(x: f64, y: f64, w: f64, h: f64, fill: &str) -> String {
    format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>",
        x, y, w, h, fill
    )
}

fn line(x1: f64, y: f64, x2: f64) -> String {
    format!(
        "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"0.6\"/>",
        x1, y, x2, y, C_BORDER
    )
}

/// نص واحد في الـ SVG. عائلة واحدة بالاسم: DIN لشرائط الأقسام، وغيرها Segoe UI.
/// ملفات الخطوط فيها وزن Regular فقط، فالتعريض بيتعمل بحدّة رفيعة حول الحروف
/// (نفس فكرة العريض في Excel) بدل ما نطلب وزنًا غير موجود.
/// إطار الجدول الخارجي مرسوم جوّه الحدود بنصف سماكة الخط، عشان يبان كامل
/// زي إطار الخلايا في Excel بدل ما يتقصّ عند حد الصورة.
fn outline(w: f64, h: f64) -> String {
    let t = 0.3;
    format!(
        "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"0.6\"/>",
        t,
        t,
        (w - 2.0 * t).max(0.0),
        (h - 2.0 * t).max(0.0),
        C_BORDER
    )
}

fn vline(x: f64, y: f64, h: f64) -> String {
    format!(
        "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"0.6\"/>",
        x,
        y,
        x,
        y + h,
        C_BORDER
    )
}

fn text_at(x: f64, y: f64, size: f64, fill: &str, bold: bool, anchor: &str, din: bool, s: &str) -> String {
    if s.is_empty() {
        return String::new();
    }
    let weight = if bold {
        format!(
            " stroke=\"{}\" stroke-width=\"{:.2}\" stroke-linejoin=\"round\"",
            fill,
            size * 0.035
        )
    } else {
        String::new()
    };
    format!(
        "<text x=\"{:.2}\" y=\"{:.2}\" font-family=\"{}\" font-size=\"{:.2}\" fill=\"{}\"{} text-anchor=\"{}\">{}</text>",
        x,
        y,
        if din { FAM_DIN } else { FAM_SEGOE },
        size,
        fill,
        weight,
        anchor,
        esc(s)
    )
}

fn baseline(y: f64, h: f64, size: f64) -> f64 {
    y + h / 2.0 + size * 0.36
}

/// يرسم صفًا واحدًا داخل عرض الجدول
fn row_svg(row: &Row, y: f64, cols: &[Col], total_w: f64) -> String {
    let mut out = String::new();
    match row.kind {
        Kind::DateBar => {
            out.push_str(&rect(0.0, y, total_w, row.h, C_DATE_FILL));
            out.push_str(&text_at(total_w / 2.0, baseline(y, row.h, F_CELL), F_CELL, C_DATE_FONT, true, "middle", false, &row.text));
            out.push_str(&line(0.0, y, total_w));
            out.push_str(&line(0.0, y + row.h, total_w));
            // الشريط المدمج في Excel له إطار على أطرافه بس، من غير فواصل داخلية
            out.push_str(&vline(0.0, y, row.h));
            out.push_str(&vline(total_w, y, row.h));
        }
        Kind::Section => {
            out.push_str(&rect(0.0, y, total_w, row.h, C_TITLE_FILL));
            out.push_str(&text_at(total_w / 2.0, baseline(y, row.h, F_BAR), F_BAR, C_TITLE_FONT, true, "middle", true, &row.text));
            out.push_str(&vline(0.0, y, row.h));
            out.push_str(&vline(total_w, y, row.h));
        }
        Kind::Spacer => {}
        Kind::Head | Kind::Data { .. } | Kind::Total => {
            let fill = match row.kind {
                Kind::Head => C_HEAD_FILL,
                Kind::Total => C_TOTAL_FILL,
                Kind::Data { band } => {
                    if band {
                        C_ROW_B
                    } else {
                        C_ROW_A
                    }
                }
                _ => C_ROW_A,
            };
            out.push_str(&rect(0.0, y, total_w, row.h, fill));
            let mut x = total_w;
            for (c, col) in cols.iter().enumerate() {
                // الخلفية الصفراء لعمود الرصيد في صفوف الحركة بس؛ صف الإجمالي بياخد
                // لون الصف نفسه زي ملف Excel
                let cell_fill = if c == 5 && !matches!(row.kind, Kind::Head | Kind::Total) {
                    C_BAL_FILL
                } else {
                    fill
                };
                if cell_fill != fill {
                    out.push_str(&rect(x - col.w, y, col.w, row.h, cell_fill));
                }
                if let Some(cell) = row.cells.get(c) {
                    if !cell.text.is_empty() && !cell.hidden {
                        let (color, bold) = match row.kind {
                            Kind::Head => (C_HEAD_FONT, true),
                            Kind::Total => (C_TOTAL_FONT, true),
                            _ => (if cell.neg { C_NEG } else { C_TEXT }, cell.bold),
                        };
                        let (tx, anchor) = match cell.align {
                            Align::Center => (x - col.w / 2.0, "middle"),
                            Align::Right => (x - CELL_PAD, "end"),
                        };
                        if cell.lines.len() > 1 {
                            let lh = row.h / cell.lines.len() as f64;
                            for (i, l) in cell.lines.iter().enumerate() {
                                let ly = y + lh * i as f64;
                                out.push_str(&text_at(tx, baseline(ly, lh, F_CELL), F_CELL, color, bold, anchor, false, l));
                            }
                        } else {
                            out.push_str(&text_at(tx, baseline(y, row.h, F_CELL), F_CELL, color, bold, anchor, false, &cell.text));
                        }
                    }
                }
                x -= col.w;
            }
            out.push_str(&line(0.0, y, total_w));
            out.push_str(&line(0.0, y + row.h, total_w));
            // فواصل الأعمدة: كل خلية في Excel لها إطار من الجهات الأربع
            let mut vx = total_w;
            out.push_str(&vline(vx, y, row.h));
            for col in cols.iter() {
                vx -= col.w;
                out.push_str(&vline(vx, y, row.h));
            }
        }
    }
    out
}

fn svg_open(w: f64, h: f64, view: (f64, f64, f64, f64)) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{:.2}\" height=\"{:.2}\" viewBox=\"{:.2} {:.2} {:.2} {:.2}\">",
        w, h, view.0, view.1, view.2, view.3
    )
}

// ====================== الكتابة على القرص ======================
/// قاعدة خطوط الرسم: الخطوط المضمَّنة فقط، بلا أي خط من الجهاز.
/// كده الصورة والـ PDF بيطلعوا بنفس الشكل على أي ويندوز، ومن غير مفاجآت.
fn fontdb() -> std::sync::Arc<usvg::fontdb::Database> {
    static DB: std::sync::OnceLock<std::sync::Arc<usvg::fontdb::Database>> = std::sync::OnceLock::new();
    DB.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_font_data(FONT_SEGOE.to_vec());
        db.load_font_data(FONT_DIN.to_vec());
        std::sync::Arc::new(db)
    })
    .clone()
}

/// واجهة الخط المضمَّن، مرة واحدة
fn face(din: bool) -> &'static rustybuzz::Face<'static> {
    static SEG: std::sync::OnceLock<rustybuzz::Face<'static>> = std::sync::OnceLock::new();
    static DIN: std::sync::OnceLock<rustybuzz::Face<'static>> = std::sync::OnceLock::new();
    if din {
        DIN.get_or_init(|| rustybuzz::Face::from_slice(FONT_DIN, 0).expect("خط DIN المضمَّن"))
    } else {
        SEG.get_or_init(|| rustybuzz::Face::from_slice(FONT_SEGOE, 0).expect("خط Segoe UI المضمَّن"))
    }
}

/// عرض النص بالنقطة بنفس الخط اللي بيترسم بيه فعلًا (تشكيل عربي حقيقي،
/// فالحروف المتصلة بتتحسب بعرضها الصح بدل تقدير من جدول جاهز)
fn measure(text: &str, size_pt: f64, din: bool) -> f64 {
    let t = clean(text);
    if t.is_empty() {
        return 0.0;
    }
    let f = face(din);
    let mut buf = rustybuzz::UnicodeBuffer::new();
    buf.push_str(&t);
    let shaped = rustybuzz::shape(f, &[], buf);
    let sum: i64 = shaped.glyph_positions().iter().map(|p| p.x_advance as i64).sum();
    sum as f64 / f.units_per_em() as f64 * size_pt
}

/// علامات التحكم في اتجاه النص (مش حروف) — بتتشال قبل الرسم والقياس
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(*c as u32, 0x200E | 0x200F | 0x061C | 0x202A..=0x202E | 0x2066..=0x2069))
        .collect()
}

fn png_bytes(svg: &str) -> Result<Vec<u8>, String> {
    let mut opt = usvg::Options::default();
    opt.fontdb = fontdb();
    let tree = usvg::Tree::from_str(svg, &opt).map_err(|e| format!("تعذّر تجهيز الصورة: {}", e))?;
    let size = tree.size();
    let (w, h) = (
        (size.width() * PNG_SCALE as f32).round().max(1.0) as u32,
        (size.height() * PNG_SCALE as f32).round().max(1.0) as u32,
    );
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h).ok_or("تعذّر إنشاء الصورة")?;
    pixmap.fill(resvg::tiny_skia::Color::WHITE);
    let t = resvg::tiny_skia::Transform::from_scale(PNG_SCALE as f32, PNG_SCALE as f32);
    resvg::render(&tree, t, &mut pixmap.as_mut());
    pixmap.encode_png().map_err(|e| format!("تعذّر ترميز PNG: {}", e))
}

/// يبني PDF من صفحات SVG، كل صفحة على ورقة A4
fn pdf_bytes(pages: &[String]) -> Result<Vec<u8>, String> {
    use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref};

    let mut opt = usvg::Options::default();
    opt.fontdb = fontdb();

    let mut pdf = Pdf::new();
    let mut alloc = Ref::new(1);
    let catalog = alloc.bump();
    let page_tree = alloc.bump();
    pdf.catalog(catalog).pages(page_tree);

    let mut page_ids = Vec::with_capacity(pages.len());
    for _ in pages {
        page_ids.push(alloc.bump());
    }
    pdf.pages(page_tree).count(pages.len() as i32).kids(page_ids.iter().copied());

    let xname = Name(b"S1");
    for (i, svg) in pages.iter().enumerate() {
        let tree = usvg::Tree::from_str(svg, &opt).map_err(|e| format!("تعذّر تجهيز الصفحة: {}", e))?;
        let (chunk, svg_id) = svg2pdf::to_chunk(&tree, svg2pdf::ConversionOptions::default())
            .map_err(|e| format!("تعذّر تحويل الصفحة: {}", e))?;
        let mut map = HashMap::new();
        let chunk = chunk.renumber(|old| *map.entry(old).or_insert_with(|| alloc.bump()));
        let svg_ref = *map.get(&svg_id).ok_or("تعذّر ربط الرسم بالصفحة")?;

        let content_id = alloc.bump();
        let page_id = page_ids[i];
        let mut page = pdf.page(page_id);
        page.media_box(Rect::new(0.0, 0.0, A4_W as f32, A4_H as f32));
        page.parent(page_tree);
        page.contents(content_id);
        let mut res = page.resources();
        res.x_objects().pair(xname, svg_ref);
        res.finish();
        page.finish();

        let mut content = Content::new();
        content.transform([
            PRINT_W as f32,
            0.0,
            0.0,
            PRINT_H as f32,
            MARGIN_X as f32,
            MARGIN_Y as f32,
        ]);
        content.x_object(xname);
        pdf.stream(content_id, &content.finish());
        pdf.extend(&chunk);
    }

    let info = alloc.bump();
    pdf.document_info(info).title(pdf_writer::TextStr("تصدير الحساب"));
    Ok(pdf.finish())
}

// ====================== نقطة الدخول ======================
/// يكتب PDF و PNG بجوار ملف Excel المُصدَّر وبنفس الاسم.
pub fn export_pdf_png(
    db: &Db,
    from: &str,
    to: &str,
    xlsx_path: &Path,
) -> Result<(PathBuf, PathBuf), String> {
    let (f, t) = (xlsx::parse_day(from)?, xlsx::parse_day(to)?);
    let sec = xlsx::account_sections(db, f, t);
    let main = sec.main_name.as_deref();

    // عرض عمود الملاحظات لازم يُعرف قبل بناء الصفوف (عشان التفاف النص وارتفاع الصف)
    let mut notes_px = 0.0f64;
    for r in sec.drawer.iter().chain(sec.bank.iter()) {
        notes_px = notes_px.max(measure(&r.notes, F_CELL, false));
    }
    let notes_w = (notes_px + CELL_EXTRA_PT)
        .min(crate::fontmetrics::NOTES_MAX_WIDTH_PX * PX_TO_PT)
        .max(18.0);

    let mut rows: Vec<Row> = Vec::new();
    rows.push(Row::bar(
        Kind::DateBar,
        format!(
            "التاريخ :   \u{2066}{} - {}\u{2069}",
            f.format("%Y-%m-%d"),
            t.format("%Y-%m-%d")
        ),
    ));
    rows.push(Row::bar(Kind::Section, "حركة الخزينة"));
    rows.extend(treasury_rows(&sec.drawer, main, notes_w));
    rows.push(Row::bar(Kind::Section, "تقرير حركة مخزن"));
    rows.extend(stock_rows(&sec.stock));
    rows.push(Row { kind: Kind::Spacer, h: ROW_H, text: String::new(), cells: Vec::new() });
    rows.push(Row::bar(Kind::Section, "الخزينة: البنك"));
    rows.extend(treasury_rows(&sec.bank, main, notes_w));

    let cols = columns(&rows);
    let total_w: f64 = cols.iter().map(|c| c.w).sum();
    let total_h: f64 = rows.iter().map(|r| r.h).sum();

    // ١) PNG: على قد الجدول بالظبط، بلا هوامش
    let mut body = String::new();
    let mut y = 0.0;
    for r in &rows {
        body.push_str(&row_svg(r, y, &cols, total_w));
        y += r.h;
    }
    let svg = format!(
        "{}{}{}</svg>",
        svg_open(total_w, total_h, (0.0, 0.0, total_w, total_h)),
        body,
        outline(total_w, total_h)
    );
    let png = png_bytes(&svg)?;

    // ٢) PDF: A4، بنفس مقياس العرض، مع تقسيم على صفحات
    let scale = (PRINT_W / total_w).min(1.0);
    let page_h_natural = PRINT_H / scale;
    let pages = paginate(rows.clone(), page_h_natural);
    let mut page_svgs = Vec::with_capacity(pages.len());
    for page in &pages {
        let mut body = String::new();
        for (ry, r) in page {
            body.push_str(&row_svg(r, *ry, &cols, total_w));
        }
        let used_h = page.iter().map(|(ry, r)| ry + r.h).fold(0.0f64, f64::max);
        page_svgs.push(format!(
            "{}{}{}</svg>",
            svg_open(PRINT_W, PRINT_H, (0.0, 0.0, PRINT_W / scale, page_h_natural)),
            body,
            outline(total_w, used_h)
        ));
    }
    let pdf = pdf_bytes(&page_svgs)?;

    let stem = xlsx_path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let dir = xlsx_path.parent().unwrap_or(Path::new("."));
    let pdf_path = dir.join(format!("{}.pdf", stem));
    let png_path = dir.join(format!("{}.png", stem));
    std::fs::write(&pdf_path, pdf).map_err(|e| format!("تعذّر حفظ PDF: {}", e))?;
    std::fs::write(&png_path, png).map_err(|e| format!("تعذّر حفظ الصورة: {}", e))?;
    Ok((pdf_path, png_path))
}
