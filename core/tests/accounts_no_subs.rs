// اختبار: الحساب الرئيسي اللي مالهوش فروع —
//  ١) رصيده بيدخل إجمالي تبويب الحسابات (كان بيختفي، والكشف بيوريه).
//  ٢) ما ينفعش يتفرّع وهو عليه حركات مسجّلة على نفسه (السند القديم كان بيختفي من الكشف).

use baseet_core::accounts::{account_statement, view};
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

// عليه سند وفاتورة على نفسه: إضافة فرع بتتنقل الحركات للفرع والرصيد ما بيتغيّرش
#[test]
fn adding_a_branch_moves_the_main_account_movements() {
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
    let before = view(&db).net;
    assert_eq!(before, 100.0, "٣٠٠ آجل − ٢٠٠ سداد");

    add_sub(&mut db, 0, "فرع", None).expect("التفريع");
    let sid = db.accounts[0].subs[0].id;
    assert_eq!(db.person_tx[0].from_sub, sid, "السند ما اتنقلش للفرع");
    assert_eq!(db.invoices[0].sub, Some(sid), "الفاتورة ما اتنقلتش للفرع");
    assert_eq!(view(&db).net, before, "الرصيد اتغيّر بعد النقل");

    // والكشف على الفرع بيوريهم
    let st = account_statement(&db, 1, sid, "2026-12-01", "2026-12-31").unwrap();
    assert!(st.rows.iter().any(|r| r.tx == 1), "السند مش ظاهر على الفرع");
    assert!(st.rows.iter().any(|r| r.inv == 0), "الفاتورة مش ظاهرة على الفرع");
}

// رصيد افتتاحي على الرئيسي نفسه: بيتنقل للفرع مع الحركات
#[test]
fn adding_a_branch_moves_the_main_opening() {
    let mut db = db_branchless(150.0);
    let before = view(&db).net;
    assert_eq!(before, 450.0);
    add_sub(&mut db, 0, "فرع", None).expect("التفريع");
    assert_eq!(db.accounts[0].subs[0].opening, 150.0, "الرصيد الافتتاحي ما اتنقلش");
    assert_eq!(db.accounts[0].opening, 0.0);
    assert_eq!(view(&db).net, before, "الرصيد اتغيّر بعد النقل");
}

// حساب نضيف: التفريع عادي
#[test]
fn adding_a_branch_to_a_clean_account_works() {
    let mut db = Db::default();
    db.accounts.push(named(1, "العملاء"));
    add_sub(&mut db, 0, "فرع", None).expect("التفريع على حساب نضيف");
    assert_eq!(db.accounts[0].subs.len(), 1);
}

// حساب عنده فروع أصلًا: إضافة فرع تاني ما بتسحبش فواتير الرئيسي (فواتير الذبح المستوردة)
#[test]
fn adding_a_second_branch_keeps_main_invoices_in_place() {
    let mut db = Db::default();
    db.items.push(named(1, "صنف"));
    let mut acc = named(1, "الرئيس");
    acc.subs.push(named(11, "فرع أول"));
    db.accounts.push(acc);
    db.treasuries.push(named(1, "درج النقدية"));
    db.invoices.push(Invoice {
        kind: 1,
        no: 7,
        date: "2026-12-01".to_string(),
        account: Some(1),
        sub: None,
        treasury: None,
        notes: String::new(),
        credit: false,
        lines: vec![Line { item: 1, qty: 1.0, price: 100.0 }],
        saved: true,
        draft: false,
    });
    let mv = add_sub(&mut db, 0, "فرع تاني", None).expect("إضافة فرع تاني");
    assert_eq!(mv.entries, 0, "مفيش حركة المفروض تتنقل على حساب له فروع");
    assert_eq!(db.invoices[0].sub, None, "فاتورة الرئيسي اتنقلت لفرع تاني");
    assert_eq!(db.accounts[0].subs.len(), 2);
}

// المسودة الفاضية مش حركة: ما بتتنقلش وما بتتحسبش في رسالة النقل
#[test]
fn empty_draft_is_not_a_moved_entry() {
    let mut db = db_branchless(0.0);
    db.invoices.push(Invoice {
        kind: 0,
        no: 9,
        date: "2026-12-10".to_string(),
        account: Some(1),
        sub: None,
        treasury: None,
        notes: String::new(),
        credit: false,
        lines: vec![],
        saved: false,
        draft: true,
    });
    let mv = add_sub(&mut db, 0, "فرع", None).expect("إضافة فرع");
    assert_eq!(mv.entries, 1, "المسودة اتحسبت حركة");
    let sid = db.accounts[0].subs[0].id;
    assert_eq!(db.invoices[0].sub, Some(sid), "الفاتورة المحفوظة ما اتنقلتش");
    assert_eq!(db.invoices[1].sub, None, "المسودة اتنقلت");
}
