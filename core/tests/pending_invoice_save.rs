// اختبار: تعديلات شاشة الفاتورة بتفضل معلقة لحد «حفظ الفاتورة» (مسودة جديدة أو فاتورة محفوظة بتتعدل).
use std::fs;
use std::path::PathBuf;

use baseet_core::db::{load_db, open_db, save_db, save_db_pending};
use baseet_core::invoice::{InvSession, InvoiceSave, InvoiceSaveLine};
use baseet_core::model::{Db, Invoice, Line, Named};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sahl_pend_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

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

fn base_db() -> Db {
    let mut db = Db::default();
    db.items.push(named(1, "صنف أ"));
    db.accounts.push(named(1, "الحساب"));
    db.treasuries.push(named(1, "درج النقدية"));
    db
}

// فاتورة شراء محفوظة على القرص
fn saved_purchase(qty: f64, price: f64) -> Invoice {
    Invoice {
        kind: 0,
        no: 1,
        date: "2026-12-10".to_string(),
        account: Some(1),
        sub: None,
        treasury: Some(1),
        notes: String::new(),
        credit: false,
        lines: vec![Line { item: 1, qty, price }],
        saved: true,
        draft: false,
    }
}

// الحفظ اللي بيحصل في البرنامج: بيكتب نسخة القرص من الفاتورة اللي بتتعدل
fn persist(conn: &rusqlite::Connection, db: &Db, sess: &InvSession) {
    save_db_pending(conn, db, &sess.pending_write()).unwrap();
}

// فاتورة محفوظة بتتعدل: القرص بيفضل زي ما هو لحد الحفظ
#[test]
fn editing_saved_invoice_stays_pending_until_save() {
    let root = tmp("edit");
    let conn = open_db(root.join("sahl_v2.db").to_str().unwrap()).unwrap();
    let mut db = base_db();
    db.invoices.push(saved_purchase(5.0, 100.0));
    save_db(&conn, &db).unwrap();

    let mut sess = InvSession::open(&mut db, "2026-12-15");
    sess.cur = 0; // الفاتورة المحفوظة
    assert!(!sess.view(&db).dirty, "الفاتورة اتعلّمت متعدلة قبل أي تعديل");

    sess.apply_edit(&mut db, 0, "9", "100").unwrap();
    assert!(sess.is_dirty(), "التعديل مش معلق");
    assert!(sess.view(&db).dirty, "الزرار مش هيعرف إن فيه تعديل");
    assert_eq!(db.invoices[0].lines[0].qty, 9.0, "الشاشة مش شايفة التعديل");

    persist(&conn, &db, &sess);
    let back = load_db(&conn).unwrap();
    assert_eq!(back.invoices[0].lines[0].qty, 5.0, "التعديل اتكتب على القرص قبل الحفظ");

    // الحفظ: بيتكتب مرة واحدة والفاتورة بتفضل هي هي
    sess.save(&mut db).unwrap();
    persist(&conn, &db, &sess);
    let back = load_db(&conn).unwrap();
    assert_eq!(back.invoices[0].lines[0].qty, 9.0, "التعديل مش محفوظ بعد الزرار");
    assert_eq!(back.invoices.len(), 1, "الحفظ فتح مسودة زيادة");
    assert_eq!(sess.cur, 0, "الحفظ نقّل المستخدم لفاتورة تانية");
    assert!(!sess.is_dirty());
}

// لو خرج من وضع التعديل من غير حفظ: الفاتورة بترجع زي ما كانت في الداتابيز
#[test]
fn leaving_edit_mode_without_save_reverts() {
    let mut db = base_db();
    db.invoices.push(saved_purchase(5.0, 100.0));
    let mut sess = InvSession::open(&mut db, "2026-12-15");
    sess.cur = 0;
    sess.apply_edit(&mut db, 0, "9", "100").unwrap();
    sess.delete_line(&mut db, 0).unwrap();
    assert!(db.invoices[0].lines.is_empty());

    sess.discard(&mut db);
    assert_eq!(db.invoices[0].lines.len(), 1, "السطر مش رجع");
    assert_eq!(db.invoices[0].lines[0].qty, 5.0);
    assert!(!sess.is_dirty());
}

// مسودة جديدة: مش بتتكتب على القرص غير لما تتحفظ
#[test]
fn new_draft_is_not_written_before_save() {
    let root = tmp("draft");
    let conn = open_db(root.join("sahl_v2.db").to_str().unwrap()).unwrap();
    let mut db = base_db();
    save_db(&conn, &db).unwrap();

    let mut sess = InvSession::open(&mut db, "2026-12-15");
    sess.set_header(&mut db, None, Some(Some(1)), None, Some(Some(1)), None, None)
        .unwrap();
    sess.add_line(&mut db, 1, "4", "175").unwrap();
    persist(&conn, &db, &sess);
    assert!(load_db(&conn).unwrap().invoices.is_empty(), "المسودة اتكتبت على القرص");

    sess.save(&mut db).unwrap();
    persist(&conn, &db, &sess);
    let back = load_db(&conn).unwrap();
    assert_eq!(back.invoices.len(), 1, "الفاتورة مش محفوظة");
    assert_eq!(back.invoices[0].lines[0].qty, 4.0);
}

