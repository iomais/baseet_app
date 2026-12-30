// تاب الحسابات: أرصدة الحسابات الفرعية «له / عليه» وكشف حركة كل حساب.
// الرصيد = رصيد افتتاحي + الفواتير الآجلة + التحويلات (سداد / تحصيل).
// موجب = عليه (مدين لينا)، سالب = له (داين لينا). النقدي مش بيدخل في الرصيد لأنه مدفوع خلاص.

use chrono::NaiveDate;
use serde::Serialize;

use crate::lists::account_text;
use crate::model::*;
use crate::text::{fmt_date, fmt_money, parse_date, parse_num};

// نوع الشخص المعروض: مورد أو عميل (الاتنين مش مسموحين في الراديو، لكن الداتا القديمة ممكن يكون فيها الاتنين)
pub fn person_role(db: &Db, p: &Person) -> String {
    if p.supplier && !p.customer {
        return "supplier".into();
    }
    if p.customer && !p.supplier {
        return "customer".into();
    }
    if !p.supplier && !p.customer {
        // مش عميل ولا مورد (موظف، ممرض، أي طبيعة تانية) — بنسميه «حساب» في السندات
        return "other".into();
    }
    // مسجل الاتنين: بنختار من غير ما نغيّر الداتا — عميل لو حساباته عليها فواتير بيع بس
    let mut sale = false;
    let mut purchase = false;
    for a in &db.accounts {
        for s in &a.subs {
            if s.person != Some(p.id) {
                continue;
            }
            for inv in db.invoices.iter().filter(|i| i.saved) {
                if inv.account == Some(a.id) && inv.sub == Some(s.id) {
                    if inv.kind == 1 {
                        sale = true;
                    } else {
                        purchase = true;
                    }
                }
            }
        }
    }
    if sale && !purchase {
        "customer".into()
    } else {
        "supplier".into()
    }
}

pub fn sub_opening(db: &Db, acc: u32, sub: u32) -> f64 {
    db.accounts
        .iter()
        .find(|a| a.id == acc)
        .and_then(|a| {
            if sub == 0 {
                // الحساب الرئيسي اللي مالهوش فروع بيتحسب حساب واحد (sub = 0)
                Some(a.opening)
            } else {
                a.subs.iter().find(|s| s.id == sub).map(|s| s.opening)
            }
        })
        .unwrap_or(0.0)
}

// إجمالي المدين (عليه) والدائن (له) للحساب من الفواتير الآجلة والتحويلات
pub fn sub_totals(db: &Db, acc: u32, sub: u32) -> (f64, f64) {
    let mut debit = 0.0; // عليه
    let mut credit = 0.0; // له
    // sub = 0 يعني الحساب الرئيسي نفسه (اللي مالهوش فروع): فواتيره متسجلة بـ sub = None
    let want_sub = if sub == 0 { None } else { Some(sub) };
    for inv in db.invoices.iter().filter(|i| i.saved && i.credit) {
        if inv.account != Some(acc) || inv.sub != want_sub {
            continue;
        }
        let total: f64 = inv.lines.iter().map(|l| l.qty * l.price).sum();
        if inv.kind == 1 {
            debit += total;
        } else {
            credit += total;
        }
    }
    let ep = Ep::Per(acc, sub);
    for t in &db.person_tx {
        if t.to_ep() == ep {
            debit += t.amount; // دفعنا له
        }
        if t.from_ep() == ep {
            credit += t.amount; // دفع لنا
        }
    }
    (debit, credit)
}

pub fn sub_net(db: &Db, acc: u32, sub: u32) -> f64 {
    let (debit, credit) = sub_totals(db, acc, sub);
    debit - credit + sub_opening(db, acc, sub)
}

fn side_of(balance: f64) -> &'static str {
    if balance > 0.005 {
        "عليه"
    } else if balance < -0.005 {
        "له"
    } else {
        ""
    }
}

fn money(x: f64) -> String {
    if x.abs() < 0.005 {
        String::new()
    } else {
        fmt_money(x)
    }
}

// في كشف الحساب: الخلية الفاضية في «مدين» و«دائن» بتظهر 0 زي عمود الرصيد
fn money0(x: f64) -> String {
    if x.abs() < 0.005 {
        "0".to_string()
    } else {
        fmt_money(x)
    }
}

