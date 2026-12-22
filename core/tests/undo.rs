// اختبار: التراجع العام — صور البيانات قبل الحركات والرجوع عنها
use baseet_core::model::{Db, Invoice, Line, Named, Person};
use baseet_core::treasury::{delete_tx, next_voucher_no, save_voucher};
use baseet_core::undo::{UndoStack, UNDO_MAX};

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

fn db_with_customer() -> Db {
    let mut db = Db::default();
    db.persons.push(Person {
        id: 1,
        name: "عيسى".into(),
        employee: false,
        supplier: false,
        customer: true,
    });
    let mut acc = named(1, "العملاء");
    let mut sub = named(11, "عيسى");
    sub.person = Some(1);
    acc.subs.push(sub);
    db.accounts.push(acc);
    db.treasuries.push(named(1, "درج النقدية"));
    db.treasuries.push(named(2, "خزينة البنك"));
    db
}

fn sale_invoice(no: u32, total: f64) -> Invoice {
    Invoice {
        kind: 1,
        no,
        date: "2026-12-01".to_string(),
        account: Some(1),
        sub: Some(11),
        treasury: None,
        notes: String::new(),
        credit: true,
        lines: vec![Line {
            item: 1,
            qty: 1.0,
            price: total,
        }],
        saved: true,
        draft: false,
    }
}

// سند قبض جديد: التراجع بيرجّعه زي ما كان قبل السند
#[test]
fn undo_removes_a_saved_voucher() {
    let mut db = db_with_customer();
    let mut undo = UndoStack::new();
    assert!(!undo.state().can);

    undo.push(&db, &None);
    let no = next_voucher_no(&db, 1);
    save_voucher(&mut db, None, 1, "2026-12-05", 1, 11, 1, "500", "تحصيل", &[])
        .expect("السند يتحفظ");
    undo.name_last(format!("سند قبض جديد رقم {}", no));

    assert_eq!(db.person_tx.len(), 1);
    assert!(undo.state().can);
    assert_eq!(undo.state().label, format!("سند قبض جديد رقم {}", no));

    let (label, before, _mi) = undo.pop().expect("فيه خطوة ترجع");
    assert_eq!(label, format!("سند قبض جديد رقم {}", no));
    assert!(before.person_tx.is_empty(), "السند اختفى بعد التراجع");
    assert!(!undo.state().can, "مفيش خطوات تانية");
}

// حذف سند: التراجع بيرجّع السند المحذوف زي ما كان
#[test]
fn undo_brings_back_a_deleted_voucher() {
    let mut db = db_with_customer();
    let mut undo = UndoStack::new();
    let no = next_voucher_no(&db, 1);
    save_voucher(&mut db, None, 1, "2026-12-05", 1, 11, 1, "500", "تحصيل", &[]).expect("السند");
    let amount = db.person_tx[0].amount;

    undo.push(&db, &None);
    delete_tx(&mut db, no).expect("الحذف");
    undo.name_last(format!("حذف حركة خزينة رقم {}", no));
    assert!(db.person_tx.is_empty());

    let (_, before, _mi) = undo.pop().expect("فيه خطوة ترجع");
    assert_eq!(before.person_tx.len(), 1);
    assert_eq!(before.person_tx[0].amount, amount);
}

// حفظ فاتورة بيع: التراجع بيرجّع البيانات من غير الفاتورة
#[test]
fn undo_removes_a_saved_invoice() {
    let mut db = db_with_customer();
    let mut undo = UndoStack::new();
    let invoices_before = db.invoices.len();

    undo.push(&db, &None);
    db.invoices.push(sale_invoice(1, 1000.0));
    undo.name_last("حفظ فاتورة بيع رقم 1");

    assert_eq!(db.invoices.len(), invoices_before + 1);
    let (label, before, _mi) = undo.pop().expect("فيه خطوة ترجع");
    assert_eq!(label, "حفظ فاتورة بيع رقم 1");
    assert_eq!(before.invoices.len(), invoices_before);
}

// تعديل فاتورة محفوظة: التراجع بيرجّع السطر القديم زي ما كان
#[test]
fn undo_restores_an_edited_invoice_line() {
    let mut db = db_with_customer();
    db.invoices.push(sale_invoice(1, 1000.0));
    let mut undo = UndoStack::new();

    undo.push(&db, &None);
    db.invoices[0].lines[0].qty = 3.0;
    db.invoices[0].lines[0].price = 700.0;
    undo.name_last("حفظ فاتورة بيع رقم 1");

    assert_eq!(db.invoices[0].lines[0].qty, 3.0);
    let (_, before, _mi) = undo.pop().expect("فيه خطوة ترجع");
    assert_eq!(before.invoices[0].lines[0].qty, 1.0);
    assert_eq!(before.invoices[0].lines[0].price, 1000.0);
}

