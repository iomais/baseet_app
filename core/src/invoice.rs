// منطق الفواتير: المخزون، الأسعار، الفاتورة الحالية، الحفظ.
// مشترك بين الواجهتين (Slint القديمة و Tauri الجديدة). مفيش أي حاجة للواجهة هنا.

use std::collections::HashMap;

use serde::Serialize;

use crate::model::*;
use crate::text::{fmt_qty, parse_date, parse_num};

// ====================== قواعد المخزون ======================

// رصيد الصنف = الرصيد الافتتاحي + كل المشتريات - كل المبيعات
pub fn stock(db: &Db, item: u32) -> f64 {
    let opening = db.items.iter().find(|i| i.id == item).map(|i| i.opening).unwrap_or(0.0);
    opening
        + db.invoices
        .iter()
        .flat_map(|i| i.lines.iter().map(move |l| (i.kind, l)))
        .filter(|(_, l)| l.item == item)
        .map(|(k, l)| if k == 1 { -l.qty } else { l.qty })
        .sum::<f64>()
}

// المتاح للبيع = الرصيد الافتتاحي + مشتريات محفوظة - كل المبيعات (المحفوظة والمسودات)
pub fn available_for_sale(db: &Db, item: u32) -> f64 {
    let opening = db.items.iter().find(|i| i.id == item).map(|i| i.opening).unwrap_or(0.0);
    opening
        + db.invoices
        .iter()
        .flat_map(|i| i.lines.iter().map(move |l| (i, l)))
        .filter(|(_, l)| l.item == item)
        .map(|(i, l)| {
            if i.kind == 1 {
                -l.qty
            } else if i.saved {
                l.qty
            } else {
                0.0
            }
        })
        .sum::<f64>()
}

// لا بيع لصنف له كمية من غير رصيد كافي في المخزن (الأصناف الخدمية مستثناة)
pub fn check_sale_stock(db: &Db, item: u32, qty: f64, already: f64) -> Result<(), String> {
    let Some(it) = db.items.iter().find(|i| i.id == item) else {
        return Err("الصنف غير موجود".into());
    };
    if it.service {
        return Ok(());
    }
    let avail = available_for_sale(db, item) + already;
    if qty > avail + 1e-9 {
        return Err(format!(
            "لا يمكن بيع هذه الكمية من «{}»، المتاح في المخزن: {}",
            it.name,
            fmt_qty(avail.max(0.0))
        ));
    }
    Ok(())
}

// لا يجوز تقليل مشتريات محفوظة لو ده هيخلّي رصيد الصنف سالب
pub fn check_purchase_reduction(db: &Db, item: u32, reduce: f64) -> Result<(), String> {
    let Some(it) = db.items.iter().find(|i| i.id == item) else {
        return Ok(());
    };
    if it.service || reduce <= 1e-9 {
        return Ok(());
    }
    let avail = available_for_sale(db, item);
    if reduce > avail + 1e-9 {
        return Err(format!(
            "لا يمكن تنفيذ ذلك: سيصبح رصيد «{}» سالبًا (المتاح في المخزن: {})",
            it.name,
            fmt_qty(avail.max(0.0))
        ));
    }
    Ok(())
}

// آخر سعر شراء للصنف: المحفوظ، وإلا من أحدث فاتورة شراء
pub fn remember_price(db: &mut Db, item: u32, price: f64) {
    if let Some(it) = db.items.iter_mut().find(|i| i.id == item) {
        // الأصناف الخدمية (بدون كمية) مبنحفظش لها سعر
        if !it.service {
            it.last_price = Some(price);
        }
    }
}