#[derive(Serialize, Clone)]
pub struct AccountRow {
    pub index: usize,
    pub acc: u32,
    pub sub: u32,
    pub text: String,
    pub account: String,
    pub sub_name: String,
    pub opening_text: String,
    pub debit_text: String,
    pub credit_text: String,
    pub balance: f64,
    pub balance_text: String,
    pub side: String,
}

#[derive(Serialize, Clone)]
pub struct AccountView {
    pub rows: Vec<AccountRow>,
    pub debit_text: String,
    pub credit_text: String,
    pub net: f64,
    pub net_text: String,
    pub net_side: String,
}

pub fn view(db: &Db) -> AccountView {
    let mut rows = Vec::new();
    let (mut debit, mut credit, mut net) = (0.0, 0.0, 0.0);
    let mut index = 0;
    for a in &db.accounts {
        // حساب رئيسي مالهوش فروع: مالهوش صف (مفيش تاجات)، بس رصيده لازم يدخل
        // الإجمالي زي ما كشفه بيعرضه — قبل كده كان بيختفي من صافي التبويب.
        if a.subs.is_empty() {
            let (d, c) = sub_totals(db, a.id, 0);
            debit += d;
            credit += c;
            net += d - c + a.opening;
        }
        for s in &a.subs {
            let (d, c) = sub_totals(db, a.id, s.id);
            let b = d - c + s.opening;
            debit += d;
            credit += c;
            net += b;
            rows.push(AccountRow {
                index,
                acc: a.id,
                sub: s.id,
                text: format!("{} / {}", a.name, s.name),
                account: a.name.clone(),
                sub_name: s.name.clone(),
                opening_text: money(s.opening),
                debit_text: money(d),
                credit_text: money(c),
                balance: b,
                balance_text: fmt_money(b.abs()),
                side: side_of(b).to_string(),
            });
            index += 1;
        }
    }
    AccountView {
        rows,
        debit_text: money(debit),
        credit_text: money(credit),
        net,
        net_text: fmt_money(net.abs()),
        net_side: side_of(net).to_string(),
    }
}

#[derive(Serialize, Clone)]
pub struct AccountStmtRow {
    pub serial: usize,
    pub date: String,
    pub movement: String,
    // هوية السطر: الحساب الرئيسي والفرعي (sub = 0 يعني الحساب الرئيسي نفسه)
    pub acc: u32,
    pub sub: u32,
    // عمود «الحساب» في الشاشة (فاضي لما الكشف يبقى على حساب واحد)
    pub account: String,
    // عمود «الخزينة»
    pub treasury: String,
    // عمود «الملاحظات»
    pub notes: String,
    pub debit: String,
    pub credit: String,
    pub balance: String,
    pub neg: bool,
    pub inv: i32,
    pub tx: i32,
}

#[derive(Serialize, Clone)]
pub struct AccountStmt {
    pub title: String,
    pub from: String,
    pub to: String,
    pub opening_text: String,
    pub rows: Vec<AccountStmtRow>,
    pub balance: f64,
    pub balance_text: String,
    pub side: String,
    // مجاميع الحركة داخل الفترة المختارة بس (الفواتير النقدية المتوازنة داخلة فيهم)
    pub debit_total: f64,
    pub debit_total_text: String,
    pub credit_total: f64,
    pub credit_total_text: String,
    // أكتر من حساب في الكشف؟ (وضع «كل الحسابات» أو حساب رئيسي مع فروعه)
    pub multi: bool,
}

struct Ev {
    date: NaiveDate,
    order: u8,
    no: u32,
    movement: String,
    acc: u32,
    sub: u32,
    account: String,
    treasury: String,
    notes: String,
    debit: f64,
    credit: f64,
    inv: i32,
    tx: i32,
}

fn counterpart_text(db: &Db, ep: Ep) -> String {
    match ep {
        Ep::Tr(t) => format!(
            "خزينة {}",
            db.treasuries
                .iter()
                .find(|x| x.id == t)
                .map(|x| x.name.clone())
                .unwrap_or_default()
        ),
        Ep::Per(a, s) => account_text(&db.accounts, Some(a), Some(s)),
    }
}

fn treasury_label(db: &Db, id: Option<u32>) -> String {
    crate::lists::name_of(&db.treasuries, id)
}

// رصيد افتتاحي للحساب الرئيسي نفسه (sub = 0)
fn root_opening(db: &Db, acc: u32) -> f64 {
    db.accounts
        .iter()
        .find(|a| a.id == acc)
        .map(|a| a.opening)
        .unwrap_or(0.0)
}

