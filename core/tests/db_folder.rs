// اختبار: ملفات قواعد البيانات بتتنقل لمجلد database أول مرة، والقديم بيتشال بعد التحقق،
// والملفات الأصلية مابتضيعش لو حصلت مشكلة. وكمان ملف الإعدادات القديم بيتشال.
use std::fs;
use std::path::PathBuf;

use baseet_core::db::{load_db, open_db, save_db};
use baseet_core::model::{Db, Named};
use baseet_core::paths::{migrate_db_dir_at, DB_DIR, DB_FILE, MATCHING_DB_FILE};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sahl_dbfolder_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn base_db() -> Db {
    let mut db = Db::default();
    db.items.push(Named {
        id: 1,
        name: "صنف القاعدة".to_string(),
        service: false,
        last_price: None,
        subs: vec![],
        person: None,
        opening: 0.0,
    });
    db
}

// قاعدة حقيقية في المسار المطلوب (بنسيب اتصال مفتوح شوية عشان ملفات -wal/-shm تتكوّن)
fn make_db(path: &PathBuf) {
    let conn = open_db(path.to_str().unwrap()).unwrap();
    save_db(&conn, &base_db()).unwrap();
    drop(conn);
}

#[test]
fn moves_everything_into_database_folder_and_clears_the_root() {
    let root = tmp("move");
    let legacy_db = root.join(DB_FILE);
    make_db(&legacy_db);
    let legacy_matching = root.join(MATCHING_DB_FILE);
    fs::write(&legacy_matching, "matching").unwrap();

    let paths = migrate_db_dir_at(&root);
    assert!(paths.moved, "المفروض النقل حصل: {}", paths.warning);
    assert_eq!(paths.db, root.join(DB_DIR).join(DB_FILE));
    assert_eq!(paths.matching, root.join(DB_DIR).join(MATCHING_DB_FILE));

    // كل الملفات بقت جوه database، ومفيش حاجة في الجذر
    assert!(paths.db.is_file());
    assert!(paths.matching.is_file());
    assert!(!legacy_db.exists(), "قاعدة البيانات القديمة لسه في الجذر");
    assert!(!legacy_matching.exists(), "ذاكرة matching القديمة لسه في الجذر");

    // البيانات سليمة في المكان الجديد
    let conn = open_db(paths.db.to_str().unwrap()).unwrap();
    let db = load_db(&conn).unwrap();
    assert!(db.items.iter().any(|i| i.name == "صنف القاعدة"));

    // نسخة أمان موجودة قبل النقل
    let backups: Vec<_> = fs::read_dir(root.join("backups"))
        .unwrap()
        .filter_map(|e| e.ok())
        .collect();
    assert!(!backups.is_empty(), "لازم تكون فيه نسخة أمان قبل النقل");
}

#[test]
fn new_copy_wins_and_the_old_one_is_renamed_not_deleted() {
    let root = tmp("both");
    make_db(&root.join(DB_FILE));
    fs::create_dir_all(root.join(DB_DIR)).unwrap();
    make_db(&root.join(DB_DIR).join(DB_FILE));

    let paths = migrate_db_dir_at(&root);
    assert!(!paths.moved);
    assert_eq!(paths.db, root.join(DB_DIR).join(DB_FILE));
    // القديمة اتغيّرت تسميتها ولسه موجودة
    let old: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.starts_with(&format!("{}.old-", DB_FILE)))
        .collect();
    assert_eq!(old.len(), 1, "النسخة القديمة لازم تتغيّر تسميتها وتفضل موجودة");
    assert!(!root.join(DB_FILE).exists());
}

#[test]
fn failure_keeps_the_old_place_and_never_loses_the_file() {
    let root = tmp("fail");
    let legacy_db = root.join(DB_FILE);
    make_db(&legacy_db);
    // مجلد database مش ممكن يتعمل (فيه ملف بنفس الاسم)
    fs::write(root.join(DB_DIR), "not a dir").unwrap();

    let paths = migrate_db_dir_at(&root);
    assert!(!paths.moved);
    assert_eq!(paths.db, legacy_db, "لازم يشتغل من المكان القديم");
    assert!(paths.db.is_file(), "قاعدة البيانات الأصلية مالهاش تلف");
    assert!(!paths.warning.is_empty(), "لازم يبقى فيه تحذير واضح");
}

// ملف الإعدادات القديم: كلمة المرور بتتنقل للقاعدة والملف بيتنضف منها (لسه موجود)
#[test]
fn legacy_settings_password_moves_to_db_and_file_is_trimmed() {
    let root = tmp("settings");
    let settings = root.join("sahl_v2_settings.json");
    fs::write(
        &settings,
        r#"{"export_dir":"D:\\x","import_dir":"D:\\y","auth":{"admin_hash":"h","admin_set":true}}"#,
    )
    .unwrap();
    let db_path = root.join("app.db");
    let matching = root.join("matching.db");
    let conn = open_db(db_path.to_str().unwrap()).unwrap();

    let report = baseet_core::settings::migrate_settings_into_db_at(&conn, &settings, &matching).unwrap();
    assert!(report.auth_moved, "كلمة المرور لازم تتنقل للقاعدة");
    assert!(report.json_cleaned, "ملف الإعدادات لازم يتنضف");
    assert!(settings.exists(), "ملف الإعدادات بيفضل موجود");
    let left = fs::read_to_string(&settings).unwrap();
    assert!(!left.contains("admin_hash"), "كلمة المرور لسه مكتوبة في الملف: {}", left);

    // وكلمة المرور وصلت فعلًا
    let auth = baseet_core::db::load_auth(&conn).unwrap();
    assert_eq!(auth.admin_hash, "h");
}

// النسخة الحالية عند المستخدم: الأسماء القديمة جوه مجلد database بتتحول للأسماء الجديدة
#[test]
fn old_names_inside_database_are_renamed() {
    let root = tmp("rename");
    let dir = root.join(DB_DIR);
    fs::create_dir_all(&dir).unwrap();
    let old_db = dir.join("sahl_v2.db");
    make_db(&old_db);
    let old_match = dir.join("sahl_v2_matching.db");
    fs::write(&old_match, "matching").unwrap();

    let paths = migrate_db_dir_at(&root);
    assert_eq!(paths.db, dir.join(DB_FILE), "المسار الجديد: {}", paths.warning);
    assert_eq!(paths.matching, dir.join(MATCHING_DB_FILE));
    assert!(paths.db.is_file());
    assert!(paths.matching.is_file());
    assert!(!old_db.exists(), "الاسم القديم لسه موجود");
    assert!(!old_match.exists(), "اسم matching القديم لسه موجود");

    let conn = open_db(paths.db.to_str().unwrap()).unwrap();
    assert!(load_db(&conn).unwrap().items.iter().any(|i| i.name == "صنف القاعدة"));
}
