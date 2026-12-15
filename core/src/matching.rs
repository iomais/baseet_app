// استيراد من برنامج matching (ملف hesabat_data.json) إلى فاتورة شراء في سهل.
//
// matching بيرصد سطور التاجر (خراف/معز/أبقار/خدمات) في ملف JSON. هنا بنقرا الملف،
// بنطلّع أيامه الجديدة بس (اليوم اللي اتستورد قبل كده بيتجاهل بالكامل)، ونعرضها للتعديل،
// وبعد التأكيد بنكوّن فاتورة شراء: بند لكل نوع بمتوسط سعره، والخدمات بأسمائها،
// والملاحظات بالشكل: شراء 4 خـ * 78 + 2 مـ * 40 + 1 بـ * 430 + دواء * 10

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::text::{fmt_money, fmt_qty, parse_num};

// ====================== أنواع السطور ======================

pub const KIND_SHEEP: &str = "sheep";
pub const KIND_GOATS: &str = "goats";
pub const KIND_COWS: &str = "cows";
pub const KIND_SERVICE: &str = "service";
// رصيد افتتاحي / ترحيل: بيتعرض في النافذة بس مش بيتستورد
pub const KIND_CARRY: &str = "carry";

// أسماء الأصناف اللي بنستخدمها لو مش موجودة
pub const ITEM_SHEEP: &str = "خراف";
pub const ITEM_GOATS: &str = "معز";
pub const ITEM_COWS: &str = "أبقار";
pub const ITEM_SERVICE: &str = "خدمات";
pub const ITEM_RICE: &str = "رز";

// أسماء بديلة بنقبلها لو المستخدم سمّى الصنف بشكل تاني
static ALIAS_SHEEP: [&str; 4] = ["خراف", "خروف", "غنم", "ضأن"];
static ALIAS_GOATS: [&str; 3] = ["معز", "ماعز", "ماعزة"];
static ALIAS_COWS: [&str; 4] = ["أبقار", "بقر", "بقرة", "عجل"];
static ALIAS_SERVICE: [&str; 2] = ["خدمات", "خدمة"];
pub static ALIAS_RICE: [&str; 2] = ["رز", "أرز"];

pub struct TypeDef {
    pub kind: &'static str,
    pub aliases: &'static [&'static str],
    pub name: &'static str,
    pub service: bool,
    // الحرف اللي بيتكتب في الملاحظات
    pub letter: &'static str,
}

// الترتيب هنا هو ترتيب البنود في الفاتورة وفي الملاحظات
pub static TYPES: [TypeDef; 4] = [
    TypeDef { kind: KIND_SHEEP, aliases: &ALIAS_SHEEP, name: ITEM_SHEEP, service: false, letter: "خـ" },
    TypeDef { kind: KIND_GOATS, aliases: &ALIAS_GOATS, name: ITEM_GOATS, service: false, letter: "مـ" },
    TypeDef { kind: KIND_COWS, aliases: &ALIAS_COWS, name: ITEM_COWS, service: false, letter: "بـ" },
    TypeDef { kind: KIND_SERVICE, aliases: &ALIAS_SERVICE, name: ITEM_SERVICE, service: true, letter: "" },
];

pub fn kind_label(kind: &str) -> &'static str {
    match kind {
        KIND_SHEEP => "خراف",
        KIND_GOATS => "معز",
        KIND_COWS => "أبقار",
        KIND_SERVICE => "خدمات",
        _ => "رصيد افتتاحي",
    }
}

// ====================== صيغة ملف matching ======================

// الأرقام في الملف ممكن تيجي أرقام أو نصوص
fn de_num<'de, D>(d: D) -> Result<Option<f64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let v = Option::<serde_json::Value>::deserialize(d)?;
    Ok(v.and_then(|x| match x {
        serde_json::Value::Number(n) => n.as_f64(),
        serde_json::Value::String(s) => parse_num(&s),
        _ => None,
    }))
}

