// اختبار: زر الانتقال لفاتورة برقمها (seek_no) — بيروح للفاتورة في نفس النوع،
// ولو مش موجودة بيدوّر في النوع التاني، ولو مش موجودة خالص بيرجّع رسالة
use baseet_core::invoice::InvSession;
use baseet_core::model::{Db, Invoice, Line};

fn inv(kind: u8, no: u32) -> Invoice {
    Invoice {
        kind,
        no,
        date: "2026-12-01".to_string(),
        account: None,
        sub: None,
        treasury: None,
        notes: String::new(),
        credit: false,
        lines: vec![Line {
            item: 1,
            qty: 1.0,
            price: 10.0,
        }],
        saved: true,
        draft: false,
    }
}

fn db_with_invoices() -> Db {
    let mut db = Db::default();
    db.invoices.push(inv(0, 1));
    db.invoices.push(inv(0, 2));
    db.invoices.push(inv(0, 3));
    db.invoices.push(inv(1, 7));
    db.invoices.push(inv(1, 8));
    db
}

// الرقم الموجود في نفس النوع: بينتقل له من غير ما يغيّر النوع
#[test]
fn seek_no_finds_the_invoice_in_the_same_kind() {
    let mut db = db_with_invoices();
    let mut s = InvSession::open(&mut db, "2026-12-19");
    assert_eq!(s.kind, 0, "الفاتورة بتبدأ على الشراء");

    s.seek_no(&mut db, 2).expect("فاتورة الشراء رقم 2 موجودة");

    let v = s.view(&db);
    assert_eq!(v.kind, 0);
    assert_eq!(v.no, 2);
}

// الرقم مش في النوع اللي إحنا فيه: بيدوّر في النوع التاني وينتقل له
#[test]
fn seek_no_jumps_to_the_other_kind() {
    let mut db = db_with_invoices();
    let mut s = InvSession::open(&mut db, "2026-12-19");

    s.seek_no(&mut db, 8).expect("فاتورة البيع رقم 8 موجودة");

    let v = s.view(&db);
    assert_eq!(v.kind, 1, "اتحوّل لتبويب البيع");
    assert_eq!(v.no, 8);
    assert_eq!(s.kind, 1);
}

// رقم مش موجود خالص: رسالة فيها الرقم، والفاتورة اللي كانت مفتوحة ما بتتغيّرش
#[test]
fn seek_no_reports_a_missing_number_and_stays_put() {
    let mut db = db_with_invoices();
    let mut s = InvSession::open(&mut db, "2026-12-19");
    s.seek_no(&mut db, 2).expect("فاتورة 2");
    let before = s.view(&db).no;

    let err = s.seek_no(&mut db, 99).expect_err("99 مش موجودة");
    assert!(err.contains("99"), "الرسالة فيها الرقم: {err}");

    let after = s.view(&db);
    assert_eq!(after.no, before, "الفاتورة زي ما هي بعد المحاولة الفاشلة");
    assert_eq!(after.kind, 0);
}
