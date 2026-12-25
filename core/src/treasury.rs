// كشف الخزينة: حركة الفواتير والإضافات والتحويلات، والأرصدة.
// مشترك بين الواجهتين؛ مفيش أي حاجة للواجهة هنا.

use chrono::NaiveDate;
use serde::Serialize;

use crate::invoice::default_treasury;
use crate::lists::{account_text, name_of};
use crate::model::*;
use crate::text::{fmt_date, fmt_money, fmt_qty, parse_date, parse_num};

// صف في كشف الخزينة (أرقام خام)
#[derive(Clone)]
pub struct Stmt {
    pub serial: usize,
    pub movement: String,
    pub date: String,
    pub income: Option<f64>,
    pub outgo: Option<f64>,
    pub balance: Option<f64>,
    pub account: String,
    pub notes: String,
    pub inv: i32,
    pub tx: i32,
}

// نفس الصف بعد التنسيق للعرض (نصوص جاهزة)
#[derive(Serialize, Clone)]
pub struct StmtRow {
    pub serial: usize,
    pub movement: String,
    pub date: String,
    pub income: String,
    pub outgo: String,
    pub balance: String,
    pub account: String,
    pub notes: String,
    pub inv: i32,
    pub tx: i32,
}

pub fn bank_treasury(db: &Db) -> Option<u32> {
    db
        .treasuries
        .iter()
        .find(|t| BANK_NAMES.iter().any(|n| *n == t.name.trim()))
        .map(|t| t.id)
}

// خزينة البنك بأي اسم معروف: «خزينة البنك» أو «البنك»، وإلا أي خزينة اسمها فيه «بنك».
// بنستخدمها في اتجاه التحويل الافتراضي وفي اسم الحركة (سحب / إيداع) بنفس القاعدة.
pub fn bank_like(db: &Db) -> Option<u32> {
    if let Some(id) = bank_treasury(db) {
        return Some(id);
    }
    db.treasuries
        .iter()
        .find(|t| t.name.contains("بنك"))
        .map(|t| t.id)
}

// درج النقدية: «درج النقدية» بالظبط، وإلا أي خزينة اسمها فيه «درج» أو «نقدية»
pub fn drawer_like(db: &Db) -> Option<u32> {
    if let Some(id) = crate::invoice::default_treasury(db) {
        return Some(id);
    }
    db.treasuries
        .iter()
        .find(|t| t.name.contains("درج") || t.name.contains("نقدية"))
        .map(|t| t.id)
}

// اسم الحركة في التحويل بين خزينتين بيختلف بين الطرفين:
//   • الطرف اللي الفلوس بتخرج منه = «تحويل» دايمًا
//   • الطرف اللي الفلوس بتدخله: بنك → درج النقدية = «سحب»،
//     درج النقدية → بنك = «إيداع»، وأي اتجاه تاني = «تحويل»
pub fn transfer_out_label(_db: &Db, _from: u32, _to: u32) -> &'static str {
    "تحويل"
}

pub fn transfer_in_label(db: &Db, from: u32, to: u32) -> &'static str {
    let bank = bank_like(db);
    let drawer = drawer_like(db);
    if bank == Some(from) && drawer == Some(to) {
        "سحب"
    } else if drawer == Some(from) && bank == Some(to) {
        "إيداع"
    } else {
        "تحويل"
    }
}

pub fn ep_text(db: &Db, ep: Option<Ep>) -> String {
    match ep {
        Some(Ep::Tr(t)) => name_of(&db.treasuries, Some(t)),
        Some(Ep::Per(a, s)) => account_text(&db.accounts, Some(a), Some(s)),
        None => String::new(),
    }
}