#[derive(Deserialize, Default, Clone)]
pub struct MatchingRow {
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default, deserialize_with = "de_num")]
    pub qty: Option<f64>,
    #[serde(default, deserialize_with = "de_num")]
    pub cows: Option<f64>,
    #[serde(default, deserialize_with = "de_num")]
    pub goats: Option<f64>,
    #[serde(default, deserialize_with = "de_num")]
    pub sheep: Option<f64>,
    #[serde(default, deserialize_with = "de_num")]
    pub price: Option<f64>,
    #[serde(default, deserialize_with = "de_num")]
    pub total_override: Option<f64>,
    #[serde(default, deserialize_with = "de_num")]
    pub paid: Option<f64>,
}

#[derive(Deserialize, Default)]
pub struct MatchingCustomer {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub rows: Vec<MatchingRow>,
}

#[derive(Deserialize, Default, Clone)]
pub struct MatchingDay {
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default, deserialize_with = "de_num")]
    pub sheep: Option<f64>,
    #[serde(default, deserialize_with = "de_num")]
    pub goats: Option<f64>,
    #[serde(default, deserialize_with = "de_num")]
    pub cows: Option<f64>,
}

#[derive(Deserialize, Default)]
pub struct MatchingFile {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub customers: Vec<MatchingCustomer>,
    // الذبح اليومي: بيتحوّل فواتير بيع بسعر زيرو (تبرع)
    #[serde(default)]
    pub daily: Vec<MatchingDay>,
}

pub fn parse_file(text: &str) -> Result<MatchingFile, String> {
    serde_json::from_str(text)
        .map_err(|_| "الملف ليس ملف matching المتوقع (hesabat_data.json)".to_string())
}

// ====================== أدوات ======================

fn num(x: Option<f64>) -> f64 {
    x.unwrap_or(0.0)
}

// توحيد الاسم للمقارنة: نشيل التشكيل والتطويل والهمزات والمسافات
pub fn norm_name(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '\u{064B}'..='\u{0652}' | '\u{0640}' | '\u{0621}'))
        .map(|c| match c {
            'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
            'ى' => 'ي',
            'ة' => 'ه',
            _ => c,
        })
        .filter(|c| !c.is_whitespace())
        .collect()
}

// إجمالي السطر في matching: الإجمالي اليدوي لو موجود، وإلا (الكمية + الأبقار + الماعز + الخراف) × السعر
pub fn row_total(r: &MatchingRow) -> f64 {
    if let Some(t) = r.total_override {
        return t;
    }
    (num(r.qty) + num(r.cows) + num(r.goats) + num(r.sheep)) * num(r.price)
}

// سطر الترحيل / الرصيد الافتتاحي: مش عملية شراء
pub fn is_carry(r: &MatchingRow) -> bool {
    let note = r.note.clone().unwrap_or_default();
    note.trim() == "ترحيل" || r.total_override.is_some()
}

// اليوم بصيغة ISO مهما كان اللي جاي (من الملف أو من الواجهة)
fn day_of(date: &str) -> String {
    let t = date.trim();
    match crate::text::parse_date(t) {
        Some(d) => d.format("%Y-%m-%d").to_string(),
        None => t.to_string(),
    }
}

// بصمة اليوم = اليوم + نوع الفاتورة، مش تفاصيل السطور.
// أي يوم اتستورد قبل كده بيتجاهل بالكامل حتى لو اتغيرت فيه كمية أو سعر أو تاريخ سطر،
// وأي يوم جديد بيتستورد كله مرة واحدة.
pub fn buy_day_key(date: &str) -> String {
    format!("buy|{}", day_of(date))
}

pub fn sale_day_key(date: &str) -> String {
    format!("sale|{}", day_of(date))
}

// بصمات الأيام اللي اتستوردت فعلًا عند التأكيد: بنسجّل تاريخ matching الأصلي،
// وتاريخ اليوم اللي المستخدم كتبه لو عدّله — عشان اليوم ما يرجعش يظهر في الحالتين
pub fn seen_keys(lines: &[ImportLine], slaughter: &[SlaughterLine], opening: &[OpeningLine]) -> Vec<String> {
    fn push(out: &mut Vec<String>, key: String) {
        if key.rsplit('|').next().unwrap_or("").trim().is_empty() {
            return;
        }
        if !out.iter().any(|k| k == &key) {
            out.push(key);
        }
    }
    let mut out: Vec<String> = Vec::new();
    for l in lines {
        push(&mut out, buy_day_key(&l.orig_date));
        push(&mut out, buy_day_key(&l.date));
    }
    for s in slaughter {
        push(&mut out, sale_day_key(&s.orig_date));
        push(&mut out, sale_day_key(&s.date));
    }
    for o in opening {
        if parse_num(&o.qty).unwrap_or(0.0) > 0.0 {
            push(&mut out, buy_day_key(&o.date));
        }
    }
    out
}