// سعر آخر شراء بيتسجل مع الحفظ بس — في الوضعين
#[test]
fn item_price_updates_only_on_save() {
    let mut db = base_db();
    db.invoices.push(saved_purchase(1.0, 90.0));
    let mut sess = InvSession::open(&mut db, "2026-12-15");

    // مسودة جديدة
    sess.set_header(&mut db, None, Some(Some(1)), None, Some(Some(1)), None, None)
        .unwrap();
    sess.add_line(&mut db, 1, "2", "250").unwrap();
    assert_eq!(db.items[0].last_price, None, "سعر الصنف اتسجل قبل الحفظ");
    sess.save(&mut db).unwrap();
    assert_eq!(db.items[0].last_price, Some(250.0));

    // فاتورة محفوظة بتتعدل
    db.items[0].last_price = Some(90.0);
    sess.cur = 0;
    sess.apply_edit(&mut db, 0, "1", "333").unwrap();
    assert_eq!(db.items[0].last_price, Some(90.0), "تعديل مش محفوظ غيّر سعر الصنف");
    sess.save(&mut db).unwrap();
    assert_eq!(db.items[0].last_price, Some(333.0));
}

// ضغط في خانة تاريخ وخرج منها من غير ما يغيّر حاجة: مفيش تعديل معلق
#[test]
fn header_without_real_change_is_not_dirty() {
    let mut db = base_db();
    db.invoices.push(saved_purchase(5.0, 100.0));
    let mut sess = InvSession::open(&mut db, "2026-12-15");
    sess.cur = 0;
    sess.set_header(&mut db, None, Some(Some(1)), None, Some(Some(1)), Some(String::new()), None)
        .unwrap();
    assert!(!sess.is_dirty(), "تغيير من غير فرق علّم الفاتورة متعدلة");

    sess.set_header(&mut db, None, None, None, None, Some("ملاحظة".to_string()), None)
        .unwrap();
    assert!(sess.is_dirty(), "التغيير الحقيقي مش معلق");
}

// «حفظ الفاتورة» طلب واحد: ترويسة + سطور بيتطبقوا مع بعض، وبعدين حفظ واحد
fn payload(no: u32, kind: u8, notes: &str, lines: &[(u32, f64, f64)]) -> InvoiceSave {
    InvoiceSave {
        no,
        kind,
        date: "2026-12-15".to_string(),
        account: 1,
        sub: 0,
        treasury: 1,
        notes: notes.to_string(),
        credit: false,
        lines: lines
            .iter()
            .map(|(item, qty, price)| InvoiceSaveLine { item: *item, qty: *qty, price: *price })
            .collect(),
    }
}

// طلب حفظ فيه الملاحظات والسطور: بيتحفظ كله مرة واحدة، ومفيش طلب ترويسة منفصل
#[test]
fn one_request_saves_header_and_lines_together() {
    let root = tmp("atomic");
    let conn = open_db(root.join("sahl_v2.db").to_str().unwrap()).unwrap();
    let mut db = base_db();
    save_db(&conn, &db).unwrap();

    let mut sess = InvSession::open(&mut db, "2026-12-15");
    let no = sess.view(&db).no;
    sess.apply_save_payload(&mut db, &payload(no, 0, "ملاحظة الشراء", &[(1, 4.0, 25.0)]))
        .unwrap();
    sess.save(&mut db).unwrap();
    persist(&conn, &db, &sess);

    let back = load_db(&conn).unwrap();
    assert_eq!(back.invoices.len(), 1);
    assert_eq!(back.invoices[0].notes, "ملاحظة الشراء");
    assert_eq!(back.invoices[0].lines[0].qty, 4.0);
    assert_eq!(back.invoices[0].lines[0].price, 25.0);
    assert_eq!(back.items[0].last_price, Some(25.0), "سعر الصنف مش متسجل مع الحفظ");
}

// طلب حفظ لفاتورة تانية (بعد ما الشاشة اتنقلت): بيترفض ومابيغيّرش حاجة
#[test]
fn save_payload_for_another_invoice_is_refused() {
    let mut db = base_db();
    let mut sess = InvSession::open(&mut db, "2026-12-15");
    let first = sess.view(&db).no;
    sess.apply_save_payload(&mut db, &payload(first, 0, "الأولى", &[(1, 2.0, 10.0)]))
        .unwrap();
    sess.save(&mut db).unwrap(); // cur بقى على مسودة جديدة
    let notes_before: Vec<String> = db.invoices.iter().map(|i| i.notes.clone()).collect();

    let e = sess
        .apply_save_payload(&mut db, &payload(first, 0, "متأخرة", &[(1, 9.0, 99.0)]))
        .unwrap_err();
    assert!(e.contains("تغيّرت"), "{}", e);
    let notes_after: Vec<String> = db.invoices.iter().map(|i| i.notes.clone()).collect();
    assert_eq!(notes_before, notes_after, "طلب قديم غيّر البيانات");
}

// ملاحظات فاتورة البيع بتتحفظ وبتتحمل زي الشراء
#[test]
fn sale_invoice_notes_roundtrip() {
    let root = tmp("sale_notes");
    let conn = open_db(root.join("sahl_v2.db").to_str().unwrap()).unwrap();
    let mut db = base_db();
    db.items[0].opening = 100.0;
    save_db(&conn, &db).unwrap();

    let mut sess = InvSession::open(&mut db, "2026-12-15");
    sess.switch_kind(&mut db, 1); // فاتورة بيع
    let no = sess.view(&db).no;
    sess.apply_save_payload(&mut db, &payload(no, 1, "ملاحظة البيع", &[(1, 2.0, 50.0)]))
        .unwrap();
    sess.save(&mut db).unwrap();
    persist(&conn, &db, &sess);

    let back = load_db(&conn).unwrap();
    assert_eq!(back.invoices.len(), 1);
    assert_eq!(back.invoices[0].kind, 1);
    assert_eq!(back.invoices[0].notes, "ملاحظة البيع", "ملاحظات البيع مش محفوظة");
}
