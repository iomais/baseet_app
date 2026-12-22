// إضافة رأس مال: المبلغ بيروح على الخزينة المختارة بس، والتانية ما بتتغيّرش.
use chrono::NaiveDate;
use baseet_core::model::{Db, Ep, Named};
use baseet_core::treasury::{ep_parse, save_add, statement_data, tx_detail};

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

fn db_two() -> Db {
    let mut db = Db::default();
    db.treasuries.push(named(1, "درج النقدية"));
    db.treasuries.push(named(2, "البنك"));
    db
}

fn closing(db: &Db, tid: u32) -> f64 {
    let from = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
    let to = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
    statement_data(db, tid, from, to)
        .last()
        .and_then(|r| r.balance)
        .unwrap_or(0.0)
}

#[test]
fn capital_lands_on_the_chosen_treasury_only() {
    let mut db = db_two();
    // الافتراضي في النافذة = خزينة البنك
    save_add(&mut db, None, ep_parse("tr:2").unwrap(), "2026-12-19", "500", "").unwrap();
    assert_eq!(closing(&db, 2), 500.0, "البنك لازم يزيد بالمبلغ");
    assert_eq!(closing(&db, 1), 0.0, "درج النقدية ما يتغيّرش");
    assert_eq!(db.transactions.len(), 1, "حركة واحدة بس");

    // ولو المستخدم اختار درج النقدية
    save_add(&mut db, None, ep_parse("tr:1").unwrap(), "2026-12-19", "300", "").unwrap();
    assert_eq!(closing(&db, 1), 300.0, "الدرج يزيد بالمبلغ المختار");
    assert_eq!(closing(&db, 2), 500.0, "البنك يفضل زي ما هو");
    assert_eq!(db.transactions.len(), 2, "حركتين بس، مفيش تكرار");
}

#[test]
fn reopening_shows_the_treasury_it_was_saved_on() {
    let mut db = db_two();
    save_add(&mut db, None, ep_parse("tr:1").unwrap(), "2026-12-19", "750", "").unwrap();
    let no = db.transactions[0].no;
    let d = tx_detail(&db, no).expect("الحركة موجودة");
    assert_eq!(d.kind, "add");
    assert_eq!(d.to_key, "tr:1", "إعادة الفتح بتقرا نفس الخزينة");
    assert_eq!(d.to_text, "درج النقدية");
    assert_eq!(d.amount_text, "750");
}

#[test]
fn editing_moves_the_same_row_without_adding_another() {
    let mut db = db_two();
    save_add(&mut db, None, ep_parse("tr:2").unwrap(), "2026-12-19", "500", "").unwrap();
    let no = db.transactions[0].no;
    // المستخدم عدّل الحركة ونقلها على الدرج
    save_add(&mut db, Some(no), ep_parse("tr:1").unwrap(), "2026-12-19", "500", "").unwrap();
    assert_eq!(db.transactions.len(), 1, "التعديل ما بيضيفش حركة جديدة");
    assert_eq!(closing(&db, 1), 500.0);
    assert_eq!(closing(&db, 2), 0.0, "البنك رجع صفر بعد النقل");
    assert_eq!(tx_detail(&db, no).unwrap().to_key, "tr:1");
}

#[test]
fn a_non_treasury_target_is_rejected() {
    let mut db = db_two();
    let err = save_add(&mut db, None, Ep::Per(1, 1), "2026-12-19", "500", "").unwrap_err();
    assert!(err.contains("اختر الخزينة"), "رسالة واضحة: {err}");
    assert!(db.transactions.is_empty(), "ما تتسجلش حركة غلط");
}

#[test]
fn a_missing_treasury_is_rejected() {
    let mut db = db_two();
    let err = save_add(&mut db, None, ep_parse("tr:9").unwrap(), "2026-12-19", "500", "").unwrap_err();
    assert!(err.contains("غير موجودة"), "رسالة واضحة: {err}");
    assert!(db.transactions.is_empty());
}
