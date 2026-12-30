// استيراد من برنامج matching (ملف hesabat_data.json) إلى فاتورة شراء في بسيط.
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
// الرز والمصاحف: أصناف مخزون (كميات) مش خدمات
pub const KIND_RICE: &str = "rice";
pub const KIND_MUSHAF: &str = "mushaf";
// رصيد افتتاحي / ترحيل: بيتعرض في النافذة بس مش بيتستورد
pub const KIND_CARRY: &str = "carry";

// أسماء الأصناف اللي بنستخدمها لو مش موجودة
pub const ITEM_SHEEP: &str = "خراف";
pub const ITEM_GOATS: &str = "معز";
pub const ITEM_COWS: &str = "أبقار";
pub const ITEM_SERVICE: &str = "خدمات";
pub const ITEM_RICE: &str = "رز";
pub const ITEM_MUSHAF: &str = "مصاحف";

// أسماء بديلة بنقبلها لو المستخدم سمّى الصنف بشكل تاني
static ALIAS_SHEEP: [&str; 4] = ["خراف", "خروف", "غنم", "ضأن"];
static ALIAS_GOATS: [&str; 3] = ["معز", "ماعز", "ماعزة"];
static ALIAS_COWS: [&str; 4] = ["أبقار", "بقر", "بقرة", "عجل"];
static ALIAS_SERVICE: [&str; 2] = ["خدمات", "خدمة"];
pub static ALIAS_RICE: [&str; 2] = ["رز", "أرز"];
pub static ALIAS_MUSHAF: [&str; 2] = ["مصاحف", "مصحف"];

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
    // نفس تسامح matching (to_num): نص فيه مسافات أو فاصلة عادي، والقيمة الغريبة = صفر
    Ok(v.and_then(|x| match x {
        serde_json::Value::Number(n) => n.as_f64(),
        serde_json::Value::String(s) => parse_num(s.trim()),
        serde_json::Value::Bool(b) => Some(if b { 1.0 } else { 0.0 }),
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
    // بيدخل في رصيد الملخص ولا لأ (مatching: in_summary)
    #[serde(default = "default_true")]
    pub in_summary: bool,
    #[serde(default)]
    pub rows: Vec<MatchingRow>,
}

fn default_true() -> bool {
    true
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
    // أرصدة الخزائن في صفحة الملخص: بنك البرنامج ونقدية البرنامج
    #[serde(default, deserialize_with = "de_num")]
    pub program_bank: Option<f64>,
    #[serde(default, deserialize_with = "de_num")]
    pub program_cash: Option<f64>,
    // الرصيد الافتتاحي اللي matching بيبدأ منه (صغير، مش إجمالي المشتريات)
    #[serde(default)]
    pub opening: Option<MatchingCounts>,
    // الذبح السنوي: سطر لكل شهر (month = رقم الشهر)
    #[serde(default)]
    pub annual: Vec<MatchingCounts>,
}

// عدّاد الأنواع الثلاثة (بنستخدمه للرصيد الافتتاحي والذبح السنوي)
#[derive(Deserialize, Default, Clone)]
pub struct MatchingCounts {
    #[serde(default)]
    pub month: u32,
    #[serde(default, deserialize_with = "de_num")]
    pub sheep: Option<f64>,
    #[serde(default, deserialize_with = "de_num")]
    pub goats: Option<f64>,
    #[serde(default, deserialize_with = "de_num")]
    pub cows: Option<f64>,
}

pub fn parse_file(text: &str) -> Result<MatchingFile, String> {
    serde_json::from_str(text)
        .map_err(|_| "الملف ليس ملف الحسابات الخارجي المتوقع (hesabat_data.json)".to_string())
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

// ====================== اليوم القديم اللي اتغيّر ======================
// الأيام اللي اتستيردت قبل كده بنحفظ أرقامها وقت الاستيراد (settings::SeenDay).
// بعد كده لو matching زوّد كميات في يوم قديم، بنعرض الفرق بس في قسم لوحده،
// والاستيراد بيضيف الفرق كفاتورة تعديل — مش اليوم كله (عشان لا يوجد دبل).

// مجموع يوم شراء من الملف: الكميات والإجماليات لكل نوع + إجمالي اليوم.
// سطور الترحيل مش داخلة (مش عملية شراء)، والخدمة داخلة في إجمالي اليوم بس.
#[derive(Default, Clone)]
pub struct DaySums {
    pub sheep: f64,
    pub goats: f64,
    pub cows: f64,
    pub sheep_total: f64,
    pub goats_total: f64,
    pub cows_total: f64,
    pub total: f64,
}

pub fn buy_day_sums(file: &MatchingFile, date: &str) -> DaySums {
    let mut out = DaySums::default();
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    for c in &file.customers {
        let first_known = c.rows.iter().filter_map(|r| r.date.clone()).min();
        for r in &c.rows {
            let d = r.date.clone().or_else(|| first_known.clone()).unwrap_or_else(|| today.clone());
            if day_of(&d) != day_of(date) || is_carry(r) {
                continue;
            }
            let price = num(r.price);
            let (sh, go, co) = (num(r.sheep), num(r.goats), num(r.cows));
            out.sheep += sh;
            out.goats += go;
            out.cows += co;
            out.sheep_total += sh * price;
            out.goats_total += go * price;
            out.cows_total += co * price;
            out.total += (sh + go + co + num(r.qty)) * price;
        }
    }
    out
}

// مجموع يوم ذبح: أول صف لليوم (نفس قاعدة المعاينة)
pub fn sale_day_sums(file: &MatchingFile, date: &str) -> DaySums {
    let mut out = DaySums::default();
    for d in &file.daily {
        let Some(x) = d.date.clone() else { continue };
        if day_of(&x) != day_of(date) {
            continue;
        }
        out.sheep = num(d.sheep);
        out.goats = num(d.goats);
        out.cows = num(d.cows);
        break;
    }
    out
}

// هل اليوم ده موجود في الملف دلوقتي؟ (بنستخدمه عشان ما نمسحش صورة يوم مش في الملف)
pub fn has_day(file: &MatchingFile, key: &str) -> bool {
    let Some((kind, date)) = key.split_once('|') else { return false };
    if kind == "sale" {
        return file
            .daily
            .iter()
            .any(|d| d.date.as_deref().map(|x| day_of(x) == day_of(date)).unwrap_or(false));
    }
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    file.customers.iter().any(|c| {
        let first_known = c.rows.iter().filter_map(|r| r.date.clone()).min();
        c.rows.iter().any(|r| {
            let d = r.date.clone().or_else(|| first_known.clone()).unwrap_or_else(|| today.clone());
            !is_carry(r) && day_of(&d) == day_of(date)
        })
    })
}

// سطر فرق جاهز لفاتورة التعديل
#[derive(Serialize, Clone)]
pub struct ChangedLine {
    pub kind: String,
    pub qty: f64,
    pub price: f64,
    pub total: f64,
}

// يوم قديم اتغيّر في matching
#[derive(Serialize, Clone)]
pub struct ChangedDay {
    pub key: String,
    pub date: String,
    pub sale: bool,
    pub kind_label: String,
    // اللي اتستورد وقتها
    pub old_text: String,
    // اللي في الملف دلوقتي
    pub new_text: String,
    // الزيادة (اللي هتتضاف)
    pub diff_text: String,
    // الناقص في الملف (مش بيتشال تلقائي)
    pub less_text: String,
    // تنبيه: فرق مش من الحيوانات
    pub note: String,
    pub diff_total: f64,
    pub diff_total_text: String,
    pub lines: Vec<ChangedLine>,
}

fn counts_text(sheep: f64, goats: f64, cows: f64) -> String {
    let mut parts: Vec<String> = Vec::new();
    for (qty, label) in [(sheep, "خراف"), (goats, "معز"), (cows, "أبقار")] {
        if qty > 0.0 {
            parts.push(format!("{} {}", fmt_qty(qty), label));
        }
    }
    if parts.is_empty() {
        "لا يوجد".to_string()
    } else {
        parts.join(" + ")
    }
}

// ملاحظات فاتورة تعديل ليوم قديم اتغيّر: نفس صيغة الملاحظات + بادئة «تعديل يوم …»
pub fn changed_notes(date: &str, sale: bool, lines: &[ChangedLine]) -> String {
    let body = if sale {
        // فاتورة البيع من غير أسعار زي فاتورة الذبح
        let sale_parts: Vec<(String, f64)> = lines.iter().map(|l| (l.kind.clone(), l.qty)).collect();
        build_sale_note(&sale_parts)
    } else {
        let mut parts: Vec<NotePart> = Vec::new();
        for l in lines {
            let letter = TYPES.iter().find(|t| t.kind == l.kind).map(|t| t.letter).unwrap_or("");
            parts.push(NotePart {
                label: letter.to_string(),
                qty: l.qty,
                price: l.price,
                show_qty_always: true,
            });
        }
        build_note("شراء", &parts)
    };
    let d = crate::text::parse_date(date)
        .map(|x| x.format("%d/%m/%Y").to_string())
        .unwrap_or_else(|| date.to_string());
    format!("تعديل يوم {} — {}", d, body)
}

// بيقارن أرقام الملف دلوقتي بأرقام كل يوم وقت استيراده
pub fn changed_days(file: &MatchingFile, snaps: &[crate::settings::SeenDay]) -> Vec<ChangedDay> {
    let mut out: Vec<ChangedDay> = Vec::new();
    for s in snaps {
        let Some((kind, date)) = s.key.split_once('|') else { continue };
        let sale = kind == "sale";
        let now = if sale { sale_day_sums(file, date) } else { buy_day_sums(file, date) };
        let mut lines: Vec<ChangedLine> = Vec::new();
        let mut diff_parts: Vec<String> = Vec::new();
        let mut less_parts: Vec<String> = Vec::new();
        let mut diff_total = 0.0f64;
        for (k, label, oq, nq, ot, nt) in [
            (KIND_SHEEP, "خراف", s.sheep, now.sheep, s.sheep_total, now.sheep_total),
            (KIND_GOATS, "معز", s.goats, now.goats, s.goats_total, now.goats_total),
            (KIND_COWS, "أبقار", s.cows, now.cows, s.cows_total, now.cows_total),
        ] {
            let dq = nq - oq;
            if dq > 0.0005 {
                // سعر الزيادة = (إجمالي النوع الجديد − القديم) ÷ الكمية الزيادة.
                // قبل كده كان متوسط سعر اليوم كله: ١٠×١٠٠ + ٢×٢٠٠ كان بيسجّل ٢×١١٦٫٦٧.
                let price = ((nt - ot) / dq).max(0.0);
                let line_total = dq * price;
                diff_total += line_total;
                diff_parts.push(format!("+{} {}", fmt_qty(dq), label));
                lines.push(ChangedLine { kind: k.to_string(), qty: dq, price, total: line_total });
            } else if dq < -0.0005 {
                less_parts.push(format!("-{} {}", fmt_qty(-dq), label));
            }
        }
        // فرق في الفلوس مش جاي من زيادة حيوانات (سعر اتغيّر أو سطور خدمة اتزادت)
        let mut note = String::new();
        if !sale {
            let extra = (now.total - s.total) - diff_total;
            if extra.abs() > 0.5 {
                note = format!("فرق آخر في اليوم ليس من الحيوانات: {}", fmt_money(extra));
            }
        }
        if diff_parts.is_empty() && note.is_empty() {
            continue;
        }
        out.push(ChangedDay {
            key: s.key.clone(),
            date: day_of(date),
            sale,
            kind_label: if sale { "ذبح".to_string() } else { "شراء".to_string() },
            old_text: counts_text(s.sheep, s.goats, s.cows),
            new_text: counts_text(now.sheep, now.goats, now.cows),
            diff_text: diff_parts.join(" + "),
            less_text: less_parts.join(" + "),
            note,
            diff_total,
            diff_total_text: fmt_money(diff_total),
            lines,
        });
    }
    out.sort_by(|a, b| a.date.cmp(&b.date).then(a.key.cmp(&b.key)));
    out
}

// ====================== الرصيد الافتتاحي (أول استيراد) ======================

// أنواع الرصيد الافتتاحي: الحيوانات + الرز + المصاحف
pub struct OpeningType {
    pub kind: &'static str,
    pub aliases: &'static [&'static str],
    pub name: &'static str,
}

pub static OPENING_TYPES: [OpeningType; 5] = [
    OpeningType { kind: KIND_SHEEP, aliases: &ALIAS_SHEEP, name: ITEM_SHEEP },
    OpeningType { kind: KIND_GOATS, aliases: &ALIAS_GOATS, name: ITEM_GOATS },
    OpeningType { kind: KIND_COWS, aliases: &ALIAS_COWS, name: ITEM_COWS },
    OpeningType { kind: KIND_RICE, aliases: &ALIAS_RICE, name: ITEM_RICE },
    OpeningType { kind: KIND_MUSHAF, aliases: &ALIAS_MUSHAF, name: ITEM_MUSHAF },
];

// سطر في جدول الرصيد الافتتاحي اللي بيتعرض في نافذة أول استيراد
#[derive(Serialize, Clone)]
pub struct OpeningBalanceRow {
    pub kind: String,
    pub label: String,
    pub qty: f64,
    pub qty_text: String,
    // الصنف موجود في بسيط خلاص؟
    pub existing: bool,
    // "file" = الكمية محسوبة من الملف، "manual" = المستخدم بيكتبها بنفسه
    pub source: String,
}

// رصيد خزينة افتتاحي (بنك البرنامج / نقدية البرنامج) + الخزينة اللي هيروح لها
#[derive(Serialize, Clone)]
pub struct OpeningTreasuryRow {
    pub key: String,
    pub label: String,
    pub amount: f64,
    pub amount_text: String,
    // الخزينة الافتراضية (يقدر المستخدم يغيّرها في النافذة)
    pub treasury: u32,
    pub treasury_name: String,
}

// خزينة للاختيار في النافذة
#[derive(Serialize, Clone)]
pub struct TreasuryOption {
    pub id: u32,
    pub name: String,
}

// ملاحظة السطر بتساوي اسم الصنف؟ (بعد توحيد الاسم)

// الرصيد الافتتاحي = صافي اللي في الملف: كل المشتريات (بما فيها الترحيل) − الذبح
// لكل نوع، مهما كانت الفترة. الكميات بس، من غير أسعار.
// مكوّنات حساب رصيد الحيوانات (نفس معادلة «الرصيد الحالي» في matching)
pub struct StockCalc {
    pub opening: HashMap<&'static str, f64>,
    pub received: HashMap<&'static str, f64>,
    pub annual: HashMap<&'static str, f64>,
    pub now: HashMap<&'static str, f64>,
}

pub fn stock_calc(file: &MatchingFile) -> StockCalc {
    // الافتتاحي اللي matching بيبدأ منه
    let base = file.opening.clone().unwrap_or_default();
    let mut opening: HashMap<&'static str, f64> = HashMap::new();
    opening.insert(KIND_SHEEP, num(base.sheep));
    opening.insert(KIND_GOATS, num(base.goats));
    opening.insert(KIND_COWS, num(base.cows));
    // المشتريات: العملاء اللي في الملخص بس
    let mut received: HashMap<&'static str, f64> = HashMap::new();
    for c in &file.customers {
        if !c.in_summary {
            continue;
        }
        for r in &c.rows {
            *received.entry(KIND_SHEEP).or_insert(0.0) += num(r.sheep);
            *received.entry(KIND_GOATS).or_insert(0.0) += num(r.goats);
            *received.entry(KIND_COWS).or_insert(0.0) += num(r.cows);
        }
    }
    // الذبح السنوي المسجّل في الملف
    let mut annual: HashMap<&'static str, f64> = HashMap::new();
    for a in &file.annual {
        *annual.entry(KIND_SHEEP).or_insert(0.0) += num(a.sheep);
        *annual.entry(KIND_GOATS).or_insert(0.0) += num(a.goats);
        *annual.entry(KIND_COWS).or_insert(0.0) += num(a.cows);
    }
    // الذبح اليومي: الشهور اللي خلصت بتتجمّع على السنوي، والشهر الحالي بيفضل لوحده
    // (نفس split_daily في matching، بما فيها احتمال الحساب المزدوج لو حصل تداخل)
    let cur = chrono::Local::now().format("%Y-%m").to_string();
    let mut now: HashMap<&'static str, f64> = HashMap::new();
    for d in &file.daily {
        let month = d
            .date
            .clone()
            .map(|x| x.chars().take(7).collect::<String>())
            .unwrap_or_else(|| cur.clone());
        let target = if month.as_str() < cur.as_str() { &mut annual } else { &mut now };
        *target.entry(KIND_SHEEP).or_insert(0.0) += num(d.sheep);
        *target.entry(KIND_GOATS).or_insert(0.0) += num(d.goats);
        *target.entry(KIND_COWS).or_insert(0.0) += num(d.cows);
    }
    StockCalc { opening, received, annual, now }
}

pub fn opening_balance(db: &crate::model::Db, file: &MatchingFile) -> Vec<OpeningBalanceRow> {
    let c = stock_calc(file);
    OPENING_TYPES
        .iter()
        .map(|t| {
            // الرز والمصاحف مش موجودين في matching كرصيد مخزون، فبناخدهم من المستخدم
            let manual = t.kind == KIND_RICE || t.kind == KIND_MUSHAF;
            let qty = if manual {
                0.0
            } else {
                let q = c.opening.get(t.kind).copied().unwrap_or(0.0)
                    + c.received.get(t.kind).copied().unwrap_or(0.0)
                    - c.annual.get(t.kind).copied().unwrap_or(0.0)
                    - c.now.get(t.kind).copied().unwrap_or(0.0);
                // الرصيد الافتتاحي ما ينفعش يكون بالسالب
                q.max(0.0)
            };
            OpeningBalanceRow {
                kind: t.kind.to_string(),
                label: t.name.to_string(),
                qty,
                qty_text: fmt_qty(qty),
                existing: find_item(db, t.aliases).is_some(),
                source: if manual { "manual".to_string() } else { "file".to_string() },
            }
        })
        .collect()
}

// سطر في جدول حساب الرصيد اللي بيتعرض تحت الكميات (زي صفحة الملخص في matching)
#[derive(Serialize, Clone)]
pub struct OpeningPart {
    pub label: String,
    pub sheep: String,
    pub goats: String,
    pub cows: String,
    pub strong: bool,
}

pub fn opening_parts(file: &MatchingFile) -> Vec<OpeningPart> {
    let c = stock_calc(file);
    let get = |m: &HashMap<&'static str, f64>, k: &str| m.get(k).copied().unwrap_or(0.0);
    let row = |label: &str, sheep: f64, goats: f64, cows: f64, strong: bool| OpeningPart {
        label: label.to_string(),
        sheep: fmt_qty(sheep),
        goats: fmt_qty(goats),
        cows: fmt_qty(cows),
        strong,
    };
    let mut out: Vec<OpeningPart> = Vec::new();
    out.push(row("الرصيد الافتتاحي", get(&c.opening, KIND_SHEEP), get(&c.opening, KIND_GOATS), get(&c.opening, KIND_COWS), false));
    out.push(row("+ مستلم من العملاء", get(&c.received, KIND_SHEEP), get(&c.received, KIND_GOATS), get(&c.received, KIND_COWS), false));
    out.push(row("− الذبح السنوي (المرحل)", get(&c.annual, KIND_SHEEP), get(&c.annual, KIND_GOATS), get(&c.annual, KIND_COWS), false));
    out.push(row("− ذبح الشهر الحالي", get(&c.now, KIND_SHEEP), get(&c.now, KIND_GOATS), get(&c.now, KIND_COWS), false));
    let balance = |k: &str| get(&c.opening, k) + get(&c.received, k) - get(&c.annual, k) - get(&c.now, k);
    out.push(row("= الرصيد الحالي", balance(KIND_SHEEP), balance(KIND_GOATS), balance(KIND_COWS), true));
    out
}

// أرصدة الخزائن الافتتاحية: بنك البرنامج ونقدية البرنامج،
// والافتراضي خزينة البنك ودرج النقدية (والمستخدم يقدر يغيّرهم في النافذة)
pub fn opening_treasury(db: &crate::model::Db, file: &MatchingFile) -> Vec<OpeningTreasuryRow> {
    let bank = crate::treasury::bank_treasury(db);
    let cash = crate::invoice::default_treasury(db)
        .or_else(|| if db.treasuries.len() == 1 { db.treasuries.first().map(|t| t.id) } else { None });
    let rows = [
        ("bank", "بنك البرنامج", num(file.program_bank), bank),
        ("cash", "نقدية البرنامج", num(file.program_cash), cash),
    ];
    rows.iter()
        .map(|(key, label, amount, tr)| OpeningTreasuryRow {
            key: key.to_string(),
            label: label.to_string(),
            amount: *amount,
            amount_text: fmt_money(*amount),
            treasury: tr.unwrap_or(0),
            treasury_name: tr
                .and_then(|id| db.treasuries.iter().find(|t| t.id == id))
                .map(|t| t.name.clone())
                .unwrap_or_default(),
        })
        .collect()
}

// كل الخزائن للاختيار في نافذة الاستيراد
// الخزينة الافتراضية: «درج النقدية» الأول، وبعدها لو فيه خزينة واحدة بس
pub fn default_treasury_id(db: &crate::model::Db) -> Option<u32> {
    crate::invoice::default_treasury(db)
        .or_else(|| if db.treasuries.len() == 1 { db.treasuries.first().map(|t| t.id) } else { None })
}

pub fn treasury_options(db: &crate::model::Db) -> Vec<TreasuryOption> {
    db.treasuries
        .iter()
        .map(|t| TreasuryOption { id: t.id, name: t.name.clone() })
        .collect()
}

// كل أيام الملف (شراء وبيع) — بتتسجل «مستوردة» مع الرصيد الافتتاحي،
// عشان الاستيراد اللي بعده ياخد الأيام الجديدة بس
pub fn all_day_keys(file: &MatchingFile) -> Vec<String> {
    fn push(out: &mut Vec<String>, key: String) {
        if !out.iter().any(|k| k == &key) {
            out.push(key);
        }
    }
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let mut out: Vec<String> = Vec::new();
    for c in &file.customers {
        let first_known = c.rows.iter().filter_map(|r| r.date.clone()).min();
        for r in &c.rows {
            let date = r.date.clone().or_else(|| first_known.clone()).unwrap_or_else(|| today.clone());
            push(&mut out, buy_day_key(&date));
        }
    }
    for d in &file.daily {
        if let Some(date) = d.date.clone() {
            push(&mut out, sale_day_key(&date));
        }
    }
    out
}

// نتيجة أول استيراد (رصيد افتتاحي)
#[derive(Serialize)]
pub struct OpeningOutcome {
    pub message: String,
    pub opening_note: String,
    // وصف أرصدة الخزائن اللي اتسجلت
    pub treasury_note: String,
    // عدد الأيام اللي اتسجلت مستوردة
    pub days: usize,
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

// ملاحظات فاتورة البيع: مختصرة زي ما اتحددت، والرز بوحدته الملزوقة في الرقم
const NOTE_RICE: &str = "أرز";

// جمع «مصحف» على العدد: 1 مصحف، ومن 2 لـ 10 مصاحف، ومن 11 وطالع مصحف
fn mushaf_word(qty: f64) -> &'static str {
    let n = qty.round();
    if (qty - n).abs() > 1e-9 || n <= 1.0 || n >= 11.0 {
        "مصحف"
    } else {
        "مصاحف"
    }
}

// ملاحظات فاتورة البيع: الكميات والأصناف بس، من غير أي سعر ولا أصفار
// ذبح 1 خـ + 1 مـ + 1 بـ + 50ك أرز
pub fn build_sale_note(parts: &[(String, f64)]) -> String {
    let mut items: Vec<String> = Vec::new();
    let mut has_slaughter = false;
    for (kind, qty) in parts {
        if *qty <= 0.0 {
            continue;
        }
        let q = fmt_qty(*qty);
        if kind == KIND_SHEEP || kind == KIND_GOATS || kind == KIND_COWS {
            has_slaughter = true;
            let letter = TYPES.iter().find(|t| t.kind == kind).map(|t| t.letter).unwrap_or("");
            items.push(format!("{} {}", q, letter));
        } else if kind == KIND_RICE {
            // الرز: الوحدة «ك» ملزوقة في الكمية وبعدها مسافة قبل الاسم
            items.push(format!("{}ك {}", q, NOTE_RICE));
        } else if kind == KIND_MUSHAF {
            items.push(format!("{} {}", q, mushaf_word(*qty)));
        } else {
            items.push(format!("{} {}", q, kind));
        }
    }
    if items.is_empty() {
        return String::new();
    }
    // الفعل بحسب محتوى الفاتورة: فيها ذبائح = ذبح، وإلا توزيع
    let verb = if has_slaughter { "ذبح" } else { "توزيع" };
    format!("{} {}", verb, items.join(" + "))
}

// نوع الصنف من اسمه (نفس الأسماء البديلة اللي بنعرف بيها الأصناف)
fn kind_of_item_name(name: &str) -> &'static str {
    let n = norm_name(name);
    for t in TYPES.iter() {
        if t.aliases.iter().any(|a| norm_name(a) == n) {
            return t.kind;
        }
    }
    if ALIAS_RICE.iter().any(|a| norm_name(a) == n) {
        return KIND_RICE;
    }
    if ALIAS_MUSHAF.iter().any(|a| norm_name(a) == n) {
        return KIND_MUSHAF;
    }
    ""
}

// تلميح الملاحظات: نص جاهز من بنود الفاتورة اللي بتتكتب بإيد (بيع أو شراء)
// بيتعرض باهت في خانة الملاحظات، وبيتثبت قيمة بس لما المستخدم يدوس Tab.
pub fn note_hint(db: &crate::model::Db, pos: usize) -> String {
    let Some(inv) = db.invoices.get(pos) else {
        return String::new();
    };
    if inv.lines.is_empty() {
        return String::new();
    }
    if inv.kind == 1 {
        let mut parts: Vec<(String, f64)> = Vec::new();
        for l in &inv.lines {
            let name = item_name(db, l.item);
            let kind = kind_of_item_name(&name);
            let key = if kind.is_empty() { name } else { kind.to_string() };
            parts.push((key, l.qty));
        }
        build_sale_note(&parts)
    } else {
        let mut parts: Vec<NotePart> = Vec::new();
        for l in &inv.lines {
            let name = item_name(db, l.item);
            let kind = kind_of_item_name(&name);
            let (label, always) = if kind.is_empty() {
                (name, false)
            } else if kind == KIND_RICE || kind == KIND_MUSHAF {
                let lbl = if kind == KIND_RICE { NOTE_RICE.to_string() } else { "مصاحف".to_string() };
                (lbl, false)
            } else {
                let letter = TYPES.iter().find(|t| t.kind == kind).map(|t| t.letter).unwrap_or("");
                (letter.to_string(), true)
            };
            parts.push(NotePart { label, qty: l.qty, price: l.price, show_qty_always: always });
        }
        build_note("شراء", &parts)
    }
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
    // سطور فاضية (لا يوجد ماشية ولا مبلغ) اتخطّت
    pub skipped_rows: usize,
    // أصناف هتتضاف لأنها مش موجودة في بسيط
    pub new_items: Vec<String>,
    // الرصيد الافتتاحي اللي هيتسجل على الأصناف (من سطور الترحيل)
    pub opening: Vec<OpeningRow>,
    // أيام الذبح الجديدة (فاتورة بيع لكل يوم، كلها بسعر زيرو)
    pub slaughter: Vec<SlaughterRow>,
    // أيام ذبح لا يوجد فيها حيوانات (اتخطّت)
    pub slaughter_empty: usize,
    pub main_account: String,
    pub main_account_id: u32,
    pub treasury: String,
    // الخزينة الافتراضية (اللي الفواتير هتتحرك عليها) — المستخدم بيقدر يغيّرها من الشاشة
    pub treasury_id: u32,
    // خيارات الخزائن للاختيار في شاشة الاستيراد
    pub treasury_list: Vec<TreasuryOption>,
    // أيام اتستيردت قبل كده والأرقام في matching بقت مختلفة
    pub changed: Vec<ChangedDay>,
    pub invoice_date: String,
    // مجموع إجماليات السطور الجديدة (من غير الترحيل)
    pub total: f64,
    pub total_text: String,
    // أول استيراد (الداتابيز فاضية): رصيد افتتاحي بس، من غير أي فواتير
    pub first_import: bool,
    // ترقيم الفواتير: أول رقم متاح لكل سلسلة، والأرقام المستخدمة قبل كده
    pub next_no: u32,
    pub sale_next_no: u32,
    pub used_nos: Vec<u32>,
    // مسار الملف اللي اتقرا (الواجهة بترجعه في التأكيد)
    pub path: String,
    // جدول الرصيد الافتتاحي (في وضع أول استيراد)
    pub opening_balance: Vec<OpeningBalanceRow>,
    // حساب الرصيد بالتفصيل (نفس سطور صفحة الملخص في matching)
    pub opening_parts: Vec<OpeningPart>,
    // أرصدة الخزائن الافتتاحية (بنك البرنامج / نقدية البرنامج)
    pub opening_treasury: Vec<OpeningTreasuryRow>,
    // الخزائن اللي المستخدم يختار منها
    pub treasuries: Vec<TreasuryOption>,
    // عدد الأيام اللي هتتسجل مستوردة مع الرصيد الافتتاحي
    pub opening_days: usize,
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
    first_import: bool,
    snaps: &[crate::settings::SeenDay],
) -> ImportPreview {
    // أول استيراد والداتابيز فاضية: كل اللي في الملف يدخل رصيد افتتاحي كميات بس،
    // مهما كانت الفترة، ومن غير أي فواتير شراء
    if first_import {
        let opening_balance = opening_balance(db, file);
        let days = all_day_keys(file);
        let opening_treasury = opening_treasury(db, file);
        let treasuries = treasury_options(db);
        let main_account = crate::invoice::default_account(db);
        return ImportPreview {
            file_name: file_name.to_string(),
            rows: Vec::new(),
            customers: Vec::new(),
            last_import: last_import.to_string(),
            known_days: seen.len(),
            new_days: 0,
            ignored_days: 0,
            ignored_slaughter: 0,
            skipped_rows: 0,
            new_items: Vec::new(),
            opening: Vec::new(),
            slaughter: Vec::new(),
            slaughter_empty: 0,
            main_account: main_account
                .and_then(|id| db.accounts.iter().find(|a| a.id == id))
                .map(|a| a.name.clone())
                .unwrap_or_default(),
            main_account_id: main_account.unwrap_or(0),
            treasury: crate::invoice::default_treasury(db)
                .and_then(|id| db.treasuries.iter().find(|t| t.id == id))
                .map(|t| t.name.clone())
                .unwrap_or_default(),
            treasury_id: crate::invoice::default_treasury(db).unwrap_or(0),
            treasury_list: treasury_options(db),
            changed: Vec::new(),
            invoice_date: chrono::Local::now().format("%Y-%m-%d").to_string(),
            total: 0.0,
            total_text: fmt_money(0.0),
            first_import: true,
            next_no: crate::invoice::next_no(db, 0),
            sale_next_no: crate::invoice::next_no(db, 1),
            used_nos: db
                .invoices
                .iter()
                .filter(|i| i.saved && i.kind == 0)
                .map(|i| i.no)
                .collect(),
            path: String::new(),
            opening_balance,
            opening_parts: opening_parts(file),
            opening_treasury,
            treasuries,
            opening_days: days.len(),
        };
    }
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
        treasury: default_treasury_id(db)
            .and_then(|id| db.treasuries.iter().find(|t| t.id == id))
            .map(|t| t.name.clone())
            .unwrap_or_default(),
        treasury_id: default_treasury_id(db).unwrap_or(0),
        treasury_list: treasury_options(db),
        changed: changed_days(file, snaps),
        invoice_date,
        total,
        total_text: fmt_money(total),
        first_import: false,
        next_no: crate::invoice::next_no(db, 0),
        sale_next_no: crate::invoice::next_no(db, 1),
        used_nos: db
            .invoices
            .iter()
            .filter(|i| i.saved && i.kind == 0)
            .map(|i| i.no)
            .collect(),
        path: String::new(),
        opening_balance: Vec::new(),
        opening_parts: Vec::new(),
        opening_treasury: Vec::new(),
        treasuries: Vec::new(),
        opening_days: 0,
    }
}

