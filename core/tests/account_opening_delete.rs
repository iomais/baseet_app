// اختبار: حذف حساب/فرع عليه رصيد افتتاحي مرفوض — كان مسموح والرصيد بيضيع.

use baseet_core::lists::{delete_from_list, delete_sub, KIND_ACCOUNTS};
use baseet_core::model::{Db, Named};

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

fn db_with_sub_opening(opening: f64) -> Db {
    let mut db = Db::default();
    let mut acc = named(1, "العملاء");
    let mut sub = named(11, "عيسى");
    sub.opening = opening;
    acc.subs.push(sub);
    db.accounts.push(acc);
    db
}

// فرع عليه رصيد افتتاحي ومفيش حركات: الحذف مرفوض
#[test]
fn deleting_a_sub_with_opening_is_refused() {
    let mut db = db_with_sub_opening(-500.0);
    let err = delete_sub(&mut db, 0, 0).expect_err("الحذف لازم يترفض");
    assert!(err.contains("رصيد افتتاحي"), "{}", err);
    assert_eq!(db.accounts[0].subs.len(), 1, "الفرع اتحذف رغم الرفض");
}

// فرع رصيده صفر: الحذف عادي
#[test]
fn deleting_a_clean_sub_works() {
    let mut db = db_with_sub_opening(0.0);
    delete_sub(&mut db, 0, 0).expect("الحذف على فرع نضيف");
    assert!(db.accounts[0].subs.is_empty());
}

// الحساب الرئيسي: رصيد افتتاحي على فرع من فروعه يمنع حذف الرئيسي
#[test]
fn deleting_a_main_account_with_sub_opening_is_refused() {
    let mut db = db_with_sub_opening(300.0);
    let err = delete_from_list(&mut db, KIND_ACCOUNTS, 0).expect_err("الحذف لازم يترفض");
    assert!(err.contains("رصيد افتتاحي"), "{}", err);
    assert_eq!(db.accounts.len(), 1);
}

// رئيسي مالوش أرصدة: الحذف عادي
#[test]
fn deleting_a_clean_main_account_works() {
    let mut db = db_with_sub_opening(0.0);
    delete_from_list(&mut db, KIND_ACCOUNTS, 0).expect("حذف حساب نضيف");
    assert!(db.accounts.is_empty());
}