pub fn statement_data(db: &Db, tid: u32, from: NaiveDate, to: NaiveDate) -> Vec<Stmt> {
    let all = tid == ALL_TR;
    struct Ev {
        date: NaiveDate,
        kind: u8, // 0 حركة خزينة، 1 فاتورة
        no: u32,
        movement: String,
        income: Option<f64>,
        outgo: Option<f64>,
        delta: f64,
        account: String,
        notes: String,
        inv: i32,
        tx: i32,
    }
    let mut evs: Vec<Ev> = Vec::new();

    for (pos, inv) in db.invoices.iter().enumerate() {
        // الفاتورة الآجلة مالهاش حركة نقدية، فمش بتظهر في كشف الخزينة
        if inv.credit {
            continue;
        }
        if !(inv.saved && (all || inv.treasury == Some(tid))) {
            continue;
        }
        let Some(d) = parse_date(&inv.date) else { continue };
        let t: f64 = inv.lines.iter().map(|l| l.qty * l.price).sum();
        let sale = inv.kind == 1;
        evs.push(Ev {
            date: d,
            kind: 1 + inv.kind,
            no: inv.no,
            // أسماء مختصرة في عمود الحركة: شراء / بيع (رقم الفاتورة والخزينة مش في الخلية)
            movement: if sale { "بيع".to_string() } else { "شراء".to_string() },
            income: if sale { Some(t) } else { None },
            outgo: if sale { None } else { Some(t) },
            delta: if sale { -PURCHASE_SIGN * t } else { PURCHASE_SIGN * t },
            account: account_text(&db.accounts, inv.account, inv.sub),
            notes: inv.notes.clone(),
            inv: pos as i32,
            tx: -1,
        });
    }

    for tx in &db.transactions {
        let Some(d) = parse_date(&tx.date) else { continue };
        let txno = tx.no as i32;
        if all {
            match tx.from {
                None => evs.push(Ev {
                    date: d,
                    kind: 0,
                    no: tx.no,
                    movement: "إضافة".to_string(),
                    income: Some(tx.amount),
                    outgo: None,
                    delta: tx.amount,
                    account: String::new(),
                    notes: tx.notes.clone(),
                    inv: -1,
                    tx: txno,
                }),
                // التحويل بين الخزائن بيظهر في سطرين منفصلين: منصرف من المصدر، ووارد إلى الهدف
                Some(f) => {
                    let out_label = transfer_out_label(db, f, tx.to).to_string();
                    let in_label = transfer_in_label(db, f, tx.to).to_string();
                    evs.push(Ev {
                        date: d,
                        kind: 0,
                        no: tx.no,
                        movement: out_label,
                        income: None,
                        outgo: Some(tx.amount),
                        delta: -tx.amount,
                        account: String::new(),
                        notes: tx.notes.clone(),
                        inv: -1,
                        tx: txno,
                    });
                    evs.push(Ev {
                        date: d,
                        kind: 0,
                        no: tx.no,
                        movement: in_label,
                        income: Some(tx.amount),
                        outgo: None,
                        delta: tx.amount,
                        account: String::new(),
                        notes: tx.notes.clone(),
                        inv: -1,
                        tx: txno,
                    });
                }
            }
        } else if tx.to == tid {
            let movement = match tx.from {
                None => "إضافة".to_string(),
                Some(f) => transfer_in_label(db, f, tid).to_string(),
            };
            evs.push(Ev {
                date: d,
                kind: 0,
                no: tx.no,
                movement,
                income: Some(tx.amount),
                outgo: None,
                delta: tx.amount,
                account: String::new(),
                notes: tx.notes.clone(),
                inv: -1,
                tx: txno,
            });
        } else if tx.from == Some(tid) {
            evs.push(Ev {
                date: d,
                kind: 0,
                no: tx.no,
                movement: transfer_out_label(db, tid, tx.to).to_string(),
                income: None,
                outgo: Some(tx.amount),
                delta: -tx.amount,
                account: String::new(),
                notes: tx.notes.clone(),
                inv: -1,
                tx: txno,
            });
        }
    }
    // تحويلات شخص ← شخص تظهر بطرفيها في "الكل" (وصافي الطرفين صفر)،
    // وتظهر في كشف "درج النقدية" أو "أخرى" حسب وجود الدرج.
    // تحويلات خزينة ↔ شخص: يظهر طرف الخزينة في كشف الخزينة و"الكل"،
    // أما طرف الشخص فيظهر في "أخرى" فقط حتى لا يتكرر المبلغ في "الكل".
    let drawer = default_treasury(db);
    for t in &db.person_tx {
        let Some(d) = parse_date(&t.date) else { continue };
        let (fe, te) = (t.from_ep(), t.to_ep());
        let per_to_per = matches!((fe, te), (Ep::Per(..), Ep::Per(..)));
        // أسماء مختصرة في كشف الخزينة: سند قبض = «قبض»، سند صرف = «صرف»، والباقي «تحويل».
        // (كشف الحساب بيفضل بيكتب «سند قبض رقم 3» لأنه محتاج المصدر والرقم.)
        let vlabel: Option<&'static str> = match t.vkind {
            1 => Some("قبض"),
            2 => Some("صرف"),
            _ => None,
        };
        for (ep, out) in [(fe, true), (te, false)] {
            let counterpart = if out { te } else { fe };
            let cp_text = ep_text(db, Some(counterpart));
            let (show, movement, account) = match ep {
                Ep::Tr(x) => {
                    let mv = match vlabel {
                        Some(v) => v.to_string(),
                        None => "سحب".to_string(),
                    };
                    let acc = if matches!(counterpart, Ep::Per(..)) { cp_text.clone() } else { String::new() };
                    (all || tid == x, mv, acc)
                }
                Ep::Per(..) => {
                    let name = ep_text(db, Some(ep));
                    let mv = match vlabel {
                        Some(v) => v.to_string(),
                        None => "سحب".to_string(),
                    };
                    let on_this = if per_to_per {
                        match drawer {
                            Some(dw) => tid == dw,
                            None => tid == OTHER_TR,
                        }
                    } else {
                        tid == OTHER_TR
                    };
                    ((all && per_to_per) || on_this, mv, name)
                }
            };
            if !show {
                continue;
            }
            evs.push(Ev {
                date: d,
                kind: 0,
                no: t.no,
                movement,
                income: if out { None } else { Some(t.amount) },
                outgo: if out { Some(t.amount) } else { None },
                delta: if out { -t.amount } else { t.amount },
                account,
                notes: t.notes.clone(),
                inv: -1,
                tx: t.no as i32,
            });
        }
    }
    evs.sort_by_key(|e| (e.date, e.kind, e.no));

    // الرصيد الختامي لليوم اللي قبل تاريخ البداية
    // رصيد الخزينة الافتتاحي (اللي جاي من matching أو اللي المستخدم ظبطه) + حركات قبل الفترة
    let base: f64 = if tid == ALL_TR {
        db.treasuries.iter().map(|t| t.opening).sum()
    } else {
        db.treasuries.iter().find(|t| t.id == tid).map(|t| t.opening).unwrap_or(0.0)
    };
    let before: f64 = evs.iter().filter(|e| e.date < from).map(|e| e.delta).sum();
    let opening: f64 = base + before;
    let prev_day = from.pred_opt().unwrap_or(from);

    // تاريخ سطر «رصيد سابق»: يوم تسجيل الرصيد الافتتاحي (يوم استيراد matching) لو موجود،
    // وإلا اليوم اللي قبل بداية الكشف زي الأول
    let opening_day = db
        .opening_date
        .clone()
        .filter(|d| !d.trim().is_empty())
        .unwrap_or_else(|| prev_day.format("%Y-%m-%d").to_string());

    let mut rows = vec![Stmt {
        serial: 1,
        movement: "رصيد سابق".to_string(),
        date: opening_day,
        // الرصيد السابق بيتعرض كرصيد افتتاحي بس: مش وارد ولا منصرف
        income: None,
        outgo: None,
        balance: Some(opening),
        account: String::new(),
        notes: String::new(),
        inv: -1,
        tx: -1,
    }];

    let mut balance = opening;
    for e in evs.into_iter().filter(|e| e.date >= from && e.date <= to) {
        balance += e.delta;
        rows.push(Stmt {
            serial: rows.len() + 1,
            movement: e.movement,
            date: e.date.format("%Y-%m-%d").to_string(),
            income: e.income,
            outgo: e.outgo,
            balance: Some(balance),
            account: e.account,
            notes: e.notes,
            inv: e.inv,
            tx: e.tx,
        });
    }
    rows
}