// ====================== الأصناف الموجودة ======================
// الاستيراد بيملأ فواتير بس: مبيعملش أي صنف جديد. أي صنف ناقص = رسالة واضحة، مش إنشاء.

pub fn missing_item_message(name: &str) -> String {
    format!(
        "لا يوجد صنف «{}» في البرنامج. الاستيراد يملأ الفواتير ولا ينشئ أصنافًا — أنشئ الأصناف الناقصة من تبويب البيانات الأساسية ثم استورد",
        name
    )
}

// صنف نوع معروف (ماشية/رز/مصاحف) بأسمائه البديلة — لازم يكون موجود قبل الاستيراد
pub fn existing_type_item(db: &crate::model::Db, kind: &str) -> Result<u32, String> {
    let t = OPENING_TYPES
        .iter()
        .find(|t| t.kind == kind)
        .ok_or("نوع غير معروف")?;
    find_item(db, t.aliases).ok_or_else(|| missing_item_message(t.name))
}

// صنف الخدمات اللي سطور الخدمة بتتحط عليه («خدمات»)
pub fn service_item(db: &crate::model::Db) -> Option<u32> {
    find_item_by_name(db, ITEM_SERVICE)
}

pub fn item_exists(db: &crate::model::Db, id: u32) -> bool {
    db.items.iter().any(|i| i.id == id)
}

