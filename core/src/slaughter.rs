// الذبح اليومي والسنوي: نفس منطق برنامج matching بالظبط.
// اليومي: سطر لكل تاريخ فيه أبقار/ماعز/خراف.
// السنوي: الشهور اللي خلصت بتتجمّع تلقائي من اليومي، والشهور القديمة المستوردة
// بتتحفظ كإجمالي شهري جاهز. الشهر الحالي بيفضل في اليومي لحد ما يخلص.
// مفيش أي حاجة للواجهة هنا.

use chrono::{Datelike, Local};
use serde::Serialize;

use crate::ledger::{month_label, shift_month};
use crate::model::*;
use crate::text::{fmt_date, fmt_qty};

fn qty(x: f64) -> String {
    if x.abs() < 0.0005 {
        String::new()
    } else {
        fmt_qty(x)
    }
}

fn now_month() -> String {
    Local::now().format("%Y-%m").to_string()
}

fn now_year() -> i32 {
    Local::now().year()
}

#[derive(Clone, Default, Serialize)]
pub struct SlaughterTotals {
    pub cows: f64,
    pub goats: f64,
    pub sheep: f64,
    pub cows_text: String,
    pub goats_text: String,
    pub sheep_text: String,
}

impl SlaughterTotals {
    pub fn add(&mut self, c: &SlaughterCount) {
        self.cows += c.cows;
        self.goats += c.goats;
        self.sheep += c.sheep;
    }
    pub fn finish(&mut self) {
        self.cows_text = qty(self.cows);
        self.goats_text = qty(self.goats);
        self.sheep_text = qty(self.sheep);
    }
    pub fn is_empty(&self) -> bool {
        self.cows.abs() < 0.0005 && self.goats.abs() < 0.0005 && self.sheep.abs() < 0.0005
    }
}

#[derive(Clone, Serialize)]
pub struct SlaughterRow {
    pub date: String,
    pub date_iso: String,
    pub cows_text: String,
    pub goats_text: String,
    pub sheep_text: String,
    pub empty: bool,
}

#[derive(Clone, Serialize)]
pub struct SlaughterDailyView {
    pub month: String,
    pub month_label: String,
    pub prev_month: String,
    pub next_month: String,
    pub has_prev: bool,
    pub has_next: bool,
    pub rows: Vec<SlaughterRow>,
    pub totals: SlaughterTotals,
    pub today: String,
    pub summary: String,
}

#[derive(Clone, Serialize)]
pub struct AnnualRow {
    pub month: u32,
    pub label: String,
    pub cows_text: String,
    pub goats_text: String,
    pub sheep_text: String,
    pub running_text: String,
    pub status: String,
    pub current: bool,
    pub empty: bool,
}

#[derive(Clone, Serialize)]
pub struct SlaughterAnnualView {
    pub year: i32,
    pub years: Vec<i32>,
    pub opening: SlaughterTotals,
    pub rows: Vec<AnnualRow>,
    pub totals: SlaughterTotals,
    pub summary: String,
}

// ====================== اليومي ======================

pub fn daily_view(db: &Db, month: &str) -> SlaughterDailyView {
    let month = if month.len() == 7 { month.to_string() } else { now_month() };
    let mut rows: Vec<&SlaughterDay> = db
        .slaughter_daily
        .iter()
        .filter(|r| r.date.get(0..7) == Some(month.as_str()))
        .collect();
    rows.sort_by(|a, b| a.date.cmp(&b.date));

    let mut totals = SlaughterTotals::default();
    let out = rows
        .iter()
        .map(|r| {
            totals.cows += r.cows;
            totals.goats += r.goats;
            totals.sheep += r.sheep;
            SlaughterRow {
                date: fmt_date(&r.date),
                date_iso: r.date.clone(),
                cows_text: qty(r.cows),
                goats_text: qty(r.goats),
                sheep_text: qty(r.sheep),
                empty: r.cows.abs() < 0.0005 && r.goats.abs() < 0.0005 && r.sheep.abs() < 0.0005,
            }
        })
        .collect::<Vec<_>>();
    totals.finish();

    let prev = shift_month(&month, -1);
    let next = shift_month(&month, 1);
    let cur = now_month();
    let first = db
        .slaughter_daily
        .iter()
        .filter_map(|r| r.date.get(0..7).map(|s| s.to_string()))
        .min()
        .unwrap_or_else(|| month.clone());
    let has_prev = prev.as_str() >= first.as_str();
    let has_next = next.as_str() <= cur.as_str();

    SlaughterDailyView {
        month_label: month_label(&month),
        summary: format!(
            "الذبح اليومي — {}   |   خراف: {}   ماعز: {}   أبقار: {}",
            month_label(&month),
            if totals.sheep_text.is_empty() { "0".into() } else { totals.sheep_text.clone() },
            if totals.goats_text.is_empty() { "0".into() } else { totals.goats_text.clone() },
            if totals.cows_text.is_empty() { "0".into() } else { totals.cows_text.clone() },
        ),
        prev_month: prev,
        next_month: next,
        has_prev,
        has_next,
        rows: out,
        totals,
        today: Local::now().format("%Y-%m-%d").to_string(),
        month,
    }
}