// آخر سعر للصنف في فواتير نوع معيّن: أحدث فاتورة من النوع ده فيها الصنف
// (الأحدث بالتاريخ ثم برقم الفاتورة). الصنف الخدمي ملوش سعر.
// في فاتورة الشراء بنبدأ بالسعر المحفوظ في تبويب الأصناف (آخر سعر شراء)،
// ولو مش موجود بنقرا أحدث فاتورة شراء. في البيع مفيش سعر محفوظ، فبنقرا أحدث فاتورة بيع.
pub fn last_price_for(db: &Db, uid: u32, kind: u8) -> Option<f64> {
    let it = db.items.iter().find(|i| i.id == uid)?;
    if it.service {
        return None;
    }
    if kind == 0 {
        if let Some(p) = it.last_price {
            return Some(p);
        }
    }
    db.invoices
        .iter()
        .filter(|i| i.kind == kind)
        .filter_map(|i| {
            let d = parse_date(&i.date)?;
            let l = i.lines.iter().rev().find(|l| l.item == uid)?;
            Some(((d, i.no), l.price))
        })
        .max_by_key(|(k, _)| *k)
        .map(|(_, p)| p)
}

pub fn last_purchase_price(db: &Db, uid: u32) -> Option<f64> {
    last_price_for(db, uid, 0)
}

// كود الصنف المعروض = ترتيبه في القائمة + 1
pub fn item_code(db: &Db, item: u32) -> usize {
    db.items
        .iter()
        .position(|i| i.id == item)
        .map(|p| p + 1)
        .unwrap_or(0)
}

// ====================== الفواتير ======================

pub fn kind_indices(db: &Db, kind: u8) -> Vec<usize> {
    db.invoices
        .iter()
        .enumerate()
        .filter(|(_, i)| i.kind == kind)
        .map(|(p, _)| p)
        .collect()
}

pub fn last_of_kind(db: &Db, kind: u8) -> usize {
    kind_indices(db, kind).last().copied().unwrap_or(0)
}

pub fn next_no(db: &Db, kind: u8) -> u32 {
    db.invoices
        .iter()
        .filter(|i| i.kind == kind)
        .map(|i| i.no)
        .max()
        .unwrap_or(0)
        + 1
}

// الحساب الافتراضي في الفواتير (لو لسه موجود)
pub fn default_account(db: &Db) -> Option<u32> {
    // الحساب اللي المستخدم علّم عليه في شاشة الحسابات
    if let Some(id) = db.main_account.filter(|u| db.accounts.iter().any(|a| a.id == *u)) {
        return Some(id);
    }
    // مفيش حساب معلّم: نرجع لحساب اسمه «الرئيس» أو «الرئيسي» (توفيق قديم بالاسم)
    db.accounts
        .iter()
        .find(|a| matches!(a.name.trim(), "الرئيس" | "الرئيسي"))
        .map(|a| a.id)
}

pub fn default_treasury(db: &Db) -> Option<u32> {
    db.treasuries
        .iter()
        .find(|t| t.name.trim() == DEFAULT_TREASURY)
        .map(|t| t.id)
}

// فاتورة جديدة فاضية (مسودة) بنفس تاريخ الجلسة
pub fn push_draft(db: &mut Db, kind: u8, date: &str) {
    db.invoices.push(Invoice {
        kind,
        no: next_no(db, kind),
        date: date.to_string(),
        account: default_account(db),
        sub: None,
        treasury: default_treasury(db),
        notes: String::new(),
        credit: false,
        lines: vec![],
        saved: false,
        draft: true,
    });
}

pub fn ensure_draft(db: &mut Db, kind: u8, date: &str) {
    if !db.invoices.iter().any(|i| i.kind == kind && !i.saved) {
        push_draft(db, kind, date);
    }
}

// لو "درج النقدية" اتضافت بعد ما الفاتورة اتفتحت
pub fn fix_defaults(db: &mut Db, cur: usize) {
    if cur >= db.invoices.len() {
        return;
    }
    let d = default_treasury(db);
    let da = default_account(db);
    let inv = &mut db.invoices[cur];
    if !inv.saved && inv.treasury.is_none() {
        inv.treasury = d;
    }
    // الفاتورة الجديدة الفاضية بتاخد حساب "الرئيس" إلا لو اتغيّر
    if !inv.saved && inv.account.is_none() && inv.lines.is_empty() {
        inv.account = da;
    }
}