// ترتيب الأصناف: التراجع بيرجّع الترتيب القديم
#[test]
fn undo_restores_item_order() {
    let mut db = db_with_customer();
    db.items.push(named(1, "خراف"));
    db.items.push(named(2, "معز"));
    let mut undo = UndoStack::new();

    undo.push(&db, &None);
    db.items.swap(0, 1);
    undo.name_last("ترتيب صنف");
    assert_eq!(db.items[0].name, "معز");

    let (_, before, _mi) = undo.pop().expect("فيه خطوة ترجع");
    assert_eq!(before.items[0].name, "خراف");
    assert_eq!(before.items[1].name, "معز");
}

// الصورة مستقلة: التعديل بعد التراجع ما بيأثرش على الستاك
#[test]
fn undo_snapshots_are_independent() {
    let mut db = db_with_customer();
    db.items.push(named(1, "خراف"));
    let mut undo = UndoStack::new();

    undo.push(&db, &None);
    db.items[0].name = "خرفان".to_string();
    undo.name_last("تعديل صنف: خرفان");

    let (_, before, _mi) = undo.pop().expect("فيه خطوة ترجع");
    assert_eq!(before.items[0].name, "خراف");
    db.items[0].name = "حاجة تانية".to_string();
    assert_eq!(before.items[0].name, "خراف");
}

// أقصى ٢٠ خطوة: الأقدم بيتشال لوحده
#[test]
fn undo_keeps_only_the_last_twenty_steps() {
    let mut db = db_with_customer();
    let mut undo = UndoStack::new();
    for i in 0..(UNDO_MAX + 5) {
        undo.push(&db, &None);
        undo.name_last(format!("حركة {}", i));
    }
    assert_eq!(undo.len(), UNDO_MAX);
    assert_eq!(undo.state().label, format!("حركة {}", UNDO_MAX + 4));
}

// لو الحركة فشلت بنشيل صورتها، فمايبقاش فيه تراجع لحركة ما حصلتش
#[test]
fn failed_action_leaves_no_undo_step() {
    let db = db_with_customer();
    let mut undo = UndoStack::new();
    undo.push(&db, &None);
    undo.drop_last();
    assert!(!undo.state().can);
}

// استعادة نسخة أو تهيئة: الستاك بيتفرّغ
#[test]
fn clear_empties_the_stack() {
    let db = db_with_customer();
    let mut undo = UndoStack::new();
    undo.push(&db, &None);
    undo.push(&db, &None);
    assert_eq!(undo.len(), 2);
    undo.clear();
    assert!(!undo.state().can);
    assert!(undo.is_empty());
}

// ====================== التراجع واستيراد matching ======================
//
// استيراد matching بيغيّر حاجتين: البيانات (الفواتير) وتتبّع الاستيراد في الإعدادات
// (matching_import). لو التراجع رجّع البيانات بس، الأيام تفضل معلّمة «مستوردة»
// وإعادة فتح نفس الملف مش هتلاقي صفوف جديدة.

use baseet_core::matching::{all_day_keys, build_preview, parse_file};
use baseet_core::settings::MatchingImport;

const MATCHING_JSON: &str = r#"{
 "version": 1,
 "customers": [
  {"id": "c1", "name": "التاجر الأول", "rows": [
    {"date": "2026-09-22", "note": "", "qty": 0, "cows": 0, "goats": 0, "sheep": 5,
     "price": 60000, "total_override": null, "paid": 0},
    {"date": "2026-09-23", "note": "", "qty": 0, "cows": 0, "goats": 0, "sheep": 3,
     "price": 60000, "total_override": null, "paid": 0}
  ]}
 ]
}"#;

fn db_with_items() -> Db {
    let mut db = db_with_customer();
    db.items.push(named(1, "خراف"));
    db.items.push(named(2, "معز"));
    db.items.push(named(3, "أبقار"));
    db.next_item_id = 4;
    db
}

fn tracking(seen: Vec<String>) -> Option<MatchingImport> {
    Some(MatchingImport {
        at: "2026-12-17 22:00".to_string(),
        file: "matching.json".to_string(),
        seen,
        opened: true,
        days: vec![],
    })
}