// ====================== السنوي ======================

pub fn annual_view(db: &Db, year: i32) -> SlaughterAnnualView {
    let year = if year > 1900 { year } else { now_year() };
    annual_view_at(db, year, &now_month())
}

// نفس الحساب بس بتاريخ مرجعي ثابت (لاختبار المطابقة مع matching)
pub fn annual_view_at(db: &Db, year: i32, cur: &str) -> SlaughterAnnualView {
    let cur = cur.to_string();
    let cur_year: i32 = cur.get(0..4).and_then(|s| s.parse().ok()).unwrap_or(year);
    let cur_month: u32 = cur.get(5..7).and_then(|s| s.parse().ok()).unwrap_or(12);

    let mut rows = Vec::new();
    let mut totals = SlaughterTotals::default();
    for m in 1..=12u32 {
        let mut c = SlaughterCount::default();
        // الإجمالي المستورد (شهور قديمة)
        let mut stored = false;
        for s in db.slaughter_annual.iter().filter(|s| s.year == year && s.month == m) {
            c.cows += s.cows;
            c.goats += s.goats;
            c.sheep += s.sheep;
            stored = true;
        }
        // التجميع التلقائي من اليومي — للشهور اللي خلصت بس
        let mk = format!("{:04}-{:02}", year, m);
        let finished = mk.as_str() < cur.as_str();
        let mut auto = false;
        // الشهر الحالي كمان بيتجمع للعرض (بيتعلّم «جارٍ») بس مش داخل في إجمالي السنة
        if finished || (year == cur_year && m == cur_month) {
            for d in db.slaughter_daily.iter().filter(|d| d.date.get(0..7) == Some(mk.as_str())) {
                c.cows += d.cows;
                c.goats += d.goats;
                c.sheep += d.sheep;
                auto = true;
            }
        }
        let is_current = year == cur_year && m == cur_month;
        let mut t = SlaughterTotals::default();
        t.add(&c);
        t.finish();
        let empty = t.is_empty();
        let status = if is_current {
            "جارٍ — بيتحوّل للسنوي أول الشهر الجاي".to_string()
        } else if !finished && year >= cur_year {
            String::new()
        } else if stored && auto {
            "مستورد + تجميع".to_string()
        } else if stored {
            "مستورد".to_string()
        } else if auto {
            "تجميع تلقائي".to_string()
        } else {
            String::new()
        };
        if !is_current {
            totals.cows += c.cows;
            totals.goats += c.goats;
            totals.sheep += c.sheep;
        }
        rows.push(AnnualRow {
            month: m,
            label: month_label(&format!("{:04}-{:02}", year, m)),
            cows_text: t.cows_text,
            goats_text: t.goats_text,
            sheep_text: t.sheep_text,
            running_text: String::new(),
            status,
            current: is_current,
            empty,
        });
    }
    totals.finish();

    // عمود التراكمي: مجموع الشهور المقفولة لحد الشهر ده
    let mut run = SlaughterTotals::default();
    for r in rows.iter_mut() {
        if !r.current {
            let c = SlaughterCount {
                cows: parse_text(&r.cows_text),
                goats: parse_text(&r.goats_text),
                sheep: parse_text(&r.sheep_text),
            };
            run.add(&c);
            run.finish();
            r.running_text = format!("{} / {} / {}", run.sheep_text, run.goats_text, run.cows_text);
        }
    }

    let mut years: Vec<i32> = db
        .slaughter_daily
        .iter()
        .filter_map(|d| d.date.get(0..4).and_then(|s| s.parse().ok()))
        .chain(db.slaughter_annual.iter().map(|s| s.year))
        .filter(|y| *y > 1900)
        .collect();
    years.sort_unstable();
    years.dedup();
    if !years.contains(&year) {
        years.push(year);
        years.sort_unstable();
    }
    if !years.contains(&cur_year) {
        years.push(cur_year);
        years.sort_unstable();
    }

    let mut opening = SlaughterTotals::default();
    opening.add(&db.slaughter_opening);
    opening.finish();

    SlaughterAnnualView {
        year,
        years,
        opening,
        summary: format!(
            "الذبح السنوي {}   |   خراف: {}   ماعز: {}   أبقار: {}",
            year,
            if totals.sheep_text.is_empty() { "0".into() } else { totals.sheep_text.clone() },
            if totals.goats_text.is_empty() { "0".into() } else { totals.goats_text.clone() },
            if totals.cows_text.is_empty() { "0".into() } else { totals.cows_text.clone() },
        ),
        rows,
        totals,
    }
}

fn parse_text(s: &str) -> f64 {
    s.replace(',', "").trim().parse().unwrap_or(0.0)
}