// هل يجوز حذف الفاتورة الحالية؟ (مشتريات محفوظة بترجع بضاعة لمخزون عليه مبيعات)
pub fn invoice_removal_checks(db: &Db, cur: usize) -> Result<(), String> {
    let Some(inv) = db.invoices.get(cur) else {
        return Err("الفاتورة غير موجودة".into());
    };
    if inv.kind == 0 && inv.saved {
        let mut per: HashMap<u32, f64> = HashMap::new();
        for l in &inv.lines {
            *per.entry(l.item).or_insert(0.0) += l.qty;
        }
        for (item, q) in per {
            check_purchase_reduction(db, item, q)?;
        }
    }
    // فاتورة عليها سداد في سند ما بتتحذفش: السداد بيفضل معلق في الفراغ،
    // ولو الرقم رجع يوم ما (استيراد أو استرجاع نسخة قديمة) الفاتورة الجديدة تورثه.
    if db
        .person_tx
        .iter()
        .flat_map(|t| t.allocs.iter())
        .any(|a| a.no == inv.no && a.kind == inv.kind)
    {
        return Err(format!(
            "الفاتورة رقم {} عليها سداد مسجّل في سند. احذف السند أو عدّله أولًا.",
            inv.no
        ));
    }
    Ok(())
}

// التحقق قبل الحفظ
pub fn save_checks(db: &Db, cur: usize) -> Result<(), String> {
    let Some(inv) = db.invoices.get(cur) else {
        return Err("الفاتورة غير موجودة".into());
    };
    if inv.lines.is_empty() {
        return Err("الفاتورة فارغة".into());
    }
    if inv.account.is_none() {
        return Err("اختر الحساب".into());
    }
    // الفاتورة الآجلة مالهاش حركة خزينة، فمش بنطلب خزينة
    if !inv.credit && inv.treasury.is_none() {
        return Err("اختر الخزينة".into());
    }
    // فحص أخير للمخزون: أي صنف بكمية رصيده بيبقى سالب بيمنع الحفظ
    if inv.kind == 1 {
        for l in &inv.lines {
            if db.items.iter().any(|i| i.id == l.item && i.service) {
                continue;
            }
            let st = stock(db, l.item);
            if st < -1e-9 {
                let name = db
                    .items
                    .iter()
                    .find(|i| i.id == l.item)
                    .map(|i| i.name.clone())
                    .unwrap_or_default();
                return Err(format!(
                    "لا يمكن الحفظ: سيصبح رصيد «{}» سالبًا ({})",
                    name,
                    fmt_qty(st)
                ));
            }
        }
    }
    Ok(())
}

// ====================== أشكال البيانات للواجهة ======================

#[derive(Serialize, Clone)]
pub struct LineView {
    pub row: usize,
    pub item: u32,
    pub code: usize,
    pub name: String,
    pub service: bool,
    pub qty: f64,
    pub price: f64,
    pub total: f64,
    pub stock: f64,
    pub qty_text: String,
    pub price_text: String,
    pub total_text: String,
}

#[derive(Serialize, Clone)]
pub struct InvoiceView {
    pub kind: u8,
    pub no: u32,
    pub date: String,
    pub account: Option<u32>,
    pub sub: Option<u32>,
    pub treasury: Option<u32>,
    pub notes: String,
    pub credit: bool,
    pub saved: bool,
    pub lines: Vec<LineView>,
    pub total: f64,
    pub total_text: String,
    pub count: usize,
    pub pos: usize,
    pub can_undo: bool,
    pub can_delete: bool,
    // فيه تعديلات في الشاشة لسه متحفظتش
    pub dirty: bool,
}

// ====================== طلب الحفظ ======================

// «حفظ الفاتورة» بيجي في طلب واحد فيه كل حاجة: الترويسة والسطور.
// مفيش أي حفظ جزئي ولا ترتيب بين طلبات.
#[derive(serde::Deserialize)]
pub struct InvoiceSaveLine {
    pub item: u32,
    pub qty: f64,
    pub price: f64,
}