pub fn statement(db: &Db, tid: u32, from: NaiveDate, to: NaiveDate) -> (Vec<StmtRow>, String) {
    let rows = statement_data(db, tid, from, to);
    let balance = rows.last().and_then(|r| r.balance).unwrap_or(0.0);
    let summary = format!(
        "عدد الحركات: {}   |   الرصيد الختامي: {}",
        rows.len() - 1,
        fmt_money(balance)
    );
    (stmt_rows(&rows), summary)
}

pub fn item_statement(db: &Db, uid: u32, from: NaiveDate, to: NaiveDate) -> (Vec<Stmt>, String) {
    let name = name_of(&db.items, Some(uid));
    let mut list: Vec<(NaiveDate, usize)> = db
        .invoices
        .iter()
        .enumerate()
        .filter(|(_, i)| i.saved && i.lines.iter().any(|l| l.item == uid))
        .filter_map(|(p, i)| parse_date(&i.date).map(|d| (d, p)))
        .filter(|(d, _)| *d >= from && *d <= to)
        .collect();
    list.sort_by_key(|&(d, p)| (d, db.invoices[p].kind, db.invoices[p].no));

    let mut total_qty = 0.0;
    let rows: Vec<Stmt> = list
        .iter()
        .enumerate()
        .map(|(k, &(d, p))| {
            let inv = &db.invoices[p];
            let total: f64 = inv.lines.iter().map(|l| l.qty * l.price).sum();
            let mine: Vec<&Line> = inv.lines.iter().filter(|l| l.item == uid).collect();
            let sale = inv.kind == 1;
            let q: f64 = mine.iter().map(|l| l.qty).sum();
            total_qty += if sale { -q } else { q };
            let parts: Vec<String> = mine
                .iter()
                .map(|l| format!("{} × {}", fmt_qty(l.qty), fmt_money(l.price)))
                .collect();
            let mut notes = format!("الكمية × السعر: {}", parts.join(" ، "));
            if !inv.notes.trim().is_empty() {
                notes.push_str(" | ");
                notes.push_str(inv.notes.trim());
            }
            Stmt {
                serial: k + 1,
                movement: format!("{} رقم {}", if sale { "فاتورة بيع" } else { "فاتورة شراء" }, inv.no),
                date: d.format("%Y-%m-%d").to_string(),
                income: if sale { Some(total) } else { None },
                outgo: if sale { None } else { Some(total) },
                balance: None,
                account: account_text(&db.accounts, inv.account, inv.sub),
                notes,
                inv: p as i32,
                tx: -1,
            }
        })
        .collect();
    let summary = format!(
        "الصنف: {}   |   عدد الفواتير: {}   |   صافي الكمية (شراء − بيع): {}",
        name,
        rows.len(),
        fmt_qty(total_qty)
    );
    (rows, summary)
}

