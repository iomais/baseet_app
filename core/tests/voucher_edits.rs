// اختبار: تعديل السند وحذف الفاتورة — السند ما بيضيعش، والسداد ما بيروحش لفاتورة تانية
use std::path::PathBuf;

use baseet_core::accounts::account_statement;
use baseet_core::db::{load_db, open_db, save_db};
use baseet_core::invoice::InvSession;
use baseet_core::model::{Db, Invoice, Line, Named, Person};
use baseet_core::treasury::{allocated_for, open_invoices, save_voucher};

fn named(id: u32, name: &str) -> Named {
    Named { id, name: name.to_string(), service: false, last_price: None, subs: vec![], person: None, opening: 0.0 }
}

fn inv(kind: u8, no: u32, price: f64) -> Invoice {
    Invoice {
        kind,
        no,
        date: "2026-12-01".to_string(),
        account: Some(1),
        sub: Some(11),
        treasury: None,
        notes: String::new(),
        credit: true,
        lines: vec![Line { item: 1, qty: 1.0, price }],
        saved: true,
        draft: false,
    }
}

fn db_with_customer() -> Db {
    let mut db = Db::default();
    db.persons.push(Person { id: 1, name: "عيسى".into(), employee: false, supplier: false, customer: true });
    let mut acc = named(1, "العملاء");
    let mut sub = named(11, "عيسى");
    sub.person = Some(1);
    acc.subs.push(sub);
    db.accounts.push(acc);
    db.treasuries.push(named(1, "درج النقدية"));
    db.invoices.push(inv(1, 1, 1000.0));
    db
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("baseet_edit_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

// ١) تعديل مرفوض ما بيمسحش السند، لا من الذاكرة ولا من القرص
#[test]
fn rejected_edit_keeps_the_old_voucher() {
    let mut db = db_with_customer();
    save_voucher(&mut db, None, 1, "2026-12-05", 1, 11, 1, "400", "دفعة", &[(1, "400".to_string())]).unwrap();
    let tx_no = db.person_tx[0].no;

    let err = save_voucher(&mut db, Some(tx_no), 1, "2026-12-06", 1, 11, 1, "400", "دفعة", &[(1, "1500".to_string())])
        .unwrap_err();
    assert!(err.contains("أكبر من المتبقي"), "{}", err);

    assert_eq!(db.person_tx.len(), 1, "السند اتمسح من الذاكرة بعد تعديل مرفوض");
    assert_eq!(db.person_tx[0].no, tx_no);
    assert_eq!(db.person_tx[0].amount, 400.0);
    assert_eq!(db.person_tx[0].date, "2026-12-05");
    assert_eq!(db.person_tx[0].allocs.len(), 1);
    assert_eq!(allocated_for(&db, 1, 1), 400.0);

    // وأول حفظ بعد كده بيكتب الذاكرة على القرص: السند لازم يفضل موجود
    let p = tmp("keep").join("sahl_v2.db");
    let conn = open_db(p.to_str().unwrap()).unwrap();
    save_db(&conn, &db).unwrap();
    let back = load_db(&conn).unwrap();
    assert_eq!(back.person_tx.len(), 1, "السند اتمسح من القرص بعد أول حفظ");
    assert_eq!(back.person_tx[0].amount, 400.0);
}

// تعديل ناجح بيستبدل السند مرة واحدة (ما بيكررش الحركة)
#[test]
fn successful_edit_replaces_the_voucher_once() {
    let mut db = db_with_customer();
    save_voucher(&mut db, None, 1, "2026-12-05", 1, 11, 1, "400", "", &[(1, "400".to_string())]).unwrap();
    let tx_no = db.person_tx[0].no;
    let vno = db.person_tx[0].vno;

    save_voucher(&mut db, Some(tx_no), 1, "2026-12-06", 1, 11, 1, "600", "", &[(1, "600".to_string())]).unwrap();
    assert_eq!(db.person_tx.len(), 1);
    assert_eq!(db.person_tx[0].no, tx_no);
    assert_eq!(db.person_tx[0].vno, vno);
    assert_eq!(db.person_tx[0].amount, 600.0);
    assert_eq!(allocated_for(&db, 1, 1), 600.0);
}

// ٢) الفاتورة اللي السند سددها بالكامل بترجع في جدول التخصيص وقت التعديل
#[test]
fn editing_a_voucher_still_offers_the_invoice_it_paid() {
    let mut db = db_with_customer();
    save_voucher(&mut db, None, 1, "2026-12-05", 1, 11, 1, "1000", "", &[(1, "1000".to_string())]).unwrap();
    let tx_no = db.person_tx[0].no;

    // سند جديد: الفاتورة المسددة مش مفتوحة، وده صح
    assert!(open_invoices(&db, 1, 11, 1, None).is_empty());
    // تعديل السند نفسه: لازم تظهر بالمتبقي كامل، وإلا السداد بيضيع عند الحفظ
    let open = open_invoices(&db, 1, 11, 1, Some(tx_no));
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].no, 1);
    assert_eq!(open[0].remaining, 1000.0);

    // والحفظ من غير تغيير بيسيب السداد زي ما هو
    save_voucher(&mut db, Some(tx_no), 1, "2026-12-05", 1, 11, 1, "1000", "", &[(1, "1000".to_string())]).unwrap();
    assert_eq!(db.person_tx.len(), 1);
    assert_eq!(allocated_for(&db, 1, 1), 1000.0);
}