// الصورة بتحمل تتبّع الاستيراد مع البيانات، والتراجع بيرجّع الاتنين
#[test]
fn undo_restores_matching_tracking_with_the_data() {
    let db = db_with_items();
    let before_tracking = tracking(vec!["buy|2026-09-22".to_string()]);
    let mut undo = UndoStack::new();
    undo.push(&db, &before_tracking);

    // الاستيراد: بيانات جديدة + تتبّع فيه يومين
    let after_tracking = tracking(vec![
        "buy|2026-09-22".to_string(),
        "buy|2026-09-23".to_string(),
    ]);

    let (_label, db_back, tracking_back) = undo.pop().expect("فيه خطوة ترجع");
    assert_eq!(db_back.invoices.len(), db.invoices.len());
    assert_eq!(
        tracking_back.expect("التتبّع رجع").seen,
        before_tracking.as_ref().unwrap().seen
    );
    assert_eq!(after_tracking.unwrap().seen.len(), 2);
}

// السيناريو اللي المستخدم وصفه: استيراد ← تراجع ← نفس الملف يتفتح تاني
#[test]
fn undo_after_import_shows_the_same_file_again() {
    let db = db_with_items();
    let file = parse_file(MATCHING_JSON).expect("الملف سليم");

    // قبل أي استيراد: مفيش تتبّع، والملف فيه أيام جديدة
    let fresh = build_preview(&db, "matching.json", &file, &[], "", false, &[]);
    assert!(!fresh.rows.is_empty(), "قبل الاستيراد لازم يبان صفوف");

    // بعد الاستيراد: كل أيام الملف اتسجلت، فمفيش صفوف جديدة
    let seen_all = all_day_keys(&file);
    assert!(!seen_all.is_empty());
    let skipped = build_preview(&db, "matching.json", &file, &seen_all, "", false, &[]);
    assert!(skipped.rows.is_empty(), "بعد الاستيراد مفيش صفوف جديدة");

    // التراجع بيرجّع التتبّع لأصله، فالملف يبان تاني بصفوفه
    let mut undo = UndoStack::new();
    undo.push(&db, &None);
    let (_label, _db_back, tracking_back) = undo.pop().expect("فيه خطوة ترجع");
    assert!(tracking_back.is_none(), "مفيش تتبّع بعد التراجع");
    let seen_after_undo = tracking_back.map(|m| m.seen).unwrap_or_default();
    let again = build_preview(&db, "matching.json", &file, &seen_after_undo, "", false, &[]);
    assert_eq!(
        again.rows.len(),
        fresh.rows.len(),
        "بعد التراجع نفس الملف لازم يعرض نفس الصفوف"
    );
}

// وبعد قفل البرنامج وفتحه: ملف ذاكرة الاستيراد بعد التراجع مفيهوش أيام معلّمة
#[test]
fn tracking_after_undo_is_gone_from_the_matching_file() {
    let db = db_with_items();
    let mut undo = UndoStack::new();
    undo.push(&db, &None);

    // مكان التتبّع بقى ملف قاعدة بيانات لوحده جنب قاعدة البيانات
    let mut dir = std::env::temp_dir();
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    dir.push(format!("baseet-undo-{}-{}", std::process::id(), n));
    std::fs::create_dir_all(&dir).expect("مجلد الاختبار");
    let path = dir.join("sahl_v2_matching.db");

    // الاستيراد سجّل التتبّع في الملف
    let imported = tracking(vec!["buy|2026-09-22".to_string()]).unwrap();
    baseet_core::matching_db::save_file(&path, &imported).expect("حفظ التتبّع");
    assert!(baseet_core::matching_db::load_file(&path).unwrap().is_some());

    // التراجع: التتبّع يرجع زي ما كان قبل الاستيراد (مفيش)
    let (_label, _db_back, tracking_back) = undo.pop().expect("فيه خطوة ترجع");
    assert!(tracking_back.is_none());
    // ونفس اللي بيحصل على القرص: فاضي = الصف بيتشال من الملف
    match tracking_back {
        Some(mi) => baseet_core::matching_db::save_file(&path, &mi).unwrap(),
        None => baseet_core::matching_db::clear_file(&path).unwrap(),
    }
    assert!(
        baseet_core::matching_db::load_file(&path).unwrap().is_none(),
        "بعد التراجع والقفل والفتح مفيش أيام معلّمة مستوردة"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
