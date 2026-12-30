// اختبار: فاتورة آجلة عليها سداد مسجّل في سند ما بتتحوّلش نقدي، ولا بيتغيّر حسابها،
// ولا إجماليها ينزل تحت المسدد — وإلا الفلوس بتتحسب مرتين في الخزينة.

use baseet_core::invoice::{InvSession, InvoiceSave, InvoiceSaveLine};
use baseet_core::model::{Alloc, Db, Invoice, Line, Named, PersonTx};

fn named(id: u32, name: &str) -> Named {
    Named {
        id,
        name: name.to_string(),
        service: false,
        last_price: None,
        subs: vec![],
        person: None,
        opening: 0.0,
    }
}

// عميل: فاتورة بيع آجلة ٥٠٠ على الفرع ١١، ومحصّلة بسند قبض ٥٠٠ مخصّص عليها
fn db_with_paid_credit_sale() -> Db {
    let mut db = Db::default();
    db.items.push(named(1, "صنف"));
    let mut acc = named(1, "العملاء");
    acc.subs.push(named(11, "عيسى"));
    db.accounts.push(acc);
    db.accounts.push(named(2, "موردين"));
    db.treasuries.push(named(1, "درج النقدية"));
    db.invoices.push(Invoice {
        kind: 1,
        no: 1,
        date: "2026-12-01".to_string(),
        account: Some(1),
        sub: Some(11),
        treasury: Some(1),
        notes: String::new(),
        credit: true,
        lines: vec![Line { item: 1, qty: 1.0, price: 500.0 }],
        saved: true,
        draft: false,
    });
    db.person_tx.push(PersonTx {
        no: 1,
        date: "2026-12-05".to_string(),
        from_acc: 1,
        from_sub: 11,
        to_acc: 0,
        to_sub: 0,
        from_tr: None,
        to_tr: Some(1),
        amount: 500.0,
        notes: String::new(),
        vkind: 1,
        vno: 1,
        allocs: vec![Alloc { no: 1, kind: 1, amount: 500.0 }],
    });
    db
}

fn open_on_invoice(db: &mut Db) -> InvSession {
    let mut sess = InvSession::open(db, "2026-12-10");
    let idx = db
        .invoices
        .iter()
        .position(|i| i.no == 1 && i.kind == 1)
        .expect("الفاتورة الآجلة");
    sess.kind = 1;
    sess.cur = idx;
    sess
}

fn payload(credit: bool, account: u32, sub: u32, price: f64) -> InvoiceSave {
    InvoiceSave {
        no: 1,
        kind: 1,
        date: "2026-12-01".to_string(),
        account,
        sub,
        treasury: 1,
        notes: String::new(),
        credit,
        lines: vec![InvoiceSaveLine { item: 1, qty: 1.0, price }],
    }
}

// آجل متسدد → نقدي: مرفوض (كان بيسيب الخزينة ١٠٠٠ بدل ٥٠٠)
#[test]
fn paid_credit_invoice_cannot_become_cash() {
    let mut db = db_with_paid_credit_sale();
    let mut sess = open_on_invoice(&mut db);
    let err = sess
        .apply_save_payload(&mut db, &payload(false, 1, 11, 500.0))
        .expect_err("التحويل لنقدي لازم يترفض");
    assert!(err.contains("سداد"), "{}", err);
    let inv = db.invoices.iter().find(|i| i.no == 1).unwrap();
    assert!(inv.credit, "الفاتورة اتحوّلت نقدي رغم الرفض");
}

// تقليل الإجمالي تحت المسدد: مرفوض
#[test]
fn total_below_the_paid_amount_is_refused() {
    let mut db = db_with_paid_credit_sale();
    let mut sess = open_on_invoice(&mut db);
    let err = sess
        .apply_save_payload(&mut db, &payload(true, 1, 11, 300.0))
        .expect_err("إجمالي أقل من المسدد لازم يترفض");
    assert!(err.contains("أقل من المسدد"), "{}", err);
    assert_eq!(db.invoices.iter().find(|i| i.no == 1).unwrap().lines[0].price, 500.0);
}

// تغيير الحساب: مرفوض (السند بيفضل على الحساب القديم)
#[test]
fn changing_the_account_of_a_paid_invoice_is_refused() {
    let mut db = db_with_paid_credit_sale();
    let mut sess = open_on_invoice(&mut db);
    let err = sess
        .apply_save_payload(&mut db, &payload(true, 2, 0, 500.0))
        .expect_err("تغيير الحساب لازم يترفض");
    assert!(err.contains("تغيير الحساب"), "{}", err);
    assert_eq!(db.invoices.iter().find(|i| i.no == 1).unwrap().account, Some(1));
}

// زيادة الإجمالي مسموحة: السداد لسه مش أكتر من المتبقي
#[test]
fn raising_the_total_is_still_allowed() {
    let mut db = db_with_paid_credit_sale();
    let mut sess = open_on_invoice(&mut db);
    sess.apply_save_payload(&mut db, &payload(true, 1, 11, 800.0))
        .expect("زيادة الإجمالي مسموحة");
    assert_eq!(db.invoices.iter().find(|i| i.no == 1).unwrap().lines[0].price, 800.0);
}
