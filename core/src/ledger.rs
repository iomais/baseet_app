// دفتر المورد: نفس شكل دفتر التاجر في برنامج matching (تاريخ، بيان، كمية، أبقار، ماعز، خراف،
// سعر، إجمالي، مدفوع، ملاحظات، رصيد) — بس بيتجمّع تلقائي من مستندات سهل:
// فاتورة الشراء بتعمل سطر بالكميات والأصناف، والسند بيعمل سطر مدفوع، والأصناف الخدمية
// (بنزين، طباعة، كهربا، مصاريف بنكية) بتظهر بسطر «خدمة» بالكمية والإجمالي.
// مفيش أي إدخال يدوي هنا، ومفيش أي حاجة للواجهة في الملف ده.

use chrono::{Datelike, NaiveDate};
use serde::Serialize;

use crate::accounts::sub_opening;
use crate::model::*;
use crate::lists::account_text;
use crate::text::{fmt_date, fmt_money, fmt_qty, parse_date};

pub const MONTHS_AR: [&str; 12] = [
    "يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو",
    "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر",
];

// «2026-12» → «ديسمبر 2026»
pub fn month_label(month: &str) -> String {
    let y = month.get(0..4).unwrap_or("");
    let m: usize = month.get(5..7).and_then(|s| s.parse().ok()).unwrap_or(0);
    if m >= 1 && m <= 12 {
        format!("{} {}", MONTHS_AR[m - 1], y)
    } else {
        month.to_string()
    }
}

pub fn month_start(month: &str) -> Option<NaiveDate> {
    parse_date(&format!("{}-01", month))
}

pub fn month_end(month: &str) -> Option<NaiveDate> {
    let start = month_start(month)?;
    let (y, m) = (start.year(), start.month());
    let next = if m == 12 { NaiveDate::from_ymd_opt(y + 1, 1, 1)? } else { NaiveDate::from_ymd_opt(y, m + 1, 1)? };
    next.pred_opt()
}

pub fn shift_month(month: &str, n: i32) -> String {
    let Some(d) = month_start(month) else { return month.to_string() };
    let total = d.year() * 12 + (d.month() as i32 - 1) + n;
    let y = total.div_euclid(12);
    let m = total.rem_euclid(12) + 1;
    format!("{:04}-{:02}", y, m)
}

// نوع الصنف من اسمه: 0 = مش حيوان (خدمة أو بضاعة)، 1 = خراف، 2 = ماعز، 3 = أبقار
pub fn animal_kind(name: &str) -> u8 {
    let n = name.trim();
    if n.contains("خروف") || n.contains("خراف") || n.contains("غنم") || n.contains("ضأن") {
        1
    } else if n.contains("ماعز") || n.contains("معز") || n.contains("عنز") {
        2
    } else if n.contains("بقر") || n.contains("بقرة") || n.contains("عجل") {
        3
    } else {
        0
    }
}

fn money(x: f64) -> String {
    if x.abs() < 0.005 {
        String::new()
    } else {
        fmt_money(x)
    }
}

fn qty(x: f64) -> String {
    if x.abs() < 0.0005 {
        String::new()
    } else {
        fmt_qty(x)
    }
}

#[derive(Clone, Default, Serialize)]
pub struct LedgerTotals {
    pub qty: f64,
    pub cows: f64,
    pub goats: f64,
    pub sheep: f64,
    pub total: f64,
    pub paid: f64,
    pub balance: f64,
    pub qty_text: String,
    pub cows_text: String,
    pub goats_text: String,
    pub sheep_text: String,
    pub total_text: String,
    pub paid_text: String,
    pub balance_text: String,
}

impl LedgerTotals {
    fn finish(&mut self) {
        self.qty_text = qty(self.qty);
        self.cows_text = qty(self.cows);
        self.goats_text = qty(self.goats);
        self.sheep_text = qty(self.sheep);
        self.total_text = money(self.total);
        self.paid_text = money(self.paid);
        self.balance_text = fmt_money(self.balance.abs());
    }
}

#[derive(Clone, Serialize)]
pub struct LedgerRow {
    pub serial: usize,
    pub date: String,
    pub date_iso: String,
    pub source: String,
    pub movement: String,
    pub qty_text: String,
    pub cows_text: String,
    pub goats_text: String,
    pub sheep_text: String,
    pub price_text: String,
    pub total_text: String,
    pub paid_text: String,
    pub notes: String,
    pub balance: f64,
    pub balance_text: String,
    pub neg: bool,
    pub inv: i32,
    pub tx: i32,
}

#[derive(Clone, Serialize)]
pub struct LedgerView {
    pub title: String,
    pub month: String,
    pub month_label: String,
    pub prev_month: String,
    pub next_month: String,
    pub has_prev: bool,
    pub has_next: bool,
    pub carry_date: String,
    pub carry: LedgerTotals,
    pub rows: Vec<LedgerRow>,
    pub totals: LedgerTotals,
    pub balance: f64,
    pub balance_text: String,
    pub side: String,
    pub summary: String,
}