pub fn stmt_rows(rows: &[Stmt]) -> Vec<StmtRow> {
    rows.iter()
        .map(|r| StmtRow {
            serial: r.serial,
            movement: r.movement.clone(),
            date: fmt_date(&r.date),
            income: r.income.map_or(String::new(), fmt_money),
            outgo: r.outgo.map_or(String::new(), fmt_money),
            balance: r.balance.map_or(String::new(), fmt_money),
            account: r.account.clone(),
            notes: r.notes.clone(),
            inv: r.inv,
            tx: r.tx,
        })
        .collect()
}

// ====================== الحركات: إضافة / تحويل / حذف ======================

// رقم فريد بين حركات الخزينة وتحويلات الأشخاص
pub fn next_tx_no(db: &Db) -> u32 {
    let a = db.transactions.iter().map(|t| t.no).max().unwrap_or(0);
    let b = db.person_tx.iter().map(|t| t.no).max().unwrap_or(0);
    a.max(b) + 1
}

// الطرف صالح؟ الخزينة موجودة، أو الحساب الفرعي موجود داخل حسابه الرئيسي
pub fn ep_check(db: &Db, ep: Ep) -> Result<(), String> {
    match ep {
        Ep::Tr(t) => {
            if db.treasuries.iter().any(|x| x.id == t) {
                Ok(())
            } else {
                Err("الخزينة غير موجودة".into())
            }
        }
        Ep::Per(a, s) => {
            // s = 0 معناها الحساب الرئيسي نفسه (اللي مالهوش فروع) — زي تبويب الحسابات
            let ok = match db.accounts.iter().find(|x| x.id == a) {
                Some(x) if s == 0 => x.subs.is_empty(),
                Some(x) => x.subs.iter().any(|y| y.id == s),
                None => false,
            };
            if ok {
                Ok(())
            } else {
                Err("الحساب المختار غير موجود".into())
            }
        }
    }
}

// مفتاح نصي للطرف (للربط بين الواجهة والمنطق): "tr:20" أو "acc:10:1"
pub fn ep_key(ep: Ep) -> String {
    match ep {
        Ep::Tr(t) => format!("tr:{}", t),
        Ep::Per(a, s) => format!("acc:{}:{}", a, s),
    }
}

pub fn ep_parse(key: &str) -> Option<Ep> {
    let mut it = key.split(':');
    match it.next()? {
        "tr" => it.next()?.parse().ok().map(Ep::Tr),
        "acc" => {
            let a = it.next()?.parse().ok()?;
            let s = it.next()?.parse().ok()?;
            Some(Ep::Per(a, s))
        }
        _ => None,
    }
}

#[derive(Serialize, Clone)]
pub struct EpOption {
    pub key: String,
    pub text: String,
}

// كل الأطراف اللي ينفع تتحوّل منها/إليها: الخزائن ثم الحسابات الفرعية
pub fn ep_options(db: &Db) -> Vec<EpOption> {
    let mut out = Vec::new();
    for t in &db.treasuries {
        out.push(EpOption {
            key: ep_key(Ep::Tr(t.id)),
            text: format!("خزينة: {}", t.name),
        });
    }
    for a in &db.accounts {
        for s in &a.subs {
            out.push(EpOption {
                key: ep_key(Ep::Per(a.id, s.id)),
                text: format!("{} / {}", a.name, s.name),
            });
        }
    }
    out
}

// تفاصيل حركة (للتعديل)
#[derive(Serialize, Clone)]
pub struct TxDto {
    pub no: u32,
    pub kind: String, // add أو transfer
    pub date: String,
    pub amount: f64,
    pub amount_text: String,
    pub notes: String,
    pub from_key: String,
    pub to_key: String,
    pub from_text: String,
    pub to_text: String,
}

pub fn tx_detail(db: &Db, no: u32) -> Option<TxDto> {
    if let Some(t) = db.person_tx.iter().find(|t| t.no == no) {
        let fe = t.from_ep();
        let te = t.to_ep();
        return Some(TxDto {
            no,
            kind: match t.vkind {
                1 => "receipt".to_string(),
                2 => "payment".to_string(),
                _ => "transfer".to_string(),
            },
            date: t.date.clone(),
            amount: t.amount,
            amount_text: fmt_money(t.amount),
            notes: t.notes.clone(),
            from_key: ep_key(fe),
            to_key: ep_key(te),
            from_text: ep_text(db, Some(fe)),
            to_text: ep_text(db, Some(te)),
        });
    }
    let t = db.transactions.iter().find(|t| t.no == no)?;
    let is_add = t.from.is_none();
    let fe = t.from.map(Ep::Tr);
    let te = Ep::Tr(t.to);
    Some(TxDto {
        no,
        kind: if is_add { "add".into() } else { "transfer".into() },
        date: t.date.clone(),
        amount: t.amount,
        amount_text: fmt_money(t.amount),
        notes: t.notes.clone(),
        from_key: fe.map(ep_key).unwrap_or_default(),
        to_key: ep_key(te),
        from_text: ep_text(db, fe),
        to_text: ep_text(db, Some(te)),
    })
}