// السعر بالآلاف للكتابة في الملاحظات: 78,000 ← 78
pub fn price_thousands(price: f64) -> String {
    let v = (price / 1000.0 * 100.0).round() / 100.0;
    let neg = v < 0.0;
    let abs = v.abs();
    let int = abs.trunc();
    let frac = ((abs - int) * 100.0).round() as i64;
    let mut s = crate::text::group_int(&format!("{:.0}", int));
    if frac > 0 {
        s.push('.');
        s.push_str(&format!("{:02}", frac).trim_end_matches('0'));
    }
    if neg {
        s.insert(0, '-');
    }
    s
}

// جزء واحد في الملاحظات: «4 خـ * 78» أو «دواء * 10»
pub struct NotePart {
    pub label: String,
    pub qty: f64,
    pub price: f64,
    // الماشية بتكتب عددها دايمًا، والخدمة بتكتبه بس لو أكتر من واحد
    pub show_qty_always: bool,
}

// ملاحظات الفاتورة: شراء 4 خـ * 78 + 2 مـ * 40 + 1 بـ * 430 + دواء * 10
pub fn build_note(verb: &str, parts: &[NotePart]) -> String {
    let mut out: Vec<String> = Vec::new();
    for p in parts {
        if p.qty <= 0.0 || p.label.trim().is_empty() {
            continue;
        }
        let qty = if p.show_qty_always || (p.qty - 1.0).abs() > 1e-9 {
            format!("{} ", fmt_qty(p.qty))
        } else {
            String::new()
        };
        out.push(format!("{}{} * {}", qty, p.label.trim(), price_thousands(p.price)));
    }
    if out.is_empty() {
        return String::new();
    }
    format!("{} {}", verb, out.join(" + "))
}

// ====================== السطور المعروضة في نافذة الاستيراد ======================

#[derive(Serialize, Clone)]
pub struct ImportRow {
    // مفتاح فريد للسطر المعروض (السطر الواحد ممكن يتقسم لنوعين)
    pub key: String,
    pub customer: String,
    pub date: String,
    pub kind: String,
    pub kind_label: String,
    pub qty: f64,
    pub price: f64,
    pub total: f64,
    // ملاحظات matching (اسم الخدمة في سطور الخدمات)
    pub note: String,
    // ترحيل / رصيد افتتاحي: مش داخل في فاتورة الشراء
    pub carry: bool,
    pub qty_text: String,
    pub price_text: String,
    pub total_text: String,
}

// رصيد افتتاحي للمخزون (من سطور الترحيل): بيتسجل على الصنف نفسه، مش فاتورة شراء
#[derive(Serialize, Clone)]
pub struct OpeningRow {
    pub kind: String,
    pub label: String,
    // اليوم اللي جاي منه سطر الترحيل (بيتسجل «اتستورد» عشان ما يتكررش)
    pub date: String,
    pub qty: f64,
    pub qty_text: String,
}

// يوم ذبح جديد: بيتحوّل فاتورة بيع (الحيوانات + الرز) بسعر زيرو
#[derive(Serialize, Clone)]
pub struct SlaughterRow {
    pub key: String,
    pub date: String,
    pub sheep: f64,
    pub goats: f64,
    pub cows: f64,
    pub sheep_text: String,
    pub goats_text: String,
    pub cows_text: String,
    pub animals: f64,
    pub animals_text: String,
}

