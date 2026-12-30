// اختبار: قيم «المركز المالي» القديمة بتتمسح من قاعدة البيانات نهائي عند فتح البرنامج،
// وباقي البيانات (زي الحساب الرئيسي) بتفضل زي ما هي.

use std::fs;
use std::path::PathBuf;

use baseet_core::db::open_db;
use rusqlite::params;

fn tmp_db(tag: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("baseet-recon-meta-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p.join("baseet.db")
}

fn count(conn: &rusqlite::Connection, key: &str) -> i64 {
    conn.query_row("SELECT COUNT(*) FROM meta WHERE key = ?1", params![key], |r| r.get(0))
        .unwrap()
}

#[test]
fn old_financial_center_values_are_deleted_on_open() {
    let path = tmp_db("main");
    let path_str = path.to_str().unwrap().to_string();

    // قاعدة فيها قيم المركز المالي القديمة زي ما كانت بتتخزن قبل شيل التبويب
    {
        let conn = open_db(&path_str).expect("إنشاء القاعدة");
        conn.execute(
            "INSERT INTO meta (key, value) VALUES ('recon', ?1)",
            params![r#"{"cash":1500,"prog_bank":200,"banks":[{"name":"بنك","amount":800}]}"#],
        )
        .unwrap();
        conn.execute("INSERT INTO meta (key, value) VALUES ('main_account', '1')", [])
            .unwrap();
        assert_eq!(count(&conn, "recon"), 1, "القيم ما اتكتبتش أصلًا");
    }

    // إعادة الفتح بتشغّل الترقية
    let conn = open_db(&path_str).expect("إعادة فتح القاعدة");
    assert_eq!(count(&conn, "recon"), 0, "قيم المركز المالي القديمة لسه في الملف");
    assert_eq!(count(&conn, "main_account"), 1, "الحساب الرئيسي اتمسح معاها");
}

// إعادة الفتح أكتر من مرة مش بتأثر على حاجة
#[test]
fn reopening_is_harmless() {
    let path = tmp_db("again");
    let path_str = path.to_str().unwrap().to_string();
    {
        let conn = open_db(&path_str).unwrap();
        conn.execute("INSERT INTO meta (key, value) VALUES ('version', '3')", [])
            .unwrap();
    }
    for _ in 0..3 {
        let conn = open_db(&path_str).unwrap();
        assert_eq!(count(&conn, "version"), 1);
        assert_eq!(count(&conn, "recon"), 0);
    }
}
