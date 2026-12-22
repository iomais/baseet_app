// اتجاه التحويل الافتراضي وأسماء الحركات: بيقرا أسماء الخزائن زي ما هي، مش بيكتبها.

use baseet_core::model::{Db, Named};
use baseet_core::treasury::{bank_like, drawer_like, transfer_in_label, transfer_out_label};

fn treasury(id: u32, name: &str) -> Named {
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

fn db_with(names: &[&str]) -> Db {
    let mut db = Db::default();
    for (i, n) in names.iter().enumerate() {
        db.treasuries.push(treasury(i as u32 + 1, n));
    }
    db
}

#[test]
fn exact_names_hit_bank_and_drawer() {
    // أسماء المستخدم الحقيقية: «البنك» و«درج النقدية»
    let db = db_with(&["درج النقدية", "البنك"]);
    assert_eq!(bank_like(&db), Some(2), "البنك لازم يتعرف بالاسم بالظبط");
    assert_eq!(drawer_like(&db), Some(1), "درج النقدية لازم يتعرف بالاسم بالظبط");
    // الاتجاهات: بنك ← درج = سحب، درج ← بنك = إيداع
    assert_eq!(transfer_in_label(&db, 2, 1), "سحب");
    assert_eq!(transfer_in_label(&db, 1, 2), "إيداع");
    assert_eq!(transfer_out_label(&db, 1, 1), "تحويل");
}

#[test]
fn other_names_fall_back_without_renaming_anything() {
    let db = db_with(&["درج النقدية", "بنك البرنامج"]);
    let before: Vec<String> = db.treasuries.iter().map(|t| t.name.clone()).collect();
    assert_eq!(bank_like(&db), Some(2));
    assert_eq!(drawer_like(&db), Some(1));
    assert_eq!(transfer_in_label(&db, 2, 1), "سحب");
    let after: Vec<String> = db.treasuries.iter().map(|t| t.name.clone()).collect();
    assert_eq!(before, after, "أسماء الخزائن ما بتتغيّرش");
}

#[test]
fn no_bank_or_drawer_leaves_nothing_matched() {
    let db = db_with(&["خزينة الفرع"]);
    assert_eq!(bank_like(&db), None);
    assert_eq!(drawer_like(&db), None);
    assert_eq!(transfer_out_label(&db, 1, 1), "تحويل");
}