struct Ev {
    date: NaiveDate,
    order: u8,
    source: String,
    movement: String,
    qty: f64,
    cows: f64,
    goats: f64,
    sheep: f64,
    price: f64,
    price_text: String,
    total: f64,
    paid: f64,
    notes: String,
    inv: i32,
    tx: i32,
}

fn item_name(db: &Db, id: u32) -> String {
    db.items.iter().find(|i| i.id == id).map(|i| i.name.clone()).unwrap_or_default()
}

// أول شهر فيه حركة للحساب (لو مفيش، الشهر الحالي)
pub fn first_month(db: &Db, acc: u32, sub: u32) -> String {
    let mut first: Option<String> = None;
    let mut take = |d: &str| {
        if let Some(dt) = parse_date(d) {
            let k = format!("{:04}-{:02}", dt.year(), dt.month());
            if first.as_ref().map(|f| k < *f).unwrap_or(true) {
                first = Some(k);
            }
        }
    };
    for inv in db.invoices.iter().filter(|i| i.saved && i.account == Some(acc) && i.sub == Some(sub)) {
        take(&inv.date);
    }
    let ep = Ep::Per(acc, sub);
    for t in &db.person_tx {
        if t.vkind != 0 && (t.from_ep() == ep || t.to_ep() == ep) {
            take(&t.date);
        }
    }
    for r in db.trader_rows.iter().filter(|r| r.acc == acc && r.sub == sub) {
        take(&r.date);
    }
    first.unwrap_or_else(|| chrono::Local::now().format("%Y-%m").to_string())
}

// رصيد الحساب كله (كل الشهور): الافتتاحي + الفواتير + السندات + السطور المستوردة.
// موجب = عليه (هو اللي علينا)، سالب = له (إحنا اللي علينا). التحويلات العادية مش داخلة هنا.
pub fn balance_all(db: &Db, acc: u32, sub: u32) -> f64 {
    let ep = Ep::Per(acc, sub);
    let mut b = sub_opening(db, acc, sub);
    for inv in db
        .invoices
        .iter()
        .filter(|i| i.saved && i.kind == 0 && i.account == Some(acc) && i.sub == Some(sub))
    {
        let total: f64 = inv.lines.iter().map(|l| l.qty * l.price).sum();
        b += if inv.credit { total } else { 0.0 };
    }
    for t in &db.person_tx {
        if t.vkind == 0 {
            continue;
        }
        if t.to_ep() == ep {
            b -= t.amount;
        }
        if t.from_ep() == ep {
            b += t.amount;
        }
    }
    for r in db.trader_rows.iter().filter(|r| r.acc == acc && r.sub == sub) {
        b += r.total - r.paid;
    }
    b
}

