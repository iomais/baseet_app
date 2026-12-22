// اختبار: القفل النضيف عند الخروج بيفرّغ الـWAL في ملف القاعدة وبيمسح ملفات -wal و -shm،
// والبيانات بتفضل موجودة. ولو فيه اتصال تاني مفتوح، الخروج مبيتعلقش والبيانات آمنة.
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use baseet_core::db::{close_clean, load_db, open_db, save_db};
use baseet_core::model::{Db, Named};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sahl_close_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn wal(p: &PathBuf) -> PathBuf {
    PathBuf::from(format!("{}-wal", p.display()))
}
fn shm(p: &PathBuf) -> PathBuf {
    PathBuf::from(format!("{}-shm", p.display()))
}

fn base_db() -> Db {
    let mut db = Db::default();
    db.items.push(Named {
        id: 1,
        name: "صنف أ".to_string(),
        service: false,
        last_price: None,
        subs: vec![],
        person: None,
        opening: 0.0,
    });
    db
}

#[test]
fn clean_close_removes_wal_and_keeps_data() {
    let dir = tmp("basic");
    let path = dir.join("sahl_v2.db");
    let conn = open_db(path.to_str().unwrap()).unwrap();
    save_db(&conn, &base_db()).unwrap();
    assert!(wal(&path).exists(), "ملف -wal لازم يكون موجود قبل الإغلاق");
    assert!(shm(&path).exists(), "ملف -shm لازم يكون موجود قبل الإغلاق");

    let t = Instant::now();
    close_clean(&conn);
    let ms = t.elapsed().as_millis();
    drop(conn);

    assert!(!wal(&path).exists(), "ملف -wal لازم يختفي بعد الإغلاق النضيف");
    assert!(!shm(&path).exists(), "ملف -shm لازم يختفي بعد الإغلاق النضيف");

    // البيانات موجودة بعد ما نفتح من جديد
    let conn2 = open_db(path.to_str().unwrap()).unwrap();
    let db = load_db(&conn2).unwrap();
    assert!(db.items.iter().any(|i| i.name == "صنف أ"), "البيانات لازم تفضل موجودة");
    println!("وقت الإغلاق: {} مللي", ms);
}

#[test]
fn clean_close_with_second_connection_does_not_hang() {
    let dir = tmp("second");
    let path = dir.join("sahl_v2.db");
    let conn = open_db(path.to_str().unwrap()).unwrap();
    save_db(&conn, &base_db()).unwrap();
    // نسخة تانية مفتوحة على نفس القاعدة
    let other = rusqlite::Connection::open(path.to_str().unwrap()).unwrap();
    let n: i64 = other
        .query_row("SELECT COUNT(*) FROM items", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1);

    let t = Instant::now();
    close_clean(&conn);
    let ms = t.elapsed().as_millis();
    assert!(ms < 2000, "الإغلاق مبيستناش: {} مللي", ms);

    // البيانات سليمة بعد كده
    let conn3 = open_db(path.to_str().unwrap()).unwrap();
    assert!(load_db(&conn3).unwrap().items.iter().any(|i| i.name == "صنف أ"));
    drop(other);
    println!("وقت الإغلاق مع اتصال تاني: {} مللي", ms);
}

#[test]
fn close_twice_is_harmless() {
    let dir = tmp("twice");
    let path = dir.join("sahl_v2.db");
    let conn = open_db(path.to_str().unwrap()).unwrap();
    save_db(&conn, &base_db()).unwrap();
    close_clean(&conn);
    close_clean(&conn);
    let conn2 = open_db(path.to_str().unwrap()).unwrap();
    assert!(load_db(&conn2).unwrap().items.iter().any(|i| i.name == "صنف أ"));
}

// نفس مسار البرنامج: Store حقيقي، تغيير حقيقي على القرص، وبعدها close_db
// (اللي البرنامج بينداها عند الخروج) — ملفات -wal و -shm بتختفي والتغيير بيفضل.
#[test]
fn store_close_removes_wal_after_a_real_change() {
    use baseet_core::store::Store;

    // Store::open بيبني المسارات من مجلد ملف التشغيل، وده مجلد الاختبار نفسه
    // (وملفات القاعدة بقت جوه مجلد database)
    let dir = std::env::current_exe().unwrap().parent().unwrap().to_path_buf();
    let path = baseet_core::paths::db_path();
    for p in [&path, &wal(&path), &shm(&path)] {
        let _ = fs::remove_file(p);
    }
    let _ = dir;

    let mut store = Store::open().unwrap();
    store.add("items", "صنف اختبار الإغلاق").unwrap();
    assert!(wal(&path).exists(), "بعد الحفظ لازم يبقى فيه -wal");
    assert!(shm(&path).exists(), "بعد الحفظ لازم يبقى فيه -shm");

    let t = Instant::now();
    store.close_db();
    let ms = t.elapsed().as_millis();
    drop(store);

    assert!(!wal(&path).exists(), "ملف -wal لازم يختفي بعد close_db");
    assert!(!shm(&path).exists(), "ملف -shm لازم يختفي بعد close_db");

    let conn = open_db(path.to_str().unwrap()).unwrap();
    let db = load_db(&conn).unwrap();
    assert!(
        db.items.iter().any(|i| i.name == "صنف اختبار الإغلاق"),
        "التغيير لازم يكون في ملف القاعدة نفسه"
    );
    println!("وقت close_db على Store حقيقي: {} مللي", ms);

    for p in [&path, &wal(&path), &shm(&path)] {
        let _ = fs::remove_file(p);
    }
    let _ = fs::remove_dir_all(baseet_core::paths::db_paths().dir.clone());
}
