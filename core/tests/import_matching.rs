// استيراد داتا matching الحقيقية مرة واحدة والتحقق إن الأرقام مطابقة بالقرش.
use sahl_core::import;
use sahl_core::model::Db;

fn file() -> String {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/hesabat_data.json");
    std::fs::read_to_string(&p).expect("ملف الداتا")
}

#[test]
fn import_real_matching_data_and_verify() {
    let data = import::parse(&file()).expect("قراءة");
    let mut db = Db::default();
    let rep = import::apply(&mut db, &data);
    let rep = import::verify(&db, &data, rep);
    assert!(rep.ok, "التحقق فشل: {}", rep.message);
    assert_eq!(rep.traders, 4);
    assert_eq!(rep.rows, 139);
    assert_eq!(rep.daily_rows, 42);
    assert_eq!(rep.annual_months, 5);
    assert!((rep.dues - 2650.0).abs() < 0.005, "المستحقات {}", rep.dues);
    assert!((rep.net + 810.0).abs() < 0.005, "الصافي {}", rep.net);
}

#[test]
fn import_then_reload_keeps_the_same_numbers() {
    let data = import::parse(&file()).expect("قراءة");
    let mut db = Db::default();
    let rep = import::apply(&mut db, &data);
    assert!(import::verify(&db, &data, rep.clone()).ok);

    // حفظ وقراءة تاني من قاعدة بيانات حقيقية
    let dir = std::env::temp_dir().join(format!("sahl_import_test_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("sahl_v2.db");
    let _ = std::fs::remove_file(&path);
    let conn = sahl_core::db::open_db(path.to_str().unwrap()).expect("فتح");
    sahl_core::db::save_db(&conn, &db).expect("حفظ");
    let back = sahl_core::db::load_db(&conn).expect("قراءة");
    assert_eq!(back.trader_rows.len(), db.trader_rows.len());
    assert_eq!(back.slaughter_daily.len(), db.slaughter_daily.len());
    assert_eq!(back.slaughter_annual.len(), db.slaughter_annual.len());
    let t1 = sahl_core::recon::totals(&db);
    let t2 = sahl_core::recon::totals(&back);
    assert!((t1.dues - t2.dues).abs() < 0.005, "المستحقات بعد إعادة القراءة {} بدل {}", t2.dues, t1.dues);
    assert!((t1.net - t2.net).abs() < 0.005, "الصافي بعد إعادة القراءة");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ledger_shows_imported_rows_with_same_balance() {
    use sahl_core::ledger;
    let data = import::parse(&file()).expect("قراءة");
    let mut db = Db::default();
    let _ = import::apply(&mut db, &data);
    // حساب عيسي: الرصيد الكلي في الدفتر لازم يساوي رصيد المطابقة (−13,075 = له)
    let acc = db.accounts.iter().find(|a| a.name.contains("مورد")).unwrap().id;
    let sub = db
        .accounts
        .iter()
        .find(|a| a.id == acc)
        .unwrap()
        .subs
        .iter()
        .find(|s| s.name == "عيسي")
        .unwrap()
        .id;
    // شهر بعد آخر حركة = الرصيد الكلي
    let v = ledger::ledger(&db, acc, sub, "2027-12");
    assert!((v.balance + 13075.0).abs() < 0.005, "رصيد الدفتر: {}", v.balance);
    // وفيه سطور ظاهرة في ديسمبر
    let dec = ledger::ledger(&db, acc, sub, "2026-12");
    assert!(!dec.rows.is_empty(), "مفيش سطور في ديسمبر");
    assert!(dec.rows.iter().any(|r| r.source == "مستورد"), "مفيش سطر مستورد");
}