#[derive(serde::Deserialize)]
pub struct InvoiceSave {
    pub no: u32,
    pub kind: u8,
    pub date: String,
    pub account: u32,  // 0 = مفيش اختيار
    pub sub: u32,      // 0 = مفيش اختيار
    pub treasury: u32, // 0 = مفيش اختيار
    pub notes: String,
    pub credit: bool,
    pub lines: Vec<InvoiceSaveLine>,
}

// ====================== جلسة الفاتورة ======================

// الفاتورة اللي بتتعدل في الشاشة: نسختها اللي على القرص (committed)،
// وهل هي أصلًا موجودة على القرص (on_disk = false يعني مسودة جديدة)
struct Pending {
    idx: usize,
    committed: Invoice,
    on_disk: bool,
}

pub struct InvSession {
    pub cur: usize,
    pub kind: u8,
    pub session_date: String,
    undo: Vec<(u8, u32, Vec<Line>)>,
    pending: Option<Pending>,
}

impl InvSession {
    pub fn open(db: &mut Db, date: &str) -> Self {
        ensure_draft(db, 0, date);
        ensure_draft(db, 1, date);
        let kind = 0u8;
        let cur = last_of_kind(db, kind);
        fix_defaults(db, cur);
        InvSession {
            cur,
            kind,
            session_date: date.to_string(),
            undo: Vec::new(),
            pending: None,
        }
    }

    // أول تعديل على الفاتورة: بنحتفظ بنسخة القرص قبل أي تغيير، والباقي بيفضل في الشاشة
    fn touch(&mut self, db: &Db) {
        if self.pending.is_some() {
            return;
        }
        let Some(inv) = db.invoices.get(self.cur) else {
            return;
        };
        self.pending = Some(Pending {
            idx: self.cur,
            committed: inv.clone(),
            on_disk: !inv.draft,
        });
    }