#[derive(Serialize, Clone)]
pub struct ImportPreview {
    pub file_name: String,
    pub rows: Vec<ImportRow>,
    pub customers: Vec<String>,
    // آخر استيراد: "2026-12-14 22:40" (فاضي = أول استيراد)
    pub last_import: String,
    // عدد الأيام المحفوظة من الاستيرادات السابقة
    pub known_days: usize,
    // عدد أيام الشراء الجديدة اللي بتتعرض
    pub new_days: usize,
    // أيام شراء قديمة اتجاهلت بالكامل
    pub ignored_days: usize,
    // أيام ذبح قديمة اتجاهلت بالكامل
    pub ignored_slaughter: usize,
    // سطور فاضية (مفيش ماشية ولا مبلغ) اتخطّت
    pub skipped_rows: usize,
    // أصناف هتتضاف لأنها مش موجودة في سهل
    pub new_items: Vec<String>,
    // الرصيد الافتتاحي اللي هيتسجل على الأصناف (من سطور الترحيل)
    pub opening: Vec<OpeningRow>,
    // أيام الذبح الجديدة (فاتورة بيع لكل يوم، كلها بسعر زيرو)
    pub slaughter: Vec<SlaughterRow>,
    // أيام ذبح مفيش فيها حيوانات (اتخطّت)
    pub slaughter_empty: usize,
    pub main_account: String,
    pub main_account_id: u32,
    pub treasury: String,
    pub invoice_date: String,
    // مجموع إجماليات السطور الجديدة (من غير الترحيل)
    pub total: f64,
    pub total_text: String,
}

fn make_row(
    customer: &str,
    date: &str,
    key: String,
    kind: &str,
    qty: f64,
    price: f64,
    total: f64,
    note: String,
    carry: bool,
) -> ImportRow {
    ImportRow {
        key,
        customer: customer.to_string(),
        date: date.to_string(),
        kind: kind.to_string(),
        kind_label: kind_label(kind).to_string(),
        qty,
        price,
        total,
        note,
        carry,
        qty_text: fmt_qty(qty),
        price_text: fmt_money(price),
        total_text: fmt_money(total),
    }
}

// اسم الخدمة اللي في ملاحظات matching (لو فاضية: «خدمات»)
pub fn service_name(note: &str) -> String {
    let n = note.trim();
    if n.is_empty() {
        ITEM_SERVICE.to_string()
    } else {
        n.to_string()
    }
}

// سطر matching واحد ← سطر (أو أكتر) في نافذة المراجعة
fn display_rows(customer: &str, date: &str, seq: &mut usize, r: &MatchingRow) -> Vec<ImportRow> {
    let price = num(r.price);
    let note = r.note.clone().unwrap_or_default().trim().to_string();
    let mut out = Vec::new();
    // مفتاح العرض: اليوم والتاجر والنوع ورقم متزايد (اليوم الواحد ممكن يطلع منه أكتر من سطر)
    let mut mk = |kind: &str, qty: f64, price: f64, total: f64, note: String, carry: bool| {
        *seq += 1;
        let key = format!("{}|{}|{}#{}", date, customer, kind, *seq);
        make_row(customer, date, key, kind, qty, price, total, note, carry)
    };

    if is_carry(r) {
        let counts = num(r.qty) + num(r.cows) + num(r.goats) + num(r.sheep);
        let qty = if counts > 0.0 { counts } else { 1.0 };
        out.push(mk(KIND_CARRY, qty, 0.0, row_total(r), note, true));
        return out;
    }

    for (kind, count) in [
        (KIND_SHEEP, num(r.sheep)),
        (KIND_GOATS, num(r.goats)),
        (KIND_COWS, num(r.cows)),
    ] {
        if count > 0.0 {
            out.push(mk(kind, count, price, count * price, note.clone(), false));
        }
    }
    // الكمية اللي مش ماشية = خدمة (بنزين، أوراق، رواتب…)
    if num(r.qty) > 0.0 {
        out.push(mk(KIND_SERVICE, num(r.qty), price, num(r.qty) * price, note, false));
    }
    out
}

pub fn find_item(db: &crate::model::Db, aliases: &[&str]) -> Option<u32> {
    let want: Vec<String> = aliases.iter().map(|a| norm_name(a)).collect();
    db.items.iter().find(|i| want.contains(&norm_name(&i.name))).map(|i| i.id)
}

fn find_item_by_name(db: &crate::model::Db, name: &str) -> Option<u32> {
    let want = norm_name(name);
    db.items.iter().find(|i| norm_name(&i.name) == want).map(|i| i.id)
}