pub fn item_name(db: &crate::model::Db, id: u32) -> String {
    db.items
        .iter()
        .find(|i| i.id == id)
        .map(|i| i.name.clone())
        .unwrap_or_default()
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
    // حساب السطر (من القايمة اللي جنبه في الشاشة): 0 = الحساب الرئيسي
    #[serde(default)]
    pub account: u32,
    #[serde(default)]
    pub sub: u32,
    // خزينة السطر (0 = الخزينة الافتراضية المختارة في الشاشة)
    #[serde(default)]
    pub treasury: u32,
    // رقم الفاتورة اللي السطر بيروح لها (0 = يترقم تلقائي)
    #[serde(default)]
    pub no: u32,
}

// رصيد خزينة افتتاحي جاي من الواجهة بعد التعديل
#[derive(Deserialize)]
pub struct OpeningTreasuryLine {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub amount: String,
    #[serde(default)]
    pub treasury: u32,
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
    // رقم فاتورة البيع (0 = يترقم تلقائي)
    #[serde(default)]
    pub no: u32,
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
    // كل يوم فاتورته لوحده: (اليوم + الحساب + الخزينة) = فاتورة واحدة
    pub date: String,
    pub account: u32,
    pub sub: u32,
    // خزينة الفاتورة (كل سطر بختياره، والافتراضي خزينة الشاشة)
    pub treasury: u32,
    // رقم الفاتورة (0 = يترقم تلقائي من آخر فاتورة شراء محفوظة + ١)
    pub no: u32,
    // اسم الخدمة الموحّد لمجموعة خدمة (فاضي لمجموعة الحيوانات): كل بند خدمة فاتورته لوحده
    pub key_name: String,
    pub animals: Sums,
    pub services: Vec<ServiceSum>,
    // نصوص خانة «ملاحظات» لسطور الخدمات زي ما هي — بتروح في ملاحظات الفاتورة
    pub service_notes: Vec<String>,
    // عدد سطور الخدمة اللي جت من الملف (قبل ما تتجمّع على بند واحد)
    pub service_count: usize,
}