    // نسيب الشاشة (تنقل أو خروج): تعديلات مش محفوظة بترجع زي ما كانت
    pub fn discard(&mut self, db: &mut Db) {
        if let Some(p) = self.pending.take() {
            if let Some(inv) = db.invoices.get_mut(p.idx) {
                *inv = p.committed;
            }
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.pending.is_some()
    }

    // اللي المفروض يتكتب على القرص بدل نسخة الشاشة
    pub fn pending_write(&self) -> Vec<(usize, Option<&Invoice>)> {
        match &self.pending {
            Some(p) if p.on_disk => vec![(p.idx, Some(&p.committed))],
            Some(p) => vec![(p.idx, None)],
            None => Vec::new(),
        }
    }

    fn snapshot(&mut self, db: &Db) {
        let Some(inv) = db.invoices.get(self.cur) else {
            return;
        };
        self.undo.push((inv.kind, inv.no, inv.lines.clone()));
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
    }

    pub fn view(&self, db: &Db) -> InvoiceView {
        let Some(inv) = db.invoices.get(self.cur) else {
            return InvoiceView {
                kind: self.kind,
                no: 0,
                date: self.session_date.clone(),
                account: None,
                sub: None,
                treasury: None,
                notes: String::new(),
                credit: false,
                saved: false,
                lines: vec![],
                total: 0.0,
                total_text: String::new(),
                count: 0,
                pos: 0,
                can_undo: false,
                can_delete: false,
                dirty: self.pending.is_some(),
            };
        };
        let lines: Vec<LineView> = inv
            .lines
            .iter()
            .enumerate()
            .map(|(row, l)| {
                let it = db.items.iter().find(|i| i.id == l.item);
                let total = l.qty * l.price;
                LineView {
                    row,
                    item: l.item,
                    code: item_code(db, l.item),
                    name: it.map(|i| i.name.clone()).unwrap_or_else(|| "—".into()),
                    service: it.map(|i| i.service).unwrap_or(false),
                    qty: l.qty,
                    price: l.price,
                    total,
                    stock: stock(db, l.item),
                    qty_text: fmt_qty(l.qty),
                    price_text: crate::text::fmt_money(l.price),
                    total_text: crate::text::fmt_money(total),
                }
            })
            .collect();
        let total: f64 = lines.iter().map(|l| l.total).sum();
        let idxs = kind_indices(db, inv.kind);
        let pos = idxs.iter().position(|&i| i == self.cur).map(|p| p + 1).unwrap_or(0);
        InvoiceView {
            kind: inv.kind,
            no: inv.no,
            date: inv.date.clone(),
            account: inv.account,
            sub: inv.sub,
            treasury: inv.treasury,
            notes: inv.notes.clone(),
            credit: inv.credit,
            saved: inv.saved,
            lines,
            total,
            total_text: crate::text::fmt_money(total),
            count: idxs.len(),
            pos,
            can_undo: self.undo.iter().any(|(k, n, _)| *k == inv.kind && *n == inv.no),
            can_delete: !inv.saved || inv.kind == 1 || !inv.lines.is_empty(),
            dirty: self.pending.is_some(),
        }
    }

    // ---- الترويسة ----
    pub fn set_header(
        &mut self,
        db: &mut Db,
        date: Option<String>,
        account: Option<Option<u32>>,
        sub: Option<Option<u32>>,
        treasury: Option<Option<u32>>,
        notes: Option<String>,
        credit: Option<bool>,
    ) -> Result<(), String> {
        let was_pending = self.pending.is_some();
        let before = db.invoices.get(self.cur).cloned();
        self.touch(db);
        if let Some(c) = credit {
            if let Some(inv) = db.invoices.get_mut(self.cur) {
                inv.credit = c;
            }
        }
        if let Some(d) = date {
            let nd = parse_date(&d).ok_or("يجب أن يكون التاريخ بالشكل 2026-11-11")?;
            if let Some(inv) = db.invoices.get_mut(self.cur) {
                inv.date = nd.format("%Y-%m-%d").to_string();
            }
        }
        if let Some(a) = account {
            if let Some(acc) = a {
                if !db.accounts.iter().any(|x| x.id == acc) {
                    return Err("الحساب غير موجود".into());
                }
            }
            if let Some(inv) = db.invoices.get_mut(self.cur) {
                inv.account = a;
                inv.sub = None;
            }
        }
        if let Some(s) = sub {
            let acc = db.invoices.get(self.cur).and_then(|i| i.account);
            if let (Some(acc), Some(sid)) = (acc, s) {
                let ok = db
                    .accounts
                    .iter()
                    .find(|x| x.id == acc)
                    .map(|x| x.subs.iter().any(|y| y.id == sid))
                    .unwrap_or(false);
                if !ok {
                    return Err("الحساب الفرعي غير موجود".into());
                }
            }
            if let Some(inv) = db.invoices.get_mut(self.cur) {
                inv.sub = s;
            }
        }
        if let Some(t) = treasury {
            if let Some(tid) = t {
                if !db.treasuries.iter().any(|x| x.id == tid) {
                    return Err("الخزينة غير موجودة".into());
                }
            }
            if let Some(inv) = db.invoices.get_mut(self.cur) {
                inv.treasury = t;
            }
        }
        if let Some(n) = notes {
            if let Some(inv) = db.invoices.get_mut(self.cur) {
                inv.notes = n;
            }
        }
        // الحقول زي ما هي (مثلاً ضغط في خانة التاريخ وخرج منها): مفيش تعديل معلق
        if !was_pending {
            if let (Some(b), Some(a)) = (before.as_ref(), db.invoices.get(self.cur)) {
                if b == a {
                    self.pending = None;
                }
            }
        }
        Ok(())
    }

    // بتطبّق اللي في الشاشة (ترويسة + سطور) على الفاتورة المفتوحة، بعد فحص كل حاجة الأول.
    // الحفظ نفسه بعدها في save() — كلهم في نفس القفل ونفس الحفظ على القرص.
    pub fn apply_save_payload(&mut self, db: &mut Db, p: &InvoiceSave) -> Result<(), String> {
        let cur = db.invoices.get(self.cur).ok_or("الفاتورة غير موجودة")?;
        if cur.no != p.no || cur.kind != p.kind {
            return Err("تغيّرت الفاتورة — افتحها من جديد".to_string());
        }
        if p.account != 0 && !db.accounts.iter().any(|a| a.id == p.account) {
            return Err("الحساب غير موجود".into());
        }
        if p.sub != 0 {
            let ok = db
                .accounts
                .iter()
                .find(|a| a.id == p.account)
                .map(|a| a.subs.iter().any(|s| s.id == p.sub))
                .unwrap_or(false);
            if !ok {
                return Err("الحساب الفرعي غير موجود".into());
            }
        }
        if p.treasury != 0 && !db.treasuries.iter().any(|t| t.id == p.treasury) {
            return Err("الخزينة غير موجودة".into());
        }
        let date = parse_date(&p.date).ok_or("يجب أن يكون التاريخ بالشكل يوم/شهر/سنة")?;
        let mut lines = Vec::with_capacity(p.lines.len());
        for l in &p.lines {
            if !db.items.iter().any(|i| i.id == l.item) {
                return Err("الصنف غير موجود".into());
            }
            if !(l.qty > 0.0) || !l.qty.is_finite() {
                return Err("الكمية غير صحيحة".into());
            }
            if l.price < 0.0 || !l.price.is_finite() {
                return Err("السعر غير صحيح".into());
            }
            lines.push(Line { item: l.item, qty: l.qty, price: l.price });
        }

        // فاتورة عليها سداد مسجّل في سند ما بتتحوّلش نقدي ولا بيتغيّر حسابها ولا إجماليها
        // ينزل تحت المسدد: السند بيفضل على حاله، فبتتحسب مرتين أو تسيب رصيد وهمي.
        let (cur_kind, cur_no, cur_acc, cur_sub, cur_credit) = {
            let inv = db.invoices.get(self.cur).ok_or("الفاتورة غير موجودة")?;
            (inv.kind, inv.no, inv.account, inv.sub, inv.credit)
        };
        let allocated = crate::treasury::allocated_for(db, cur_kind, cur_no);
        if allocated > 0.005 {
            let new_total: f64 = lines.iter().map(|l| l.qty * l.price).sum();
            if p.credit != cur_credit {
                return Err(format!(
                    "الفاتورة رقم {} عليها سداد مسجّل في سند. لا يمكن تغيير نقدي/آجل — احذف السند أو عدّله أولًا.",
                    cur_no
                ));
            }
            if p.account != cur_acc.unwrap_or(0) || p.sub != cur_sub.unwrap_or(0) {
                return Err(format!(
                    "الفاتورة رقم {} عليها سداد مسجّل في سند. لا يمكن تغيير الحساب — احذف السند أو عدّله أولًا.",
                    cur_no
                ));
            }
            if new_total + 0.005 < allocated {
                return Err(format!(
                    "الفاتورة رقم {} عليها سداد مسجّل في سند ({}) — الإجمالي الجديد أقل من المسدد. احذف السند أو عدّله أولًا.",
                    cur_no,
                    crate::text::fmt_money(allocated)
                ));
            }
        }

        let inv = db.invoices.get_mut(self.cur).ok_or("الفاتورة غير موجودة")?;
        inv.date = date.format("%Y-%m-%d").to_string();
        inv.account = if p.account == 0 { None } else { Some(p.account) };
        inv.sub = if p.sub == 0 { None } else { Some(p.sub) };
        inv.treasury = if p.treasury == 0 { None } else { Some(p.treasury) };
        inv.notes = p.notes.clone();
        inv.credit = p.credit;
        inv.lines = lines;
        Ok(())
    }

    // ---- الأصناف ----
    pub fn add_line(&mut self, db: &mut Db, item: u32, qty: &str, price: &str) -> Result<(), String> {
        if !db.items.iter().any(|i| i.id == item) {
            return Err("اختر الصنف أولاً (بالرقم أو من القائمة)".into());
        }
        let qty = parse_num(qty).filter(|q| *q > 0.0).ok_or("الكمية غير صحيحة")?;
        let price = parse_num(price).filter(|p| *p >= 0.0).ok_or("السعر غير صحيح")?;
        let Some(inv) = db.invoices.get(self.cur) else {
            return Err("الفاتورة غير موجودة".into());
        };
        let kind = inv.kind;
        if kind == 1 {
            check_sale_stock(db, item, qty, 0.0)?;
        }
        self.touch(db);
        self.snapshot(db);
        if let Some(inv) = db.invoices.get_mut(self.cur) {
            inv.lines.push(Line { item, qty, price });
        }
        // سعر آخر شراء بيتسجل وقت الحفظ بس، مش وانت بتكتب الفاتورة
        Ok(())
    }

    pub fn apply_edit(&mut self, db: &mut Db, row: usize, qty: &str, price: &str) -> Result<(), String> {
        let q = parse_num(qty).filter(|q| *q > 0.0).ok_or("الكمية غير صحيحة")?;
        let p = parse_num(price).filter(|p| *p >= 0.0).ok_or("السعر غير صحيح")?;
        let Some(inv) = db.invoices.get(self.cur) else {
            return Err("الفاتورة غير موجودة".into());
        };
        if row >= inv.lines.len() {
            return Err("الصنف غير موجود".into());
        }
        let (old_item, old_qty, kind, saved) = (inv.lines[row].item, inv.lines[row].qty, inv.kind, inv.saved);
        if kind == 1 {
            check_sale_stock(db, old_item, q, old_qty)?;
        }
        if kind == 0 && saved && old_qty > q {
            check_purchase_reduction(db, old_item, old_qty - q)?;
        }
        self.touch(db);
        self.snapshot(db);
        if let Some(inv) = db.invoices.get_mut(self.cur) {
            if let Some(line) = inv.lines.get_mut(row) {
                line.qty = q;
                line.price = p;
            }
        }
        Ok(())
    }

    pub fn delete_line(&mut self, db: &mut Db, row: usize) -> Result<(), String> {
        let Some(inv) = db.invoices.get(self.cur) else {
            return Err("الفاتورة غير موجودة".into());
        };
        if row >= inv.lines.len() {
            return Err("اختر صنفًا من الجدول أولاً".into());
        }
        if inv.kind == 0 && inv.saved {
            let l = &inv.lines[row];
            check_purchase_reduction(db, l.item, l.qty)?;
        }
        self.touch(db);
        self.snapshot(db);
        if let Some(inv) = db.invoices.get_mut(self.cur) {
            inv.lines.remove(row);
        }
        Ok(())
    }

    // ---- التراجع ----
    pub fn undo(&mut self, db: &mut Db) -> Result<(), String> {
        let Some(inv) = db.invoices.get(self.cur) else {
            return Err("الفاتورة غير موجودة".into());
        };
        let (kind, no) = (inv.kind, inv.no);
        let pos = self
            .undo
            .iter()
            .rposition(|(k, n, _)| *k == kind && *n == no)
            .ok_or("لا توجد خطوة للتراجع عنها")?;
        if kind == 0 && inv.saved {
            let mut diff: HashMap<u32, f64> = HashMap::new();
            for l in &inv.lines {
                *diff.entry(l.item).or_insert(0.0) += l.qty;
            }
            for l in &self.undo[pos].2 {
                *diff.entry(l.item).or_insert(0.0) -= l.qty;
            }
            for (item, d) in diff {
                check_purchase_reduction(db, item, d)?;
            }
        }
        let (_, _, lines) = self.undo.remove(pos);
        self.touch(db);
        if let Some(inv) = db.invoices.get_mut(self.cur) {
            inv.lines = lines;
        }
        Ok(())
    }

    // ---- الحفظ والحذف ----
    pub fn save(&mut self, db: &mut Db) -> Result<(), String> {
        save_checks(db, self.cur)?;
        let kind = db.invoices[self.cur].kind;
        // كان فاتورة محفوظة بتتعدل؟ لو كده بنفضل عليها، مش بنفتح مسودة جديدة
        let was_saved = match &self.pending {
            Some(p) => p.on_disk && p.committed.saved,
            None => db.invoices[self.cur].saved,
        };
        // مع الحفظ بس: أسعار آخر شراء بتتسجل في تبويب الأصناف من سطور الفاتورة
        if kind == 0 {
            for l in db.invoices[self.cur].lines.clone() {
                remember_price(db, l.item, l.price);
            }
        }
        db.invoices[self.cur].saved = true;
        db.invoices[self.cur].draft = false;
        self.pending = None;
        if !was_saved {
            ensure_draft(db, kind, &self.session_date);
            self.cur = last_of_kind(db, kind);
        }
        Ok(())
    }

    pub fn delete_invoice(&mut self, db: &mut Db) -> Result<(), String> {
        self.discard(db);
        invoice_removal_checks(db, self.cur)?;
        let kind = db.invoices[self.cur].kind;
        let no = db.invoices[self.cur].no;
        self.undo.retain(|(k, n, _)| !(*k == kind && *n == no));
        db.invoices.remove(self.cur);
        ensure_draft(db, kind, &self.session_date);
        self.cur = kind_indices(db, kind)
            .into_iter()
            .rev()
            .find(|&i| !db.invoices[i].saved)
            .unwrap_or_else(|| last_of_kind(db, kind));
        Ok(())
    }

    // ---- التنقل ----
    pub fn go(&mut self, db: &mut Db, dir: i32) {
        self.discard(db);
        let idxs = kind_indices(db, self.kind);
        if idxs.is_empty() {
            return;
        }
        let pos = idxs.iter().position(|&i| i == self.cur).unwrap_or(0);
        let last = idxs.len() - 1;
        let np = match dir {
            0 => 0,
            1 => pos.saturating_sub(1),
            2 => (pos + 1).min(last),
            _ => last,
        };
        self.cur = idxs[np];
    }

    // فتح فاتورة برقمها (زر الانتقال): بيدوّر في النوع اللي إحنا فيه الأول، وبعدين في النوع التاني
    pub fn seek_no(&mut self, db: &mut Db, no: u32) -> Result<(), String> {
        let hit = kind_indices(db, self.kind)
            .into_iter()
            .find(|&p| db.invoices[p].no == no)
            .map(|p| (self.kind, p))
            .or_else(|| {
                let other = if self.kind == 1 { 0u8 } else { 1u8 };
                kind_indices(db, other)
                    .into_iter()
                    .find(|&p| db.invoices[p].no == no)
                    .map(|p| (other, p))
            });
        let (kind, pos) = hit.ok_or_else(|| format!("مفيش فاتورة برقم {}", no))?;
        self.discard(db); // تعديلات مش محفوظة بترجع زي ما كانت
        self.kind = kind;
        self.cur = pos;
        Ok(())
    }

    // «تفريغ الحقول»: في فاتورة جديدة بنفضي السطور ونرجّع الترويسة للافتراضي.
    // الفاتورة المحفوظة مالهاش تفريغ — اللي بيشيلها هو «حذف الفاتورة».
    pub fn clear(&mut self, db: &mut Db) {
        let saved = db
            .invoices
            .get(self.cur)
            .map(|i| i.saved && !i.draft)
            .unwrap_or(true);
        if saved {
            return;
        }
        self.discard(db);
        let date = self.session_date.clone();
        if let Some(inv) = db.invoices.get_mut(self.cur) {
            inv.lines.clear();
            inv.notes.clear();
            inv.credit = false;
            inv.date = date;
        }
        self.undo.clear();
        fix_defaults(db, self.cur);
    }

    pub fn switch_kind(&mut self, db: &mut Db, kind: u8) {
        self.discard(db);
        let kind = if kind == 1 { 1u8 } else { 0u8 };
        self.kind = kind;
        ensure_draft(db, kind, &self.session_date);
        self.cur = last_of_kind(db, kind);
        fix_defaults(db, self.cur);
    }
}