// إضافة رأس مال على الخزينة المختارة (أو تعديل حركة إضافة موجودة)
pub fn save_add(
    db: &mut Db,
    cur: Option<u32>,
    target: Ep,
    date: &str,
    amount: &str,
    notes: &str,
) -> Result<String, String> {
    let Ep::Tr(tid) = target else {
        return Err("اختر الخزينة اللي المبلغ هيتضاف عليها".into());
    };
    ep_check(db, target)?;
    let d = parse_date(date).ok_or("التاريخ غير صحيح (مثال: 2026-11-12)")?;
    let amt = parse_num(amount)
        .filter(|a| *a > 0.0)
        .ok_or("اكتب مبلغًا صحيحًا أكبر من صفر")?;
    if let Some(no) = cur {
        if let Some(t) = db.transactions.iter_mut().find(|t| t.no == no) {
            t.date = d.format("%Y-%m-%d").to_string();
            t.amount = amt;
            t.to = tid;
            t.notes = notes.trim().to_string();
            return Ok("تم تحديث الحركة".to_string());
        }
    }
    let no = next_tx_no(db);
    db.transactions.push(TreasuryTx {
        no,
        date: d.format("%Y-%m-%d").to_string(),
        from: None,
        to: tid,
        amount: amt,
        notes: notes.trim().to_string(),
    });
    Ok(format!(
        "تمت إضافة {} إلى {}",
        fmt_money(amt),
        name_of(&db.treasuries, Some(tid))
    ))
}

// تحويل بين خزينة وحساب فرعي (أو تعديل تحويل موجود بنفس رقمه)
pub fn save_transfer(
    db: &mut Db,
    cur: Option<u32>,
    from: Ep,
    to: Ep,
    date: &str,
    amount: &str,
    notes: &str,
) -> Result<String, String> {
    if from == to {
        return Err("الجهتان متطابقتان، اختر جهتين مختلفتين".into());
    }
    ep_check(db, from)?;
    ep_check(db, to)?;
    let d = parse_date(date).ok_or("التاريخ غير صحيح (مثال: 2026-11-12)")?;
    let amt = parse_num(amount)
        .filter(|a| *a > 0.0)
        .ok_or("اكتب مبلغًا صحيحًا أكبر من صفر")?;
    let ds = d.format("%Y-%m-%d").to_string();
    let notes = notes.trim().to_string();
    // التعديل: نشيل الحركة القديمة (ممكن تكون في الجدول التاني لو نوع الأطراف اتغيّر) ونحفظها بنفس رقمها
    let no = match cur {
        Some(n) => {
            db.transactions.retain(|t| t.no != n);
            db.person_tx.retain(|t| t.no != n);
            n
        }
        None => next_tx_no(db),
    };
    match (from, to) {
        (Ep::Tr(f), Ep::Tr(t)) => db.transactions.push(TreasuryTx {
            no,
            date: ds,
            from: Some(f),
            to: t,
            amount: amt,
            notes,
        }),
        _ => {
            let (fa, fs, ftr) = match from {
                Ep::Tr(t) => (0, 0, Some(t)),
                Ep::Per(a, s) => (a, s, None),
            };
            let (ta, ts, ttr) = match to {
                Ep::Tr(t) => (0, 0, Some(t)),
                Ep::Per(a, s) => (a, s, None),
            };
            db.person_tx.push(PersonTx {
                no,
                date: ds,
                from_acc: fa,
                from_sub: fs,
                to_acc: ta,
                to_sub: ts,
                from_tr: ftr,
                to_tr: ttr,
                amount: amt,
                notes,
                vkind: 0,
                vno: 0,
                allocs: Vec::new(),
            });
        }
    }
    Ok(if cur.is_some() {
        "تم تحديث الحركة".to_string()
    } else {
        format!(
            "تم تحويل {} من {} إلى {}",
            fmt_money(amt),
            ep_text(db, Some(from)),
            ep_text(db, Some(to))
        )
    })
}

// حذف حركة (إضافة أو تحويل) برقمها
pub fn delete_tx(db: &mut Db, no: u32) -> Result<(), String> {
    let existed = db.transactions.iter().any(|t| t.no == no) || db.person_tx.iter().any(|t| t.no == no);
    if !existed {
        return Err("الحركة غير موجودة".into());
    }
    db.transactions.retain(|t| t.no != no);
    db.person_tx.retain(|t| t.no != no);
    Ok(())
}


