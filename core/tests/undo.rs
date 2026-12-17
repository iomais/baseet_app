// اختبار: التراجع العام — صور البيانات قبل الحركات والرجوع عنها
use sahl_core::model::{Db, Invoice, Line, Named, Person};
use sahl_core::treasury::{delete_tx, next_voucher_no, save_voucher};
use sahl_core::undo::{UndoStack, UNDO_MAX};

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

    undo.push(&db);
    let no = next_voucher_no(&db, 1);
    save_voucher(&mut db, None, 1, "2026-12-05", 1, 11, 1, "500", "تحصيل", &[])
        .expect("السند يتحفظ");
    undo.name_last(format!("سند قبض جديد رقم {}", no));

    assert_eq!(db.person_tx.len(), 1);
    assert!(undo.state().can);
    assert_eq!(undo.state().label, format!("سند قبض جديد رقم {}", no));

    let (label, before) = undo.pop().expect("فيه خطوة ترجع");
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

    undo.push(&db);
    delete_tx(&mut db, no).expect("الحذف");
    undo.name_last(format!("حذف حركة خزينة رقم {}", no));
    assert!(db.person_tx.is_empty());

    let (_, before) = undo.pop().expect("فيه خطوة ترجع");
    assert_eq!(before.person_tx.len(), 1);
    assert_eq!(before.person_tx[0].amount, amount);
}

// حفظ فاتورة بيع: التراجع بيرجّع البيانات من غير الفاتورة
#[test]
fn undo_removes_a_saved_invoice() {
    let mut db = db_with_customer();
    let mut undo = UndoStack::new();
    let invoices_before = db.invoices.len();

    undo.push(&db);
    db.invoices.push(sale_invoice(1, 1000.0));
    undo.name_last("حفظ فاتورة بيع رقم 1");

    assert_eq!(db.invoices.len(), invoices_before + 1);
    let (label, before) = undo.pop().expect("فيه خطوة ترجع");
    assert_eq!(label, "حفظ فاتورة بيع رقم 1");
    assert_eq!(before.invoices.len(), invoices_before);
}

// تعديل فاتورة محفوظة: التراجع بيرجّع السطر القديم زي ما كان
#[test]
fn undo_restores_an_edited_invoice_line() {
    let mut db = db_with_customer();
    db.invoices.push(sale_invoice(1, 1000.0));
    let mut undo = UndoStack::new();

    undo.push(&db);
    db.invoices[0].lines[0].qty = 3.0;
    db.invoices[0].lines[0].price = 700.0;
    undo.name_last("حفظ فاتورة بيع رقم 1");

    assert_eq!(db.invoices[0].lines[0].qty, 3.0);
    let (_, before) = undo.pop().expect("فيه خطوة ترجع");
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

    undo.push(&db);
    db.items.swap(0, 1);
    undo.name_last("ترتيب صنف");
    assert_eq!(db.items[0].name, "معز");

    let (_, before) = undo.pop().expect("فيه خطوة ترجع");
    assert_eq!(before.items[0].name, "خراف");
    assert_eq!(before.items[1].name, "معز");
}

// الصورة مستقلة: التعديل بعد التراجع ما بيأثرش على الستاك
#[test]
fn undo_snapshots_are_independent() {
    let mut db = db_with_customer();
    db.items.push(named(1, "خراف"));
    let mut undo = UndoStack::new();

    undo.push(&db);
    db.items[0].name = "خرفان".to_string();
    undo.name_last("تعديل صنف: خرفان");

    let (_, before) = undo.pop().expect("فيه خطوة ترجع");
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
        undo.push(&db);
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
    undo.push(&db);
    undo.drop_last();
    assert!(!undo.state().can);
}

// استعادة نسخة أو تهيئة: الستاك بيتفرّغ
#[test]
fn clear_empties_the_stack() {
    let db = db_with_customer();
    let mut undo = UndoStack::new();
    undo.push(&db);
    undo.push(&db);
    assert_eq!(undo.len(), 2);
    undo.clear();
    assert!(!undo.state().can);
    assert!(undo.is_empty());
}
