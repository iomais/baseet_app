// اختبار: النسخة اليومية التلقائية، الاحتفاظ بآخر 30، ونسخة الأمان قبل الاسترجاع.
// كله على مجلد مؤقت — مفيش أي بيانات حقيقية.
use std::fs;
use std::path::PathBuf;

use baseet_core::backup;
use baseet_core::db::{load_db, open_db, save_db};
use baseet_core::model::{Db, Named};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sahl_bk_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn named(id: u32, name: &str, opening: f64) -> Named {
    Named {
        id,
        name: name.to_string(),
        service: false,
        last_price: None,
        subs: vec![],
        person: None,
        opening,
    }
}

// نسخة واحدة في اليوم، والنسخة بترجع البيانات القديمة زي ما كانت
#[test]
fn daily_backup_once_per_day_and_holds_old_data() {
    let root = tmp("daily");
    let db_file = root.join("sahl_v2.db");
    let conn = open_db(db_file.to_str().unwrap()).unwrap();
    let backups = root.join("backups");

    let mut db = Db::default();
    db.items.push(named(1, "تاجر أ", 10.0));
    save_db(&conn, &db).unwrap();

    let first = backup::daily(&conn, &backups, "2026-12-15").unwrap();
    assert!(first.is_some(), "أول نسخة في اليوم لازم تتعمل");
    assert!(backups.join("baseet-2026-12-15.db").exists());

    // نفس اليوم تاني: مفيش نسخة زيادة
    assert!(backup::daily(&conn, &backups, "2026-12-15").unwrap().is_none());

    // نغيّر البيانات بعد النسخة
    db.items[0].opening = 99.0;
    save_db(&conn, &db).unwrap();

    // النسخة لسه فيها القيمة القديمة (10) — يعني الاسترجاع هيرجّعها
    let src = rusqlite::Connection::open_with_flags(
        backups.join("baseet-2026-12-15.db"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let old = load_db(&src).unwrap();
    assert_eq!(old.items[0].opening, 10.0);

    let files = backup::list(&backups);
    assert_eq!(files.len(), 1, "نسخة واحدة بس في اليوم");
}

// بنحتفظ بآخر 30 نسخة يومية بس، وملفات تانية في المجلد مبتتمسحش
#[test]
fn keeps_last_thirty_daily_only() {
    let root = tmp("prune");
    let backups = root.join("backups");
    fs::create_dir_all(&backups).unwrap();
    // 33 يوم من 2026-01-01
    for d in 1..=33 {
        let name = format!("sahl_v2-2026-01-{:02}.db", d);
        fs::write(backups.join(name), b"x").unwrap();
    }
    fs::write(backups.join("ملف مهم.txt"), b"keep me").unwrap();

    let removed = backup::prune_daily(&backups, backup::KEEP_DAILY).unwrap();
    assert_eq!(removed.len(), 3);
    let left = backup::list(&backups);
    assert_eq!(left.len(), 30);
    // الأقدم اتشال، والأحدث فضل
    assert!(!backups.join("sahl_v2-2026-01-01.db").exists());
    assert!(backups.join("sahl_v2-2026-01-33.db").exists());
    assert!(backups.join("ملف مهم.txt").exists(), "مفيش لمس لأي ملف تاني");
}

// ملف نسخة قديم (قبل عمود الرصيد الافتتاحي) بيتقرا عادي، والرصيد يبقى صفر
#[test]
fn legacy_backup_without_opening_column_still_loads() {
    let root = tmp("legacy");
    let file = root.join("old.db");
    // قاعدة كاملة، بعدين نرجّع جدول الأصناف لشكله القديم (من غير opening)
    let conn = open_db(file.to_str().unwrap()).unwrap();
    conn.execute_batch(
        "DROP TABLE items;
         CREATE TABLE items (pos INTEGER NOT NULL, id INTEGER PRIMARY KEY, name TEXT NOT NULL,
             service INTEGER NOT NULL DEFAULT 0, last_price REAL);
         INSERT INTO items (pos, id, name, service, last_price) VALUES (0, 1, 'تاجر أ', 0, NULL);",
    )
    .unwrap();
    let db = load_db(&conn).unwrap();
    assert_eq!(db.items.len(), 1);
    assert_eq!(db.items[0].opening, 0.0);
}