// بيعمل معاينة السطور الجديدة: كل سطر في الملف مش متسجل في «آخر استيراد»
pub fn build_preview(
    db: &crate::model::Db,
    file_name: &str,
    file: &MatchingFile,
    seen: &[String],
    last_import: &str,
) -> ImportPreview {
    // بصمات الأيام المستوردة قبل كده (buy|YYYY-MM-DD و sale|YYYY-MM-DD)
    let seen_days: std::collections::HashSet<&str> = seen.iter().map(|s| s.as_str()).collect();
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let mut rows: Vec<ImportRow> = Vec::new();
    // (العدد، أول يوم جاي منه سطر الترحيل) لكل نوع
    let mut opening_sums: HashMap<&'static str, (f64, String)> = HashMap::new();
    let mut customers: Vec<String> = Vec::new();
    let mut new_days: Vec<String> = Vec::new();
    let mut ignored_days: Vec<String> = Vec::new();
    let mut skipped = 0usize;
    let mut seq = 0usize;
    let mut total = 0.0f64;

    for c in &file.customers {
        let name = if c.name.trim().is_empty() { c.id.trim().to_string() } else { c.name.trim().to_string() };
        // سطور matching اللي من غير تاريخ بتتحسب في أول شهر معروف للعميل (نفس قاعدة matching)
        let first_known = c.rows.iter().filter_map(|r| r.date.clone()).min();
        for r in &c.rows {
            let date = r.date.clone().or_else(|| first_known.clone()).unwrap_or_else(|| today.clone());
            // اليوم اللي اتستورد قبل كده بيتجاهل بالكامل: لا سطوره تتعرض ولا أرقامه تتغير
            if seen_days.contains(buy_day_key(&date).as_str()) {
                if !ignored_days.iter().any(|d| d == &date) {
                    ignored_days.push(date);
                }
                continue;
            }
            if !new_days.iter().any(|d| d == &date) {
                new_days.push(date.clone());
            }
            if is_carry(r) {
                for (kind, count) in [
                    (KIND_SHEEP, num(r.sheep)),
                    (KIND_GOATS, num(r.goats)),
                    (KIND_COWS, num(r.cows)),
                ] {
                    if count > 0.0 {
                        let e = opening_sums.entry(kind).or_insert((0.0, date.clone()));
                        e.0 += count;
                        if date.as_str() < e.1.as_str() {
                            e.1 = date.clone();
                        }
                    }
                }
            }
            let mut made = display_rows(&name, &date, &mut seq, r);
            if made.is_empty() {
                skipped += 1;
            }
            for row in &made {
                if !row.carry {
                    total += row.total;
                }
                if !customers.contains(&row.customer) {
                    customers.push(row.customer.clone());
                }
            }
            rows.append(&mut made);
        }
    }

    // أصناف هتتضاف لأنها مش موجودة (الماشية + أسماء الخدمات)
    let mut new_items: Vec<String> = Vec::new();
    for t in TYPES.iter() {
        if t.service {
            continue;
        }
        if rows.iter().any(|r| r.kind == t.kind) && find_item(db, t.aliases).is_none() {
            new_items.push(t.name.to_string());
        }
    }
    for r in rows.iter().filter(|r| r.kind == KIND_SERVICE) {
        let name = service_name(&r.note);
        if find_item_by_name(db, &name).is_none() && !new_items.iter().any(|n| norm_name(n) == norm_name(&name)) {
            new_items.push(name);
        }
    }

    // الذبح اليومي: يوم واحد = فاتورة بيع واحدة، والبصمة بالتاريخ بس
    // (تعديل الأعداد في نفس اليوم ما يعملش فاتورة تانية)
    let mut slaughter: Vec<SlaughterRow> = Vec::new();
    let mut slaughter_empty = 0usize;
    let mut ignored_slaughter = 0usize;
    let mut days: Vec<(String, f64, f64, f64)> = Vec::new();
    for d in &file.daily {
        let date = match d.date.clone() {
            Some(x) => x,
            None => continue,
        };
        // يوم الذبح اللي اتستورد قبل كده بيتجاهل بالكامل، والبصمة (بيع + اليوم)
        if seen_days.contains(sale_day_key(&date).as_str()) {
            ignored_slaughter += 1;
            continue;
        }
        if days.iter().any(|(x, _, _, _)| x == &date) {
            continue;
        }
        let (sheep, goats, cows) = (num(d.sheep), num(d.goats), num(d.cows));
        days.push((date, sheep, goats, cows));
    }
    for (date, sheep, goats, cows) in days {
        let animals = sheep + goats + cows;
        if animals <= 0.0 {
            slaughter_empty += 1;
            continue;
        }
        slaughter.push(SlaughterRow {
            key: sale_day_key(&date),
            date,
            sheep,
            goats,
            cows,
            sheep_text: fmt_qty(sheep),
            goats_text: fmt_qty(goats),
            cows_text: fmt_qty(cows),
            animals,
            animals_text: fmt_qty(animals),
        });
    }

    // الرصيد الافتتاحي: مجموع سطور الترحيل لكل نوع
    let mut opening: Vec<OpeningRow> = Vec::new();
    for t in TYPES.iter() {
        if t.service {
            continue;
        }
        let (qty, day) = opening_sums.get(t.kind).cloned().unwrap_or((0.0, String::new()));
        if qty > 0.0 {
            opening.push(OpeningRow {
                kind: t.kind.to_string(),
                label: t.name.to_string(),
                date: day,
                qty,
                qty_text: fmt_qty(qty),
            });
        }
    }

    let invoice_date = rows
        .iter()
        .filter(|r| !r.carry)
        .map(|r| r.date.clone())
        .max()
        .unwrap_or_else(|| today.clone());

    let main_account = crate::invoice::default_account(db);
    ImportPreview {
        file_name: file_name.to_string(),
        rows,
        customers,
        last_import: last_import.to_string(),
        known_days: seen.len(),
        new_days: new_days.len(),
        ignored_days: ignored_days.len(),
        ignored_slaughter,
        skipped_rows: skipped,
        new_items,
        opening,
        slaughter,
        slaughter_empty,
        main_account: main_account
            .and_then(|id| db.accounts.iter().find(|a| a.id == id))
            .map(|a| a.name.clone())
            .unwrap_or_default(),
        main_account_id: main_account.unwrap_or(0),
        treasury: crate::invoice::default_treasury(db)
            .or_else(|| if db.treasuries.len() == 1 { db.treasuries.first().map(|t| t.id) } else { None })
            .and_then(|id| db.treasuries.iter().find(|t| t.id == id))
            .map(|t| t.name.clone())
            .unwrap_or_default(),
        invoice_date,
        total,
        total_text: fmt_money(total),
    }
}

