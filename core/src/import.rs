// استيراد داتا برنامج matching (ملف JSON) مرة واحدة.
// بيتحفظ كل سطر في دفتر التاجر زي ما هو (بعد ما نقسم على 100 لأن matching بيخزّن بالقرش)،
// والشهور القديمة للذبح بتتحفظ كإجمالي شهري، واليوميات زي ما هي.
// بعد الاستيراد بنتحقق: عدد التجار، عدد صفوف الذبح اليومي، ومجموع المستحقات.

use serde::{Deserialize, Serialize};

use crate::model::*;

#[derive(Deserialize, Default)]
pub struct MRow {
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub qty: Option<f64>,
    #[serde(default)]
    pub cows: Option<f64>,
    #[serde(default)]
    pub goats: Option<f64>,
    #[serde(default)]
    pub sheep: Option<f64>,
    #[serde(default)]
    pub price: Option<f64>,
    #[serde(default)]
    pub total_override: Option<f64>,
    #[serde(default)]
    pub paid: Option<f64>,
}

#[derive(Deserialize, Default)]
pub struct MCustomer {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub in_summary: bool,
    #[serde(default)]
    pub rows: Vec<MRow>,
}

#[derive(Deserialize, Default)]
pub struct MItem {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub amount: Option<f64>,
}

#[derive(Deserialize, Default)]
pub struct MDay {
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub cows: Option<f64>,
    #[serde(default)]
    pub goats: Option<f64>,
    #[serde(default)]
    pub sheep: Option<f64>,
}

#[derive(Deserialize, Default)]
pub struct MMonth {
    #[serde(default)]
    pub month: u32,
    #[serde(default)]
    pub cows: Option<f64>,
    #[serde(default)]
    pub goats: Option<f64>,
    #[serde(default)]
    pub sheep: Option<f64>,
}

#[derive(Deserialize, Default)]
pub struct MOpening {
    #[serde(default)]
    pub cows: Option<f64>,
    #[serde(default)]
    pub goats: Option<f64>,
    #[serde(default)]
    pub sheep: Option<f64>,
}

#[derive(Deserialize, Default)]
pub struct MatchingFile {
    #[serde(default)]
    pub customers: Vec<MCustomer>,
    #[serde(default)]
    pub extras: Vec<MItem>,
    #[serde(default)]
    pub banks: Vec<MItem>,
    #[serde(default)]
    pub cash_in_hand: f64,
    #[serde(default)]
    pub program_bank: f64,
    #[serde(default)]
    pub program_cash: f64,
    #[serde(default)]
    pub daily: Vec<MDay>,
    #[serde(default)]
    pub annual: Vec<MMonth>,
    #[serde(default)]
    pub opening: Option<MOpening>,
}

#[derive(Serialize, Clone, Default)]
pub struct ImportReport {
    pub traders: usize,
    pub rows: usize,
    pub daily_rows: usize,
    pub annual_months: usize,
    pub dues: f64,
    pub dues_text: String,
    pub net: f64,
    pub net_text: String,
    pub ok: bool,
    pub message: String,
}

fn cents(v: Option<f64>) -> f64 {
    let x = v.unwrap_or(0.0);
    (x / 100.0 * 100.0).round() / 100.0
}

fn row_total(r: &MRow) -> f64 {
    if let Some(t) = r.total_override {
        if t.abs() > 0.0005 {
            return cents(Some(t));
        }
    }
    let q = r.qty.unwrap_or(0.0) + r.cows.unwrap_or(0.0) + r.goats.unwrap_or(0.0) + r.sheep.unwrap_or(0.0);
    cents(Some(q * r.price.unwrap_or(0.0)))
}

// المستحقات المتوقعة من الملف نفسه (نفس معادلة matching)
pub fn expected_dues(f: &MatchingFile) -> f64 {
    let mut dues = 0.0;
    for c in &f.customers {
        if !c.in_summary {
            continue;
        }
        let paid: f64 = c.rows.iter().map(|r| cents(r.paid)).sum();
        let total: f64 = c.rows.iter().map(row_total).sum();
        dues += paid - total;
    }
    dues += f.extras.iter().map(|e| cents(e.amount)).sum::<f64>();
    (dues * 100.0).round() / 100.0
}

pub fn parse(json: &str) -> Result<MatchingFile, String> {
    serde_json::from_str::<MatchingFile>(json).map_err(|e| format!("الملف مش مقروء: {}", e))
}