pub fn ledger(db: &Db, acc: u32, sub: u32, month: &str) -> LedgerView {
    let start = month_start(month).unwrap_or_else(|| chrono::Local::now().date_naive());
    let end = month_end(month).unwrap_or(start);
    let ep = Ep::Per(acc, sub);
    let mut evs: Vec<Ev> = Vec::new();

    // فواتير الشراء على الحساب: كميات لكل نوع + إجمالي، والمدفوع لو نقدي
    for (pos, inv) in db.invoices.iter().enumerate() {
        if !inv.saved || inv.kind != 0 || inv.account != Some(acc) || inv.sub != Some(sub) {
            continue;
        }
        let Some(d) = parse_date(&inv.date) else { continue };
        let total: f64 = inv.lines.iter().map(|l| l.qty * l.price).sum();
        let (mut qty_s, mut cows, mut goats, mut sheep) = (0.0, 0.0, 0.0, 0.0);
        let mut prices: Vec<f64> = Vec::new();
        for l in &inv.lines {
            match animal_kind(&item_name(db, l.item)) {
                1 => sheep += l.qty,
                2 => goats += l.qty,
                3 => cows += l.qty,
                _ => qty_s += l.qty,
            }
            if l.price.abs() > 0.0005 {
                prices.push(l.price);
            }
        }
        let price_text = if prices.len() == 1 {
            fmt_money(prices[0])
        } else {
            String::new()
        };
        evs.push(Ev {
            date: d,
            order: 1,
            source: if inv.credit { "شراء آجل".into() } else { "شراء نقدي".into() },
            movement: format!("فاتورة شراء رقم {}", inv.no),
            qty: qty_s,
            cows,
            goats,
            sheep,
            price: if prices.len() == 1 { prices[0] } else { 0.0 },
            price_text,
            total,
            paid: if inv.credit { 0.0 } else { total },
            notes: inv.notes.clone(),
            inv: pos as i32,
            tx: -1,
        });
    }

    // السندات: صرف = دفعنا له، قبض = دفع لنا (بيتسجل بالسالب في عمود المدفوع)
    for t in &db.person_tx {
        if t.vkind == 0 {
            continue;
        }
        let Some(d) = parse_date(&t.date) else { continue };
        let (is_from, is_to) = (t.from_ep() == ep, t.to_ep() == ep);
        if !is_from && !is_to {
            continue;
        }
        let paid = if is_to { t.amount } else { -t.amount };
        evs.push(Ev {
            date: d,
            order: 2,
            source: if t.vkind == 2 { "صرف".into() } else { "قبض".into() },
            movement: if t.vkind == 2 {
                format!("سند صرف رقم {}", t.vno)
            } else {
                format!("سند قبض رقم {}", t.vno)
            },
            qty: 0.0,
            cows: 0.0,
            goats: 0.0,
            sheep: 0.0,
            price: 0.0,
            price_text: String::new(),
            total: 0.0,
            paid,
            notes: t.notes.clone(),
            inv: -1,
            tx: t.no as i32,
        });
    }

    // سطور مستوردة من برنامج matching (تاريخ قديم): بتظهر زي ما هي وبعلامة «مستورد»
    for r in db.trader_rows.iter().filter(|r| r.acc == acc && r.sub == sub) {
        // سطر من غير تاريخ: بيتحسب في الترحيل (زي matching) ومش بيتعرض في شهر معيّن
        let d = parse_date(&r.date).unwrap_or_else(|| NaiveDate::from_ymd_opt(1900, 1, 1).unwrap());
        evs.push(Ev {
            date: d,
            order: 3,
            source: "مستورد".into(),
            movement: if r.note.is_empty() { "سطر مستورد".into() } else { r.note.clone() },
            qty: r.qty,
            cows: r.cows,
            goats: r.goats,
            sheep: r.sheep,
            price: r.price,
            price_text: if r.price.abs() > 0.0005 { fmt_money(r.price) } else { String::new() },
            total: r.total,
            paid: r.paid,
            notes: String::new(),
            inv: -1,
            tx: -1,
        });
    }

    evs.sort_by(|a, b| a.date.cmp(&b.date).then(a.order.cmp(&b.order)).then(a.inv.cmp(&b.inv)));

    // ترحيل: كل اللي قبل أول الشهر
    let mut carry = LedgerTotals::default();
    let mut rows: Vec<LedgerRow> = Vec::new();
    let mut balance = sub_opening(db, acc, sub);
    let mut totals = LedgerTotals::default();
    let mut serial = 1;
    for e in evs {
        balance += e.total - e.paid;
        if e.date < start {
            carry.qty += e.qty;
            carry.cows += e.cows;
            carry.goats += e.goats;
            carry.sheep += e.sheep;
            carry.total += e.total;
            carry.paid += e.paid;
            continue;
        }
        if e.date > end {
            continue;
        }
        totals.qty += e.qty;
        totals.cows += e.cows;
        totals.goats += e.goats;
        totals.sheep += e.sheep;
        totals.total += e.total;
        totals.paid += e.paid;
        rows.push(LedgerRow {
            serial,
            date: fmt_date(&e.date.to_string()),
            date_iso: e.date.to_string(),
            source: e.source,
            movement: e.movement,
            qty_text: qty(e.qty),
            cows_text: qty(e.cows),
            goats_text: qty(e.goats),
            sheep_text: qty(e.sheep),
            price_text: e.price_text,
            total_text: money(e.total),
            paid_text: money(e.paid),
            notes: e.notes,
            balance,
            balance_text: fmt_money(balance.abs()),
            neg: balance < -0.005,
            inv: e.inv,
            tx: e.tx,
        });
        serial += 1;
    }
    carry.balance = sub_opening(db, acc, sub)
        + carry.total
        - carry.paid;
    // ترحيل بالمفهوم المتفق عليه: إجمالي − مدفوع (+ الافتتاحي)
    carry.finish();
    totals.balance = balance;
    totals.finish();

    let side = if balance > 0.005 {
        "عليه".to_string()
    } else if balance < -0.005 {
        "له".to_string()
    } else {
        String::new()
    };
    let prev = shift_month(month, -1);
    let next = shift_month(month, 1);
    let has_prev = prev.as_str() >= first_month(db, acc, sub).as_str();
    let now_month = chrono::Local::now().format("%Y-%m").to_string();
    let has_next = next.as_str() <= now_month.as_str();

    LedgerView {
        title: account_text(&db.accounts, Some(acc), Some(sub)),
        month: month.to_string(),
        month_label: month_label(month),
        prev_month: prev,
        next_month: next,
        has_prev,
        has_next,
        carry_date: start.pred_opt().unwrap_or(start).to_string(),
        carry,
        rows,
        totals,
        balance,
        balance_text: fmt_money(balance.abs()),
        side,
        summary: format!(
            "دفتر المورد: {} — {}   |   الرصيد: {} {}",
            account_text(&db.accounts, Some(acc), Some(sub)),
            month_label(month),
            fmt_money(balance.abs()),
            if balance > 0.005 { "عليه" } else if balance < -0.005 { "له" } else { "" }
        ),
    }
}