// ====================== الأصناف ======================

pub fn ensure_item(
    db: &mut crate::model::Db,
    aliases: &[&str],
    name: &str,
    service: bool,
    created: &mut Vec<String>,
) -> Result<u32, String> {
    if let Some(id) = find_item(db, aliases) {
        return Ok(id);
    }
    crate::lists::add_named(&mut db.items, name, &mut db.next_item_id)?;
    let it = db.items.last_mut().ok_or("تعذّر إضافة الصنف")?;
    it.service = service;
    created.push(name.to_string());
    Ok(it.id)
}

// صنف الخدمة باسمها هي (دواء، بنزين، أوراق…) — يتضاف لو مش موجود
pub fn ensure_service_item(db: &mut crate::model::Db, name: &str, created: &mut Vec<String>) -> Result<u32, String> {
    let name = service_name(name);
    if let Some(id) = find_item_by_name(db, &name) {
        return Ok(id);
    }
    crate::lists::add_named(&mut db.items, &name, &mut db.next_item_id)?;
    let it = db.items.last_mut().ok_or("تعذّر إضافة الصنف")?;
    it.service = true;
    created.push(name);
    Ok(it.id)
}

// ====================== التأكيد: تكوين الفواتير ======================

// سطر جاي من الواجهة بعد التعديل
#[derive(Deserialize)]
pub struct ImportLine {
    #[serde(default)]
    pub key: String,
    // تاريخ اليوم اللي المستخدم شايفه (ممكن يكون عدّله)
    #[serde(default)]
    pub date: String,
    // تاريخ matching الأصلي للسطر
    #[serde(default)]
    pub orig_date: String,
    pub kind: String,
    pub qty: String,
    #[serde(default)]
    pub price: String,
    #[serde(default)]
    pub total: String,
    #[serde(default)]
    pub note: String,
    // حساب السطر (للخدمات): 0 = الحساب الرئيسي
    #[serde(default)]
    pub account: u32,
    #[serde(default)]
    pub sub: u32,
}