// ====================== سندات القبض والصرف ======================
// السند حركة بين الخزينة وحساب فرعي:
// سند قبض = فلوس داخلة الخزينة من الحساب (العميل بيدفع)، وسند صرف = فلوس خارجة من الخزينة للحساب.

// اسم السند للعرض: «سند قبض رقم 3» أو «سند صرف رقم 5». التحويل العادي = None
pub fn voucher_label(t: &PersonTx) -> Option<String> {
    match t.vkind {
        1 => Some(format!("سند قبض رقم {}", t.vno)),
        2 => Some(format!("سند صرف رقم {}", t.vno)),
        _ => None,
    }
}

pub fn voucher_kind_text(vkind: u8) -> &'static str {
    match vkind {
        1 => "قبض",
        2 => "صرف",
        _ => "حركة",
    }
}

// رقم السند الجاي (كل نوع له ترقيم مستقل)
pub fn next_voucher_no(db: &Db, vkind: u8) -> u32 {
    db.person_tx
        .iter()
        .filter(|t| t.vkind == vkind)
        .map(|t| t.vno)
        .max()
        .unwrap_or(0)
        + 1
}

// فاتورة مفتوحة على الحساب، وباقي منها كام
#[derive(Serialize, Clone)]
pub struct OpenInvoice {
    pub no: u32,
    pub date: String,
    pub total: f64,
    pub total_text: String,
    pub remaining: f64,
    pub remaining_text: String,
}

// كل اللي اتخصّص على فاتورة من كل السندات.
// الفاتورة بتتعرف بالنوع والرقم مع بعض: أرقام المبيعات وأرقام المشتريات مستقلة،
// فمبيعات رقم 1 ومشتريات رقم 1 فاتورتين مختلفين.
pub fn allocated_for(db: &Db, kind: u8, inv_no: u32) -> f64 {
    allocated_for_ex(db, kind, inv_no, None)
}

// نفس الحساب مع تجاهل سند واحد (السند اللي بيتعدّل): بنفحص كأنه اتشال فعلًا
pub fn allocated_for_ex(db: &Db, kind: u8, inv_no: u32, skip_tx: Option<u32>) -> f64 {
    db.person_tx
        .iter()
        .filter(|t| skip_tx != Some(t.no))
        .flat_map(|t| t.allocs.iter())
        .filter(|a| a.no == inv_no && a.kind == kind)
        .map(|a| a.amount)
        .sum()
}

// نص السداد اللي بيظهر جنب الفاتورة في كشف الحساب
pub fn settlement_text(db: &Db, kind: u8, inv_no: u32) -> String {
    let mut parts: Vec<String> = Vec::new();
    for t in &db.person_tx {
        for a in &t.allocs {
            if a.no != inv_no || a.kind != kind {
                continue;
            }
            parts.push(format!(
                "سداد {} من سند {} رقم {}",
                fmt_money(a.amount),
                voucher_kind_text(t.vkind),
                t.vno
            ));
        }
    }
    parts.join(" + ")
}

// الفواتير المفتوحة على الحساب اللي السند يقدر يخصص عليها:
// سند قبض → فواتير البيع، سند صرف → فواتير الشراء.
// skip_tx: السند اللي بيتعدّل — بنحسب المتبقي كأنه اتشال، وإلا الفاتورة اللي
// السند سددها بالكامل مش بتظهر في جدول التخصيص وقت التعديل والسداد بيضيع.
pub fn open_invoices(db: &Db, acc: u32, sub: u32, vkind: u8, skip_tx: Option<u32>) -> Vec<OpenInvoice> {
    let want_kind: u8 = if vkind == 1 { 1 } else { 0 };
    let mut out: Vec<OpenInvoice> = Vec::new();
    for inv in &db.invoices {
        if !inv.saved || inv.kind != want_kind {
            continue;
        }
        // الفاتورة النقدية اتخصمت من الخزينة وقت الحفظ، فمفيش عليها «متبقي»
        // يتخصّص لسند؛ لو ظهرت في القايمة هنا الفلوس بتتحسب مرتين.
        if !inv.credit {
            continue;
        }
        if inv.account != Some(acc) || inv.sub.unwrap_or(0) != sub {
            continue;
        }
        let total: f64 = inv.lines.iter().map(|l| l.qty * l.price).sum();
        let remaining = total - allocated_for_ex(db, inv.kind, inv.no, skip_tx);
        if remaining <= 0.005 {
            continue;
        }
        out.push(OpenInvoice {
            no: inv.no,
            date: fmt_date(&inv.date),
            total,
            total_text: fmt_money(total),
            remaining,
            remaining_text: fmt_money(remaining),
        });
    }
    out.sort_by(|a, b| a.date.cmp(&b.date).then(a.no.cmp(&b.no)));
    out
}

#[derive(Serialize, Clone)]
pub struct AllocDto {
    pub no: u32,
    pub amount_text: String,
}