// بنجمع سطور الواجهة: العدد من خانة الكمية، والقيمة من الإجمالي (ولو فاضي: الكمية × السعر).
// كل سطر بياخد الحساب اللي جنبه في الشاشة (0 = الحساب الرئيسي)، والفاتورة بتتكوّن لكل (يوم + حساب).
pub fn group_lines(
    lines: &[ImportLine],
    main_account: u32,
    fallback_date: &str,
    default_treasury: u32,
) -> Result<Vec<Group>, String> {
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
            return Err("لا يمكن أن يكون الإجمالي سالبًا".into());
        }
        let (account, sub) = match l.kind.as_str() {
            KIND_SERVICE | KIND_SHEEP | KIND_GOATS | KIND_COWS => {
                (if l.account == 0 { main_account } else { l.account }, l.sub)
            }
            other => return Err(format!("نوع غير معروف: {}", other)),
        };
        let date = if l.date.trim().is_empty() { fallback_date.to_string() } else { l.date.clone() };
        // الخدمة مالهاش فاتورة اليوم: كل بند خدمة (اسم + يوم + حساب) فاتورته لوحده،
        // والحيوانات فاتورة اليوم زي ما هي.
        // بند الخدمة بيدخل فاتورة اليوم زي أي سطر تاني: التجميع على (اليوم + الحساب + الخزينة) بس
        let key_name = String::new();
        let treasury = if l.treasury == 0 { default_treasury } else { l.treasury };
        let gi = match groups.iter().position(|g| {
            g.account == account
                && g.sub == sub
                && g.date == date
                && g.key_name == key_name
                && g.treasury == treasury
        }) {
            Some(p) => p,
            None => {
                groups.push(Group {
                    date,
                    account,
                    sub,
                    treasury,
                    no: l.no,
                    key_name,
                    animals: Sums::default(),
                    services: Vec::new(),
                    service_notes: Vec::new(),
                    service_count: 0,
                });
                groups.len() - 1
            }
        };
        // رقم الفاتورة: أول سطر بيرقم المجموعة
        if groups[gi].no == 0 && l.no > 0 {
            groups[gi].no = l.no;
        }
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
            // نص «ملاحظات» من الملف بيتحفظ زي ما هو، ومكانه ملاحظات الفاتورة
            g.service_count += 1;
            let raw = l.note.trim();
            if !raw.is_empty() {
                g.service_notes.push(raw.to_string());
            }
        } else {
            add_sum(&mut g.animals, &l.kind, qty, total);
        }
    }
    // الحساب الرئيسي الأول، وبعدين بالتاريخ، وفي نفس اليوم الحيوانات الأول وبعدها الخدمات
    // (الخدمات بترتيب ظهورها في الملف — الفرز مستقر)
    groups.sort_by(|a, b| {
        let ka = (
            if a.account == main_account && a.sub == 0 { 0 } else { 1 },
            a.date.clone(),
            a.treasury,
            if a.services.is_empty() { 0 } else { 1 },
        );
        let kb = (
            if b.account == main_account && b.sub == 0 { 0 } else { 1 },
            b.date.clone(),
            b.treasury,
            if b.services.is_empty() { 0 } else { 1 },
        );
        ka.cmp(&kb)
    });
    Ok(groups)
}