// رصيد افتتاحي جاي من الواجهة بعد التعديل
#[derive(Deserialize)]
pub struct OpeningLine {
    pub kind: String,
    #[serde(default)]
    pub qty: String,
    // اليوم اللي جاي منه سطر الترحيل
    #[serde(default)]
    pub date: String,
}

// يوم ذبح جاي من الواجهة بعد التعديل (والرز اللي المستخدم كتبه)
#[derive(Deserialize)]
pub struct SlaughterLine {
    #[serde(default)]
    pub key: String,
    pub date: String,
    // تاريخ يوم الذبح الأصلي في matching
    #[serde(default)]
    pub orig_date: String,
    #[serde(default)]
    pub sheep: String,
    #[serde(default)]
    pub goats: String,
    #[serde(default)]
    pub cows: String,
    #[serde(default)]
    pub rice: String,
}

#[derive(Default, Clone, Copy)]
pub struct TypeSum {
    pub qty: f64,
    pub total: f64,
}

#[derive(Default, Clone, Copy)]
pub struct Sums {
    pub sheep: TypeSum,
    pub goats: TypeSum,
    pub cows: TypeSum,
    pub service: TypeSum,
}

pub fn sum_of(sums: &Sums, kind: &str) -> TypeSum {
    match kind {
        KIND_SHEEP => sums.sheep,
        KIND_GOATS => sums.goats,
        KIND_COWS => sums.cows,
        _ => sums.service,
    }
}

fn add_sum(sums: &mut Sums, kind: &str, qty: f64, total: f64) {
    let s = match kind {
        KIND_SHEEP => &mut sums.sheep,
        KIND_GOATS => &mut sums.goats,
        KIND_COWS => &mut sums.cows,
        _ => &mut sums.service,
    };
    s.qty += qty;
    s.total += total;
}

pub struct ServiceSum {
    pub name: String,
    pub sum: TypeSum,
}

// مجموعة سطور بتتجمّع في فاتورة واحدة: نفس الحساب ونفس الحساب الفرعي
pub struct Group {
    // كل يوم فاتورته لوحده: (اليوم + الحساب) = فاتورة واحدة
    pub date: String,
    pub account: u32,
    pub sub: u32,
    pub animals: Sums,
    pub services: Vec<ServiceSum>,
}

// بنجمع سطور الواجهة: العدد من خانة الكمية، والقيمة من الإجمالي (ولو فاضي: الكمية × السعر).
// الماشية بتروح على الحساب الرئيسي دايمًا، والخدمة بتروح على الحساب اللي المستخدم اختاره.
pub fn group_lines(lines: &[ImportLine], main_account: u32, fallback_date: &str) -> Result<Vec<Group>, String> {
    let mut groups: Vec<Group> = Vec::new();
    for l in lines {
        let qty = parse_num(&l.qty).ok_or("الكمية غير صحيحة")?;
        if qty <= 0.0 {
            continue;
        }
        let total = match parse_num(&l.total) {
            Some(t) => t,
            None => qty * parse_num(&l.price).unwrap_or(0.0),
        };
        if total < 0.0 {
            return Err("الإجمالي ما ينفعش يكون بالسالب".into());
        }
        let (account, sub) = match l.kind.as_str() {
            KIND_SERVICE => (if l.account == 0 { main_account } else { l.account }, l.sub),
            KIND_SHEEP | KIND_GOATS | KIND_COWS => (main_account, 0),
            other => return Err(format!("نوع غير معروف: {}", other)),
        };
        let date = if l.date.trim().is_empty() { fallback_date.to_string() } else { l.date.clone() };
        let gi = match groups
            .iter()
            .position(|g| g.account == account && g.sub == sub && g.date == date)
        {
            Some(p) => p,
            None => {
                groups.push(Group {
                    date,
                    account,
                    sub,
                    animals: Sums::default(),
                    services: Vec::new(),
                });
                groups.len() - 1
            }
        };
        let g = &mut groups[gi];
        if l.kind == KIND_SERVICE {
            let name = service_name(&l.note);
            match g.services.iter_mut().find(|s| norm_name(&s.name) == norm_name(&name)) {
                Some(s) => {
                    s.sum.qty += qty;
                    s.sum.total += total;
                }
                None => g.services.push(ServiceSum { name, sum: TypeSum { qty, total } }),
            }
        } else {
            add_sum(&mut g.animals, &l.kind, qty, total);
        }
    }
    // الحساب الرئيسي الأول، وبعدين بالتاريخ
    groups.sort_by(|a, b| {
        let ka = (if a.account == main_account && a.sub == 0 { 0 } else { 1 }, a.date.clone());
        let kb = (if b.account == main_account && b.sub == 0 { 0 } else { 1 }, b.date.clone());
        ka.cmp(&kb)
    });
    Ok(groups)
}

