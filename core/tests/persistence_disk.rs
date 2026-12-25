// اختبارات الحفظ والتحميل على قاعدة ملف حقيقي (مش في الذاكرة):
//  1) تخصيص السند على فاتورة مفتوحة لازم يفضل بعد ما نقفل البرنامج ونفتحه تاني،
//     وإلا الفاتورة ترجع مفتوحة والسند يتحسب مرتين.
//  2) فشل قراءة جدول لازم يطلع خطأ ظاهر، مش قائمة فاضية — لأن أول حفظ بعد القائمة
//     الفاضية بيمسح الجدول من القرص.

use std::fs;
use std::path::PathBuf;

use baseet_core::db::{close_clean, load_db, open_db, save_db};
use baseet_core::model::{Alloc, Db, Invoice, Line, Named, Person};
use baseet_core::treasury::{allocated_for, save_voucher, voucher_detail};

fn tmp_db(tag: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    p.push(format!("baseet-disk-{}-{}-{}", tag, std::process::id(), n));
    fs::create_dir_all(&p).expect("مجلد الاختبار");
    p.join("baseet.db")
}

fn named(id: u32, name: &str) -> Named {
    Named { id, name: name.to_string(), service: false, last_price: None, subs: vec![], person: None, opening: 0.0 }
}

// عميل عليه فاتورة بيع آجلة 1000 على حساب فرعي
fn db_with_open_invoice() -> Db {
    let mut db = Db::default();
    db.persons.push(Person { id: 1, name: "عيسى".into(), employee: false, supplier: false, customer: true });
    let mut acc = named(1, "العملاء");
    let mut sub = named(11, "عيسى");
    sub.person = Some(1);
    acc.subs.push(sub);
    db.accounts.push(acc);
    db.treasuries.push(named(1, "درج النقدية"));
    db.invoices.push(Invoice {
        kind: 1,
        no: 1,
        date: "2026-12-01".to_string(),
        account: Some(1),
        sub: Some(11),
        treasury: None,
        notes: String::new(),
        credit: true,
        lines: vec![Line { item: 1, qty: 1.0, price: 1000.0 }],
        saved: true,
        draft: false,
    });
    db
}

#[test]
fn voucher_allocation_survives_closing_and_reopening() {
    let path = tmp_db("allocs");
    let mut db = db_with_open_invoice();
    // سند قبض 400 مخصص على الفاتورة رقم 1
    save_voucher(&mut db, None, 1, "2026-12-05", 1, 11, 1, "400", "دفعة من العميل", &[(1, "400".to_string())])
        .expect("حفظ السند");
    assert_eq!(db.person_tx[0].allocs, vec![Alloc { no: 1, kind: 1, amount: 400.0 }]);

    // الحفظ على ملف، وبعدين قفل نضيف وفتح من جديد (زي ما بيحصل لما البرنامج يتقفل)
    {
        let conn = open_db(path.to_str().unwrap()).expect("فتح القاعدة");
        save_db(&conn, &db).expect("الحفظ على القرص");
        close_clean(&conn);
    }
    let conn = open_db(path.to_str().unwrap()).expect("إعادة الفتح");
    let back = load_db(&conn).expect("التحميل من القرص");

    assert_eq!(back.person_tx.len(), 1, "السند لازم يفضل موجود");
    assert_eq!(
        back.person_tx[0].allocs,
        vec![Alloc { no: 1, kind: 1, amount: 400.0 }],
        "تخصيص السند على الفاتورة لازم يرجع زي ما اتحفظ"
    );
    assert_eq!(allocated_for(&back, 1, 1), 400.0, "المخصص للفاتورة بعد إعادة الفتح");
    // المتبقي على الفاتورة بعد إعادة الفتح = 1000 − 400
    let open = baseet_core::treasury::open_invoices(&back, 1, 11, 1, None);
    assert_eq!(open.len(), 1, "الفاتورة لسه مفتوحة");
    assert_eq!(open[0].remaining, 600.0, "المتبقي بعد إعادة الفتح");
    let dto = voucher_detail(&back, 1).expect("بيانات السند");
    assert_eq!(dto.allocs.len(), 1);
    assert_eq!(dto.allocs[0].no, 1);

    // الحفظ التاني (بعد إعادة الفتح) ما يضاعفش التخصيص ولا يمسحه
    {
        let conn2 = open_db(path.to_str().unwrap()).expect("فتح تاني");
        save_db(&conn2, &back).expect("حفظ تاني");
        close_clean(&conn2);
    }
    let conn3 = open_db(path.to_str().unwrap()).expect("فتح تالت");
    let again = load_db(&conn3).expect("تحميل تاني");
    assert_eq!(again.person_tx[0].allocs, vec![Alloc { no: 1, kind: 1, amount: 400.0 }]);

    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn unreadable_person_tx_is_an_error_not_an_empty_list() {
    let path = tmp_db("broken-person-tx");
    {
        let conn = open_db(path.to_str().unwrap()).expect("فتح القاعدة");
        save_db(&conn, &db_with_open_invoice()).expect("حفظ أولي");
        conn.execute_batch("DROP TABLE person_tx").expect("كسر الجدول");
        close_clean(&conn);
    }
    // فتح مباشر من غير init_schema (زي استيراد ملف قاعدة موجود): الجدول مفقود
    let conn = rusqlite::Connection::open(&path).expect("فتح مباشر");
    assert!(load_db(&conn).is_err(), "فشل قراءة person_tx لازم يطلع خطأ");

    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn unreadable_persons_is_an_error_not_an_empty_list() {
    let path = tmp_db("broken-persons");
    {
        let conn = open_db(path.to_str().unwrap()).expect("فتح القاعدة");
        save_db(&conn, &db_with_open_invoice()).expect("حفظ أولي");
        conn.execute_batch("DROP TABLE persons").expect("كسر الجدول");
        close_clean(&conn);
    }
    let conn = rusqlite::Connection::open(&path).expect("فتح مباشر");
    assert!(load_db(&conn).is_err(), "فشل قراءة persons لازم يطلع خطأ");

    let _ = fs::remove_dir_all(path.parent().unwrap());
}

// جدول التخصيص مش موجود في قاعدة قديمة: التحميل ينجح والتخصيص فاضي (مفيش تخصيص محفوظ أصلًا)
#[test]
fn old_database_without_allocs_table_still_opens() {
    let path = tmp_db("old-no-allocs");
    {
        let conn = open_db(path.to_str().unwrap()).expect("فتح القاعدة");
        save_db(&conn, &db_with_open_invoice()).expect("حفظ أولي");
        conn.execute_batch("DROP TABLE person_tx_allocs").expect("مسح جدول التخصيص");
        close_clean(&conn);
    }
    // من غير init_schema (زي استيراد ملف قاعدة قديم)
    let conn = rusqlite::Connection::open(&path).expect("فتح مباشر");
    let back = load_db(&conn).expect("قاعدة قديمة تتقرا");
    assert_eq!(back.persons.len(), 1);
    assert!(back.person_tx.is_empty());

    let _ = fs::remove_dir_all(path.parent().unwrap());
}