#[derive(Serialize, Clone)]
pub struct VoucherDto {
    pub no: u32,
    pub vkind: u8,
    pub vno: u32,
    pub vno_text: String,
    pub date: String,
    pub amount: f64,
    pub amount_text: String,
    pub notes: String,
    pub account_key: String,
    pub account_text: String,
    pub treasury_key: String,
    pub treasury_text: String,
    pub allocs: Vec<AllocDto>,
}

pub fn voucher_detail(db: &Db, no: u32) -> Option<VoucherDto> {
    let t = db.person_tx.iter().find(|t| t.no == no && t.vkind != 0)?;
    let (fe, te) = (t.from_ep(), t.to_ep());
    let (acc_ep, tr_ep) = if t.vkind == 1 { (fe, te) } else { (te, fe) };
    Some(VoucherDto {
        no,
        vkind: t.vkind,
        vno: t.vno,
        vno_text: t.vno.to_string(),
        date: t.date.clone(),
        amount: t.amount,
        amount_text: fmt_money(t.amount),
        notes: t.notes.clone(),
        account_key: ep_key(acc_ep),
        account_text: ep_text(db, Some(acc_ep)),
        treasury_key: ep_key(tr_ep),
        treasury_text: ep_text(db, Some(tr_ep)),
        allocs: t
            .allocs
            .iter()
            .map(|a| AllocDto { no: a.no, amount_text: fmt_money(a.amount) })
            .collect(),
    })
}

// حفظ سند قبض (vkind = 1) أو سند صرف (vkind = 2). cur = رقم الحركة عند التعديل
pub fn save_voucher(
    db: &mut Db,
    cur: Option<u32>,
    vkind: u8,
    date: &str,
    acc: u32,
    sub: u32,
    treasury: u32,
    amount: &str,
    notes: &str,
    alloc_list: &[(u32, String)],
) -> Result<String, String> {
    if vkind != 1 && vkind != 2 {
        return Err("نوع السند غير معروف".into());
    }
    // الحساب الرئيسي اللي له فروع مابياخدش سند على نفسه — السند بيتسجّل على الفروع بس
    if sub == 0 {
        if let Some(a) = db.accounts.iter().find(|a| a.id == acc) {
            if !a.subs.is_empty() {
                return Err(format!(
                    "الحساب «{}» فيه حسابات فرعية — سجّل السند على أحد الفروع",
                    a.name
                ));
            }
        }
    }
    ep_check(db, Ep::Per(acc, sub))?;
    ep_check(db, Ep::Tr(treasury))?;
    let d = parse_date(date).ok_or("التاريخ غير صحيح (مثال: 2026-11-12)")?;
    let amt = parse_num(amount)
        .filter(|a| *a > 0.0)
        .ok_or("اكتب مبلغًا صحيحًا أكبر من صفر")?;
    let ds = d.format("%Y-%m-%d").to_string();
    let notes = notes.trim().to_string();
    // التعديل: بنحفظ الحركة بنفس رقم الحركة ورقم السند. الحركة القديمة ما بتتشالش
    // هنا: كل الفحوص تحت لازم تعدي الأول، وإلا رفض واحد كان بيسيب السند متمسوح من
    // الذاكرة، وأول حفظ بعده بيمسحه من القرص كمان.
    let (no, vno) = match cur {
        Some(n) => {
            let old = db.person_tx.iter().find(|t| t.no == n).map(|t| t.vno).unwrap_or(0);
            (n, if old > 0 { old } else { next_voucher_no(db, vkind) })
        }
        None => (next_tx_no(db), next_voucher_no(db, vkind)),
    };
    // التخصيص على فواتير مفتوحة (اختياري): كل تخصيص ما يعديش المتبقي،
    // ومجموع التخصيص ما يعديش مبلغ السند، والباقي بيبقى دفعة مقدمة.
    let want_kind: u8 = if vkind == 1 { 1 } else { 0 };
    let mut allocs: Vec<Alloc> = Vec::new();
    let mut alloc_total = 0.0f64;
    for (ino, txt) in alloc_list {
        let txt = txt.trim();
        if txt.is_empty() {
            continue;
        }
        // مبلغ مش مفهوم (زي فاصلة في مكان غلط) بيتقال عليه، ما بيتحوّلش لصفر في الخفا
        let a = parse_num(txt)
            .ok_or_else(|| format!("مبلغ التخصيص لفاتورة رقم {} غير صحيح", ino))?;
        if a <= 0.0 {
            continue;
        }
        // الفاتورة النقدية مالهاش تخصيص: الفلوس اتخصمت من الخزينة وقت الحفظ،
        // وتخصيص سند عليها بيحسبها مرتين ويطلّع رصيد العميل غلط.
        let is_cash = db.invoices.iter().any(|i| {
            i.no == *ino && i.saved && i.kind == want_kind && i.account == Some(acc) && i.sub.unwrap_or(0) == sub && !i.credit
        });
        if is_cash {
            return Err(format!("الفاتورة رقم {} نقدية — السند بيتخصّص على الفواتير الآجلة بس", ino));
        }
        let Some(inv) = db.invoices.iter().find(|i| {
            i.no == *ino && i.saved && i.kind == want_kind && i.account == Some(acc) && i.sub.unwrap_or(0) == sub
        }) else {
            return Err(format!("الفاتورة رقم {} مش مفتوحة على الحساب ده", ino));
        };
        if allocs.iter().any(|x| x.no == *ino && x.kind == want_kind) {
            return Err(format!("الفاتورة رقم {} مكرّرة في التخصيص", ino));
        }
        let total: f64 = inv.lines.iter().map(|l| l.qty * l.price).sum();
        // المتبقي من غير السند اللي بيتعدّل: هو ده اللي بيتوزّع من جديد
        let remaining = total - allocated_for_ex(db, want_kind, *ino, cur);
        if a > remaining + 0.005 {
            return Err(format!(
                "المخصص لفاتورة رقم {} أكبر من المتبقي ({})",
                ino,
                fmt_money(remaining)
            ));
        }
        alloc_total += a;
        allocs.push(Alloc { no: *ino, kind: want_kind, amount: a });
    }
    if alloc_total > amt + 0.005 {
        return Err("مجموع المخصص أكبر من مبلغ السند".into());
    }
    let (from_acc, from_sub, to_acc, to_sub, from_tr, to_tr) = if vkind == 1 {
        // سند قبض: من الحساب إلى الخزينة
        (acc, sub, 0, 0, None, Some(treasury))
    } else {
        // سند صرف: من الخزينة إلى الحساب
        (0, 0, acc, sub, Some(treasury), None)
    };
    // كل الفحوص عدّت: دلوقتي بس بنشيل الحركة القديمة ونحط الجديدة
    if cur.is_some() {
        db.person_tx.retain(|t| t.no != no);
        db.transactions.retain(|t| t.no != no);
    }
    db.person_tx.push(PersonTx {
        no,
        date: ds,
        from_acc,
        from_sub,
        to_acc,
        to_sub,
        from_tr,
        to_tr,
        amount: amt,
        notes,
        vkind,
        vno,
        allocs,
    });
    let kind = voucher_kind_text(vkind);
    Ok(if cur.is_some() {
        format!("تم تحديث سند {} رقم {}", kind, vno)
    } else {
        format!("تم حفظ سند {} رقم {} بمبلغ {}", kind, vno, fmt_money(amt))
    })
}