// ٣) أرقام المبيعات والمشتريات مستقلة: السداد ما بيتنقلش بينهم
#[test]
fn sales_and_purchase_invoices_keep_separate_settlements() {
    let mut db = db_with_customer(); // بيع آجلة رقم 1 بـ1000
    db.invoices.push(inv(0, 1, 500.0)); // شراء آجل رقم 1 بـ500 على نفس الحساب

    // سند قبض بيسدد فاتورة البيع رقم 1 بالكامل
    save_voucher(&mut db, None, 1, "2026-12-05", 1, 11, 1, "1000", "", &[(1, "1000".to_string())]).unwrap();

    assert_eq!(allocated_for(&db, 1, 1), 1000.0, "سداد المبيعات");
    assert_eq!(allocated_for(&db, 0, 1), 0.0, "سداد المشتريات اتأثر بسداد المبيعات");
    let open_purchase = open_invoices(&db, 1, 11, 2, None);
    assert_eq!(open_purchase.len(), 1, "فاتورة الشراء اختفت من المفتوح");
    assert_eq!(open_purchase[0].no, 1);
    assert_eq!(open_purchase[0].remaining, 500.0);

    // وكشف الحساب: السداد جنب فاتورة البيع بس
    let st = account_statement(&db, 1, 11, "2026-12-01", "2026-12-31").unwrap();
    let sale_row = st.rows.iter().find(|r| r.movement.contains("فاتورة بيع رقم 1")).expect("سطر البيع");
    assert!(sale_row.movement.contains("سداد"), "{}", sale_row.movement);
    let buy_row = st.rows.iter().find(|r| r.movement.contains("فاتورة شراء رقم 1")).expect("سطر الشراء");
    assert!(!buy_row.movement.contains("سداد"), "السداد اتنقل لفاتورة الشراء: {}", buy_row.movement);
}

// ٤) حذف فاتورة عليها سداد مرفوض؛ وغير المسددة بتتحذف عادي
#[test]
fn paid_invoice_cannot_be_deleted() {
    let mut db = db_with_customer();
    save_voucher(&mut db, None, 1, "2026-12-05", 1, 11, 1, "400", "", &[(1, "400".to_string())]).unwrap();
    let mut sess = InvSession::open(&mut db, "2026-12-05");
    sess.kind = 1; // تاب المبيعات
    sess.seek_no(&mut db, 1).unwrap();
    let err = sess.delete_invoice(&mut db).unwrap_err();
    assert!(err.contains("سداد"), "{}", err);
    assert!(db.invoices.iter().any(|i| i.kind == 1 && i.no == 1), "الفاتورة اتمسحت رغم إن عليها سداد");

    // فاتورة من غير سداد بتتحذف عادي
    let mut db2 = db_with_customer();
    let mut sess2 = InvSession::open(&mut db2, "2026-12-05");
    sess2.kind = 1;
    sess2.seek_no(&mut db2, 1).unwrap();
    sess2.delete_invoice(&mut db2).expect("حذف فاتورة من غير سداد");
    assert!(!db2.invoices.iter().any(|i| i.kind == 1 && i.no == 1));
}

// ٥) مبلغ بفاصلة غلط بيترفض برسالة، وفاصل الآلاف مقبول
#[test]
fn comma_amounts_are_rejected_with_a_message() {
    let mut db = db_with_customer();

    let err = save_voucher(&mut db, None, 1, "2026-12-05", 1, 11, 1, "12,5", "", &[]).unwrap_err();
    assert!(err.contains("مبلغ"), "{}", err);
    assert!(db.person_tx.is_empty());

    let err = save_voucher(&mut db, None, 1, "2026-12-05", 1, 11, 1, "400", "", &[(1, "12,5".to_string())]).unwrap_err();
    assert!(err.contains("غير صحيح"), "{}", err);
    assert!(db.person_tx.is_empty(), "سند اتحفظ رغم مبلغ تخصيص غلط");

    save_voucher(&mut db, None, 1, "2026-12-05", 1, 11, 1, "1,000", "", &[(1, "1,000".to_string())]).unwrap();
    assert_eq!(db.person_tx[0].amount, 1000.0);
    assert_eq!(allocated_for(&db, 1, 1), 1000.0);
}

// ٦) دفتر قديم (من غير عمود النوع): الفتح بيضيفه ويستنتج النوع من السند
#[test]
fn old_books_get_the_invoice_kind_on_open() {
    let p = tmp("migrate").join("sahl_v2.db");
    let mut db = db_with_customer();
    save_voucher(&mut db, None, 1, "2026-12-05", 1, 11, 1, "400", "", &[(1, "400".to_string())]).unwrap();
    {
        let conn = open_db(p.to_str().unwrap()).unwrap();
        save_db(&conn, &db).unwrap();
        // نرجّع الجدول لشكله القديم: تخصيص برقم الفاتورة بس
        conn.execute("ALTER TABLE person_tx_allocs DROP COLUMN inv_kind", []).unwrap();
    }
    let conn = open_db(p.to_str().unwrap()).unwrap();
    let back = load_db(&conn).unwrap();
    assert_eq!(back.person_tx.len(), 1);
    assert_eq!(back.person_tx[0].allocs.len(), 1);
    // سند قبض (vkind = 1) → التخصيص على مبيعات (kind = 1)
    assert_eq!(back.person_tx[0].allocs[0].kind, 1);
    assert_eq!(allocated_for(&back, 1, 1), 400.0);
    assert_eq!(allocated_for(&back, 0, 1), 0.0);
}