// بنود الفاتورة لمجموعة: بند لكل نوع + بند لكل خدمة، والسعر = الإجمالي ÷ العدد
pub fn group_plan(g: &Group) -> Vec<(String, f64, f64, bool)> {
    // (kind, qty, price, is_service) — kind = نوع الماشية، أو «خدمات» لبند الخدمات المجمّع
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
    // بند خدمة واحد لكل مجموعة خدمة (المجموعة نفسها بند خدمة واحد بتاريخه وحسابه)
    for s in g.services.iter() {
        if s.sum.qty > 0.0 {
            out.push((ITEM_SERVICE.to_string(), s.sum.qty, s.sum.total / s.sum.qty, true));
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
        out.push((KIND_RICE.to_string(), rice));
    }
    Ok(out)
}

// ملاحظات فاتورة البيع: ذبح 1 خـ + 1 مـ + 1 بـ + 50ك أرز — توزيع 2 مصاحف
pub fn slaughter_notes(day: &SlaughterLine) -> Result<String, String> {
    Ok(build_sale_note(&slaughter_plan(day)?))
}

// ملاحظات فاتورة الشراء المستوردة:
// - الحيوانات: «شراء 4 خـ * 78 + 2 مـ * 40»
// - الخدمات: نص خانة «ملاحظات» من الملف زي ما هو، من غير أي صياغة
pub fn group_notes(g: &Group) -> String {
    let mut animals: Vec<NotePart> = Vec::new();
    for t in TYPES.iter() {
        if t.service {
            continue;
        }
        let s = sum_of(&g.animals, t.kind);
        if s.qty > 0.0 {
            animals.push(NotePart {
                label: t.letter.to_string(),
                qty: s.qty,
                price: s.total / s.qty,
                show_qty_always: true,
            });
        }
    }
    let services: Vec<String> = g.service_notes.clone();

    let animals_note = build_note("شراء", &animals);
    if animals_note.is_empty() {
        return services.join(" + ");
    }
    if services.is_empty() {
        return animals_note;
    }
    format!("{} + {}", animals_note, services.join(" + "))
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
    // عدد سطور الخدمات اللي اتحطت على صنف الخدمات، واسم الصنف
    pub service_lines: usize,
    pub service_item_name: String,
    pub message: String,
}