pub fn account_statement(db: &Db, acc: u32, sub: u32, from: &str, to: &str) -> Result<AccountStmt, String> {
    let f = parse_date(from).ok_or("تاريخ البداية غير صحيح")?;
    let t = parse_date(to).ok_or("تاريخ النهاية غير صحيح")?;
    // acc = 0 و sub = 0 معناها كشف كل الحسابات مع بعض (الافتراضي لما تفتح الشاشة)
    let all = acc == 0 && sub == 0;
    // (حساب رئيسي، حساب فرعي) و sub = 0 معناها الحساب الرئيسي نفسه
    let mut targets: Vec<(u32, u32)> = Vec::new();
    if all {
        for a in &db.accounts {
            targets.push((a.id, 0));
            for s in &a.subs {
                targets.push((a.id, s.id));
            }
        }
    } else if sub == 0 {
        // حساب رئيسي مختار: بيظهر هو نفسه + كل فروعه
        if let Some(a) = db.accounts.iter().find(|a| a.id == acc) {
            targets.push((a.id, 0));
            for s in &a.subs {
                targets.push((a.id, s.id));
            }
        }
    } else {
        // حساب فرعي واحد
        targets.push((acc, sub));
    }
    let multi = targets.len() > 1;
    let mut evs: Vec<Ev> = Vec::new();

    for (ta, ts) in &targets {
        let ep = Ep::Per(*ta, *ts);
        let who = account_text(&db.accounts, Some(*ta), if *ts == 0 { None } else { Some(*ts) });

        for (pos, inv) in db.invoices.iter().enumerate() {
            if !inv.saved {
                continue;
            }
            if inv.account != Some(*ta) {
                continue;
            }
            let want_sub = if *ts == 0 { None } else { Some(*ts) };
            if inv.sub != want_sub {
                continue;
            }
            let Some(d) = parse_date(&inv.date) else { continue };
            let total: f64 = inv.lines.iter().map(|l| l.qty * l.price).sum();
            let sale = inv.kind == 1;
            let kind = if sale { "بيع" } else { "شراء" };
            // البيان في شاشة الحسابات: «فاتورة شراء رقم X» بس — من غير اسم حساب
            // ومن غير «نقدي/آجل». الفاتورة النقدية بتظهر كسطر متوازن (مدين = دائن).
            let (debit, credit) = if inv.credit {
                if sale {
                    (total, 0.0)
                } else {
                    (0.0, total)
                }
            } else {
                (total, total)
            };
            let mut movement = format!("فاتورة {} رقم {}", kind, inv.no);
            // لو السند اتخصّص على الفاتورة، بنكتب السداد جنب سطر الفاتورة
            let settle = crate::treasury::settlement_text(db, inv.kind, inv.no);
            if !settle.is_empty() {
                movement = format!("{} — {}", movement, settle);
            }
            evs.push(Ev {
                date: d,
                order: if sale { 1 } else { 2 },
                no: inv.no,
                movement,
                acc: *ta,
                sub: *ts,
                account: who.clone(),
                treasury: treasury_label(db, inv.treasury),
                notes: inv.notes.clone(),
                debit,
                credit,
                inv: pos as i32,
                tx: -1,
            });
        }

        // السند بيتسجّل على حساب فرعي، والحساب الرئيسي اللي مالهوش فروع بيتعامل كحساب
        // واحد زي الفرع — فسنداته بتظهر في كشفه وتغيّر رصيده. اللي له فروع مابياخدش
        // سند على نفسه (ep_check بيرفضه)، فمفيش سندات بتتخصّص على الرئيسي هنا.
        if *ts == 0 && db.accounts.iter().any(|a| a.id == *ta && !a.subs.is_empty()) {
            continue;
        }

        for tx in &db.person_tx {
            let Some(d) = parse_date(&tx.date) else { continue };
            let (fe, te) = (tx.from_ep(), tx.to_ep());
            let voucher = crate::treasury::voucher_label(tx);
            if te == ep {
                evs.push(Ev {
                    date: d,
                    order: 3,
                    no: tx.no,
                    movement: match &voucher {
                        Some(v) => format!("{} — من {}", v, counterpart_text(db, fe)),
                        None => format!("سداد للحساب — من {}", counterpart_text(db, fe)),
                    },
                    acc: *ta,
                    sub: *ts,
                    account: who.clone(),
                    treasury: match fe {
                        Ep::Tr(x) => treasury_label(db, Some(x)),
                        Ep::Per(_, _) => String::new(),
                    },
                    notes: tx.notes.clone(),
                    debit: tx.amount,
                    credit: 0.0,
                    inv: -1,
                    tx: tx.no as i32,
                });
            }
            if fe == ep {
                evs.push(Ev {
                    date: d,
                    order: 3,
                    no: tx.no,
                    movement: match &voucher {
                        Some(v) => format!("{} — إلى {}", v, counterpart_text(db, te)),
                        None => format!("تحصيل من الحساب — إلى {}", counterpart_text(db, te)),
                    },
                    acc: *ta,
                    sub: *ts,
                    account: who.clone(),
                    treasury: match te {
                        Ep::Tr(x) => treasury_label(db, Some(x)),
                        Ep::Per(_, _) => String::new(),
                    },
                    notes: tx.notes.clone(),
                    debit: 0.0,
                    credit: tx.amount,
                    inv: -1,
                    tx: tx.no as i32,
                });
            }
        }
    }

    evs.sort_by(|a, b| {
        a.date
            .cmp(&b.date)
            .then(a.order.cmp(&b.order))
            .then(a.no.cmp(&b.no))
    });

    let opening: f64 = targets
        .iter()
        .map(|(a, s)| if *s == 0 { root_opening(db, *a) } else { sub_opening(db, *a, *s) })
        .sum();
    let before: f64 = evs
        .iter()
        .filter(|e| e.date < f)
        .map(|e| e.debit - e.credit)
        .sum();
    let mut balance = opening + before;

    let mut rows = vec![AccountStmtRow {
        serial: 0,
        date: fmt_date(&f.to_string()),
        movement: "رصيد افتتاحي".to_string(),
        acc: 0,
        sub: 0,
        account: String::new(),
        treasury: String::new(),
        notes: String::new(),
        debit: if balance > 0.005 { fmt_money(balance) } else { "0".to_string() },
        credit: if balance < -0.005 { fmt_money(-balance) } else { "0".to_string() },
        balance: fmt_money(balance.abs()),
        neg: balance < -0.005,
        inv: -1,
        tx: -1,
    }];

    let mut serial = 1;
    let (mut sum_debit, mut sum_credit) = (0.0, 0.0);
    for e in evs.iter().filter(|e| e.date >= f && e.date <= t) {
        balance += e.debit - e.credit;
        sum_debit += e.debit;
        sum_credit += e.credit;
        rows.push(AccountStmtRow {
            serial,
            date: fmt_date(&e.date.to_string()),
            movement: e.movement.clone(),
            acc: e.acc,
            sub: e.sub,
            account: if multi { e.account.clone() } else { String::new() },
            treasury: e.treasury.clone(),
            notes: e.notes.clone(),
            debit: money0(e.debit),
            credit: money0(e.credit),
            balance: fmt_money(balance.abs()),
            neg: balance < -0.005,
            inv: e.inv,
            tx: e.tx,
        });
        serial += 1;
    }

    let title = if all {
        "كل الحسابات".to_string()
    } else if sub == 0 {
        account_text(&db.accounts, Some(acc), None)
    } else {
        account_text(&db.accounts, Some(acc), Some(sub))
    };

    Ok(AccountStmt {
        title,
        from: f.to_string(),
        to: t.to_string(),
        opening_text: fmt_money(opening),
        rows,
        balance,
        balance_text: fmt_money(balance.abs()),
        side: side_of(balance).to_string(),
        debit_total: sum_debit,
        debit_total_text: fmt_money(sum_debit.abs()),
        credit_total: sum_credit,
        credit_total_text: fmt_money(sum_credit.abs()),
        multi,
    })
}

// ضبط الرصيد الافتتاحي لحساب فرعي (فاضي = صفر)
pub fn set_opening(db: &mut Db, acc: u32, sub: u32, text: &str) -> Result<(), String> {
    let t = text.trim();
    let value = if t.is_empty() {
        0.0
    } else {
        parse_num(t).ok_or("الرصيد الافتتاحي غير صحيح")?
    };
    let a = db
        .accounts
        .iter_mut()
        .find(|x| x.id == acc)
        .ok_or("الحساب غير موجود")?;
    let s = a
        .subs
        .iter_mut()
        .find(|x| x.id == sub)
        .ok_or("الحساب الفرعي غير موجود")?;
    s.opening = value;
    Ok(())
}