// بنود الفاتورة لمجموعة: بند لكل نوع + بند لكل خدمة، والسعر = الإجمالي ÷ العدد
pub fn group_plan(g: &Group) -> Vec<(String, f64, f64, bool)> {
    // (kind, qty, price, is_service) — kind = نوع الماشية أو اسم الخدمة
    let mut out: Vec<(String, f64, f64, bool)> = Vec::new();
    for t in TYPES.iter() {
        if t.service {
            continue;
        }
        let s = sum_of(&g.animals, t.kind);
        if s.qty > 0.0 {
            out.push((t.kind.to_string(), s.qty, s.total / s.qty, false));
        }
    }
    for s in &g.services {
        if s.sum.qty > 0.0 {
            out.push((s.name.clone(), s.sum.qty, s.sum.total / s.sum.qty, true));
        }
    }
    out
}

// بنود فاتورة بيع ليوم ذبح: الحيوانات + الرز، كلهم بسعر زيرو
pub fn slaughter_plan(day: &SlaughterLine) -> Result<Vec<(String, f64)>, String> {
    let mut out: Vec<(String, f64)> = Vec::new();
    for (kind, text) in [
        (KIND_SHEEP, &day.sheep),
        (KIND_GOATS, &day.goats),
        (KIND_COWS, &day.cows),
    ] {
        let q = parse_num(text).unwrap_or(0.0);
        if q > 0.0 {
            out.push((kind.to_string(), q));
        }
    }
    let rice = parse_num(&day.rice).unwrap_or(0.0);
    if rice > 0.0 {
        out.push(("rice".to_string(), rice));
    }
    Ok(out)
}

// ملاحظات فاتورة البيع: بيع 20 خـ * 0 + 6 مـ * 0 + 4 رز * 0
pub fn slaughter_notes(day: &SlaughterLine) -> Result<String, String> {
    let mut parts: Vec<NotePart> = Vec::new();
    for (kind, qty) in slaughter_plan(day)? {
        let label = if kind == "rice" {
            ITEM_RICE.to_string()
        } else {
            TYPES.iter().find(|t| t.kind == kind).map(|t| t.letter.to_string()).unwrap_or_default()
        };
        parts.push(NotePart { label, qty, price: 0.0, show_qty_always: true });
    }
    Ok(build_note("بيع", &parts))
}

// ملاحظات فاتورة المجموعة
pub fn group_notes(g: &Group) -> String {
    let mut parts: Vec<NotePart> = Vec::new();
    for t in TYPES.iter() {
        if t.service {
            continue;
        }
        let s = sum_of(&g.animals, t.kind);
        if s.qty > 0.0 {
            parts.push(NotePart {
                label: t.letter.to_string(),
                qty: s.qty,
                price: s.total / s.qty,
                show_qty_always: true,
            });
        }
    }
    for s in &g.services {
        if s.sum.qty > 0.0 {
            parts.push(NotePart {
                label: s.name.clone(),
                qty: s.sum.qty,
                price: s.sum.total / s.sum.qty,
                show_qty_always: false,
            });
        }
    }
    build_note("شراء", &parts)
}

// ====================== نتيجة الاستيراد ======================

#[derive(Serialize)]
pub struct ImportInvoice {
    pub view: crate::invoice::InvoiceView,
    pub pos: i32,
    pub kind: u8,
    pub no: u32,
    pub total_text: String,
    pub notes: String,
    pub lines: usize,
}

#[derive(Serialize)]
pub struct ImportOutcome {
    pub invoices: Vec<ImportInvoice>,
    pub saved: bool,
    pub total_text: String,
    // وصف الرصيد الافتتاحي اللي اتسجل على الأصناف
    pub opening_note: String,
    pub created_items: Vec<String>,
    pub message: String,
}