#[derive(Serialize, Clone)]
pub struct VoucherAccount {
    pub key: String,
    pub text: String,
    pub role: String, // customer أو supplier أو other
}

#[derive(Serialize, Clone)]
pub struct VoucherOptions {
    pub accounts: Vec<VoucherAccount>,
    pub treasuries: Vec<EpOption>,
    pub cash_key: String,
    pub bank_key: String,
    pub next_receipt: u32,
    pub next_payment: u32,
}

// خيارات نافذة السند: الحسابات الفرعية بأنواعها + الخزائن + أرقام السندات الجاية
pub fn voucher_options(db: &Db) -> VoucherOptions {
    let mut accounts = Vec::new();
    for a in &db.accounts {
        // الحساب الرئيسي اللي مالهوش فروع بيتعامل كحساب واحد (زي تبويب الحسابات)،
        // ولو مفيش سطر ليه هنا الكومبو بوكس بيطلع فاضي على دفاتر مبنية على حسابات بلا فروع
        if a.subs.is_empty() {
            accounts.push(VoucherAccount {
                key: ep_key(Ep::Per(a.id, 0)),
                text: a.name.clone(),
                role: "other".to_string(),
            });
            continue;
        }
        for s in &a.subs {
            let role = match s.person {
                Some(pid) => db
                    .persons
                    .iter()
                    .find(|p| p.id == pid)
                    .map(|p| crate::accounts::person_role(db, p))
                    .unwrap_or_else(|| "other".to_string()),
                None => "other".to_string(),
            };
            accounts.push(VoucherAccount {
                key: ep_key(Ep::Per(a.id, s.id)),
                text: format!("{} / {}", a.name, s.name),
                role,
            });
        }
    }
    let treasuries = db
        .treasuries
        .iter()
        .map(|t| EpOption {
            key: ep_key(Ep::Tr(t.id)),
            text: t.name.clone(),
        })
        .collect();
    let cash_key = default_treasury(db).map(|t| ep_key(Ep::Tr(t))).unwrap_or_default();
    let bank_key = bank_treasury(db).map(|t| ep_key(Ep::Tr(t))).unwrap_or_default();
    VoucherOptions {
        accounts,
        treasuries,
        cash_key,
        bank_key,
        next_receipt: next_voucher_no(db, 1),
        next_payment: next_voucher_no(db, 2),
    }
}