// يطبّق الداتا على قاعدة فاضية (أو يضيف عليها). بيرجّع تقرير مبدئي بدون تحقق.
pub fn apply(db: &mut Db, f: &MatchingFile) -> ImportReport {
    // حساب الموردين
    let acc_id = if let Some(a) = db.accounts.iter().find(|a| a.name.contains("مورد")) {
        a.id
    } else {
        let id = db.accounts.iter().map(|a| a.id).max().unwrap_or(0) + 1;
        db.next_account_id = db.next_account_id.max(id);
        db.accounts.push(Named {
            id,
            name: "الموردون".into(),
            service: false,
            last_price: None,
            subs: vec![],
            person: None,
            opening: 0.0,
        });
        id
    };

    let mut next_sub = db
        .accounts
        .iter()
        .flat_map(|a| a.subs.iter().map(|s| s.id))
        .max()
        .unwrap_or(0)
        + 1;

    let mut traders = 0;
    let mut rows = 0;
    for c in &f.customers {
        let name = c.name.trim().to_string();
        if name.is_empty() {
            continue;
        }
        let sub_id = {
            let acc = db.accounts.iter_mut().find(|a| a.id == acc_id).unwrap();
            if let Some(s) = acc.subs.iter().find(|s| s.name == name) {
                s.id
            } else {
                let id = next_sub;
                next_sub += 1;
                acc.subs.push(Named {
                    id,
                    name: name.clone(),
                    service: false,
                    last_price: None,
                    subs: vec![],
                    person: None,
                    opening: 0.0,
                });
                id
            }
        };
        traders += 1;
        if !c.in_summary && !db.recon.off.contains(&(acc_id, sub_id)) {
            db.recon.off.push((acc_id, sub_id));
        }
        for r in &c.rows {
            // سطور من غير تاريخ بتتحفظ زي ما هي (بتدخل في الرصيد زي matching)
            let date = r.date.clone().filter(|d| d.len() >= 10).unwrap_or_default();
            db.trader_rows.push(TraderRow {
                acc: acc_id,
                sub: sub_id,
                date,
                note: r.note.clone().unwrap_or_default(),
                qty: r.qty.unwrap_or(0.0),
                cows: r.cows.unwrap_or(0.0),
                goats: r.goats.unwrap_or(0.0),
                sheep: r.sheep.unwrap_or(0.0),
                price: cents(r.price),
                total: row_total(r),
                paid: cents(r.paid),
                imported: true,
            });
            rows += 1;
        }
    }
    db.trader_rows.sort_by(|a, b| a.date.cmp(&b.date));

    // البنود والبنوك والنقدية
    db.recon.extras = f
        .extras
        .iter()
        .map(|e| ReconItem { name: e.name.clone().unwrap_or_default(), amount: cents(e.amount) })
        .collect();
    db.recon.banks = f
        .banks
        .iter()
        .map(|b| ReconItem { name: b.name.clone().unwrap_or_default(), amount: cents(b.amount) })
        .collect();
    db.recon.cash = cents(Some(f.cash_in_hand));
    db.recon.prog_bank = cents(Some(f.program_bank));
    db.recon.prog_cash = cents(Some(f.program_cash));

    // الذبح
    if let Some(o) = &f.opening {
        db.slaughter_opening = SlaughterCount {
            cows: o.cows.unwrap_or(0.0),
            goats: o.goats.unwrap_or(0.0),
            sheep: o.sheep.unwrap_or(0.0),
        };
    }
    for d in &f.daily {
        if d.date.len() < 10 {
            continue;
        }
        db.slaughter_daily.push(SlaughterDay {
            date: d.date.clone(),
            cows: d.cows.unwrap_or(0.0),
            goats: d.goats.unwrap_or(0.0),
            sheep: d.sheep.unwrap_or(0.0),
        });
    }
    db.slaughter_daily.sort_by(|a, b| a.date.cmp(&b.date));
    db.slaughter_daily.dedup_by(|a, b| a.date == b.date);

    let year = db
        .slaughter_daily
        .iter()
        .filter_map(|d| d.date.get(0..4).and_then(|s| s.parse::<i32>().ok()))
        .min()
        .unwrap_or(2026);
    for m in &f.annual {
        db.slaughter_annual.push(SlaughterMonth {
            year,
            month: m.month,
            cows: m.cows.unwrap_or(0.0),
            goats: m.goats.unwrap_or(0.0),
            sheep: m.sheep.unwrap_or(0.0),
        });
    }

    let t = crate::recon::totals(db);
    ImportReport {
        traders,
        rows,
        daily_rows: db.slaughter_daily.len(),
        annual_months: db.slaughter_annual.len(),
        dues: t.dues,
        dues_text: crate::text::fmt_money(t.dues.abs()),
        net: t.net,
        net_text: crate::text::fmt_money(t.net.abs()),
        ok: false,
        message: String::new(),
    }
}

// يتحقق إن الأرقام بعد الاستيراد = أرقام matching بالقرش
pub fn verify(db: &Db, f: &MatchingFile, mut rep: ImportReport) -> ImportReport {
    let want = expected_dues(f);
    let got = crate::recon::totals(db).dues;
    let traders_want = f.customers.iter().filter(|c| !c.name.trim().is_empty()).count();
    let daily_want = {
        let mut dates: Vec<&str> = f.daily.iter().map(|d| d.date.as_str()).filter(|d| d.len() >= 10).collect();
        dates.sort_unstable();
        dates.dedup();
        dates.len()
    };
    let mut problems: Vec<String> = Vec::new();
    if rep.traders != traders_want {
        problems.push(format!("عدد التجار {} بدل {}", rep.traders, traders_want));
    }
    if rep.daily_rows != daily_want {
        problems.push(format!("صفوف الذبح اليومي {} بدل {}", rep.daily_rows, daily_want));
    }
    if (got - want).abs() > 0.005 {
        problems.push(format!(
            "المستحقات {} بدل {}",
            crate::text::fmt_money(got),
            crate::text::fmt_money(want)
        ));
    }
    rep.ok = problems.is_empty();
    rep.dues = got;
    rep.dues_text = crate::text::fmt_money(got.abs());
    let t = crate::recon::totals(db);
    rep.net = t.net;
    rep.net_text = crate::text::fmt_money(t.net.abs());
    rep.message = if rep.ok {
        format!(
            "الاستيراد مطابق: {} تاجر، {} سطر دفتر، {} صف ذبح يومي، {} شهر ذبح سنوي، والمستحقات {} بالقرش",
            rep.traders, rep.rows, rep.daily_rows, rep.annual_months, rep.dues_text
        )
    } else {
        problems.join(" — ")
    };
    rep
}
