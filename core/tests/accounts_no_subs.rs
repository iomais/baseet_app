// اختبار: الحساب الرئيسي اللي مالهوش فروع —
//  ١) رصيده بيدخل إجمالي تبويب الحسابات (كان بيختفي، والكشف بيوريه).
//  ٢) ما ينفعش يتفرّع وهو عليه حركات مسجّلة على نفسه (السند القديم كان بيختفي من الكشف).

use baseet_core::accounts::view;
use baseet_core::lists::add_sub;
use baseet_core::model::{Db, Invoice, Line, Named, PersonTx};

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

fn db_branchless(opening: f64) -> Db {
    let mut db = Db::default();
    db.items.push(named(1, "صنف"));
    let mut acc = named(1, "العملاء");
    acc.opening = opening;
    db.accounts.push(acc);
    db.treasuries.push(named(1, "درج النقدية"));
    db.invoices.push(Invoice {
        kind: 1,
        no: 1,
        date: "2026-12-01".to_string(),
        account: Some(1),
        sub: None,
        treasury: None,
        notes: String::new(),
        credit: true,
        lines: vec![Line { item: 1, qty: 1.0, price: 300.0 }],
        saved: true,
        draft: false,
    });
    db
}

// فاتورة آجلة ٣٠٠ على الرئيسي بلا فروع: مفيش صف، بس الإجمالي ٣٠٠
#[test]
fn branchless_account_balance_is_in_the_total() {
    let db = db_branchless(0.0);
    let v = view(&db);
    assert!(v.rows.is_empty(), "الحساب بلا فروع مالهوش صف");
    assert_eq!(v.net, 300.0, "رصيد الحساب مش داخل إجمالي التبويب");
    assert_eq!(v.net_side, "عليه");
}

// مع رصيد افتتاحي ١٠٠: الإجمالي ٤٠٠
#[test]
fn branchless_account_opening_is_in_the_total() {
    let db = db_branchless(100.0);
    assert_eq!(view(&db).net, 400.0);
}

// عليه سند على نفسه: إضافة فرع مرفوضة
#[test]
fn adding_a_branch_to_an_account_with_vouchers_is_refused() {
    let mut db = db_branchless(0.0);
    db.person_tx.push(PersonTx {
        no: 1,
        date: "2026-12-05".to_string(),
        from_acc: 1,
        from_sub: 0,
        to_acc: 0,
        to_sub: 0,
        from_tr: None,
        to_tr: Some(1),
        amount: 200.0,
        notes: String::new(),
        vkind: 1,
        vno: 1,
        allocs: Vec::new(),
    });
    let err = add_sub(&mut db, 0, "فرع", None).expect_err("التفريع لازم يترفض");
    assert!(err.contains("ما ينفعش يتفرّع"), "{}", err);
    assert!(db.accounts[0].subs.is_empty(), "الفرع اتضاف رغم الرفض");
}

// حساب نضيف: التفريع عادي
#[test]
fn adding_a_branch_to_a_clean_account_works() {
    let mut db = Db::default();
    db.accounts.push(named(1, "العملاء"));
    add_sub(&mut db, 0, "فرع", None).expect("التفريع على حساب نضيف");
    assert_eq!(db.accounts[0].subs.len(), 1);
}
