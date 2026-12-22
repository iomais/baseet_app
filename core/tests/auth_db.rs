// كلمات المرور في قاعدة البيانات (جدول auth) وذاكرة استيراد matching في ملفها،
// والترحيل من ملف الإعدادات القديم.

use std::fs;
use std::path::PathBuf;

use baseet_core::auth::{hash_password, verify_password};
use baseet_core::db::{load_auth, open_db, save_auth, save_db};
use baseet_core::matching_db;
use baseet_core::model::Db;
use baseet_core::settings::{
    load_settings_file_at, migrate_settings_into_db_at, save_settings_file_at, Auth, MatchingImport,
    SeenDay, Settings,
};

fn tmp_dir(tag: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    p.push(format!("baseet-test-{}-{}-{}", tag, std::process::id(), n));
    fs::create_dir_all(&p).expect("مجلد الاختبار");
    p
}

// قاعدة بيانات فاضية + مسارات الملفات اللي بنختبرها
struct Fixture {
    dir: PathBuf,
    db: PathBuf,
    settings: PathBuf,
    matching: PathBuf,
}

impl Fixture {
    fn new(tag: &str) -> Self {
        let dir = tmp_dir(tag);
        let f = Fixture {
            db: dir.join("sahl_v2.db"),
            settings: dir.join("sahl_v2_settings.json"),
            matching: dir.join("sahl_v2_matching.db"),
            dir,
        };
        // قاعدة البيانات بتتفتح مرة عشان الجداول تتعمل
        drop(open_db(f.db.to_str().unwrap()).expect("قاعدة البيانات"));
        f
    }
}

fn legacy_json(admin: &str, viewer: &str, admin_set: bool, viewer_set: bool) -> String {
    format!(
        r#"{{
  "export_dir": "/old/export",
  "import_dir": "/old/import",
  "matching_import": {{
    "at": "2026-12-18 22:00",
    "file": "hesabat_data.json",
    "seen": ["buy|2026-09-22", "sale|2026-09-22"],
    "opened": true,
    "days": [
      {{"key": "buy|2026-09-22", "sheep": 5.0, "goats": 2.0, "cows": 0.0,
        "sheep_total": 300000.0, "goats_total": 60000.0, "cows_total": 0.0, "total": 360000.0}}
    ]
  }},
  "auth": {{
    "admin_hash": "{}",
    "admin_set": {},
    "admin_off": false,
    "viewer_hash": "{}",
    "viewer_set": {}
  }}
}}"#,
        admin, admin_set, viewer, viewer_set
    )
}

// ====================== الجدول ======================

#[test]
fn fresh_database_has_the_two_roles_and_no_password() {
    let f = Fixture::new("fresh");
    let conn = open_db(f.db.to_str().unwrap()).expect("قاعدة البيانات");
    let a = load_auth(&conn).expect("قراءة الحسابين");
    assert!(!a.admin_set);
    assert!(a.admin_hash.is_empty());
    assert!(!a.admin_off);
    assert!(!a.viewer_set);
    assert!(a.viewer_hash.is_empty());

    // الأدوار موجودة بالنص ده بالظبط، عشان أداة الريسيت الخارجية تلاقيها
    let mut st = conn.prepare("SELECT role FROM auth ORDER BY role").unwrap();
    let roles: Vec<String> = st
        .query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(roles, vec!["admin".to_string(), "viewer".to_string()]);
}

#[test]
fn auth_roundtrip_keeps_the_password_working() {
    let f = Fixture::new("roundtrip");
    let conn = open_db(f.db.to_str().unwrap()).expect("قاعدة البيانات");
    let mut a = load_auth(&conn).unwrap();
    a.admin_hash = hash_password("abc123");
    a.admin_set = true;
    save_auth(&conn, &a).expect("حفظ");

    let back = load_auth(&conn).unwrap();
    assert!(back.admin_set);
    assert!(verify_password(&back.admin_hash, "abc123"));
    assert!(!verify_password(&back.admin_hash, "abc124"));
    // الدور التاني ما اتلمسش
    assert!(!back.viewer_set);
}

// الحفظ العادي للبيانات بيمسح جدول meta ويكتبه من الأول — لازم ما يلمسش auth
#[test]
fn saving_data_does_not_touch_the_password() {
    let f = Fixture::new("save-db");
    let conn = open_db(f.db.to_str().unwrap()).expect("قاعدة البيانات");
    let mut a = load_auth(&conn).unwrap();
    a.admin_hash = hash_password("abc123");
    a.admin_set = true;
    save_auth(&conn, &a).unwrap();

    let mut db = Db::default();
    db.version = 8;
    save_db(&conn, &db).expect("حفظ البيانات");

    let back = load_auth(&conn).unwrap();
    assert!(back.admin_set, "كلمة المرور فضلت بعد حفظ البيانات");
    assert!(verify_password(&back.admin_hash, "abc123"));
}

// بصمة مكتوبة من أداة خارجية من غير أعلام: بتتحسب «كلمة مرور متعيّنة»
#[test]
fn hash_without_flags_counts_as_set() {
    let f = Fixture::new("hash-only");
    let conn = open_db(f.db.to_str().unwrap()).expect("قاعدة البيانات");
    conn.execute(
        "UPDATE auth SET hash = ?1 WHERE role = 'admin'",
        [hash_password("xyz789")],
    )
    .unwrap();
    let a = load_auth(&conn).unwrap();
    assert!(a.admin_set);
    assert!(verify_password(&a.admin_hash, "xyz789"));
}

// ====================== الترحيل ======================

#[test]
fn migration_moves_password_and_matching_then_cleans_the_json() {
    let f = Fixture::new("migrate");
    let admin = hash_password("abc123");
    fs::write(
        &f.settings,
        legacy_json(&admin, "", true, false),
    )
    .unwrap();

    let conn = open_db(f.db.to_str().unwrap()).expect("قاعدة البيانات");
    let report = migrate_settings_into_db_at(&conn, &f.settings, &f.matching).expect("الترحيل");
    assert!(report.auth_moved);
    assert!(report.matching_moved);
    assert!(report.json_cleaned);
    assert!(report.warning.is_empty());

    // كلمة المرور القديمة لسه شغالة، والبصمة اتكتبت في القاعدة
    let a = load_auth(&conn).unwrap();
    assert!(a.admin_set && !a.admin_off);
    assert_eq!(a.admin_hash, admin);
    assert!(verify_password(&a.admin_hash, "abc123"));

    // ذاكرة الاستيراد بقت في ملفها المستقل بنفس الأيام والأرقام
    let mi = matching_db::load_file(&f.matching)
        .expect("قراءة الملف")
        .expect("فيه تتبّع");
    assert_eq!(mi.file, "hesabat_data.json");
    assert_eq!(mi.seen, vec!["buy|2026-09-22", "sale|2026-09-22"]);
    assert!(mi.opened);
    assert_eq!(mi.days.len(), 1);
    assert_eq!(mi.days[0].sheep, 5.0);

    // ملف الإعدادات بقى فيه المسارات بس: مفيش كلمة مرور ولا تتبّع
    let text = fs::read_to_string(&f.settings).unwrap();
    assert!(!text.contains("hash"), "مفيش بصمة في الملف: {}", text);
    assert!(!text.contains("matching_import"), "مفيش تتبّع في الملف: {}", text);
    assert!(!text.contains("seen"), "مفيش أيام في الملف: {}", text);
    let s = load_settings_file_at(&f.settings);
    assert_eq!(s.export_dir.as_deref(), Some("/old/export"));
    assert_eq!(s.import_dir.as_deref(), Some("/old/import"));
}

#[test]
fn migration_twice_is_harmless() {
    let f = Fixture::new("twice");
    fs::write(&f.settings, legacy_json(&hash_password("abc123"), "", true, false)).unwrap();
    let conn = open_db(f.db.to_str().unwrap()).expect("قاعدة البيانات");
    migrate_settings_into_db_at(&conn, &f.settings, &f.matching).unwrap();
    let first = load_auth(&conn).unwrap();
    let first_mi = matching_db::load_file(&f.matching).unwrap();

    // الملف بقى نضيف، فالتاني مالوش حاجة يعملها
    let again = migrate_settings_into_db_at(&conn, &f.settings, &f.matching).unwrap();
    assert!(!again.moved_anything());
    let second = load_auth(&conn).unwrap();
    assert_eq!(first.admin_hash, second.admin_hash);
    assert_eq!(first_mi, matching_db::load_file(&f.matching).unwrap());
}

// لو كلمة المرور اتغيرت في البرنامج بعد الترحيل، والملف القديم لسه مكانه:
// القاعدة هي اللي تكسب، مفيش رجوع لكلمة مرور قديمة
#[test]
fn migration_never_overwrites_a_newer_password() {
    let f = Fixture::new("newer");
    let conn = open_db(f.db.to_str().unwrap()).expect("قاعدة البيانات");
    // القاعدة: كلمة المرور الجديدة
    let mut a = load_auth(&conn).unwrap();
    a.admin_hash = hash_password("new111");
    a.admin_set = true;
    save_auth(&conn, &a).unwrap();
    // ملف قديم: كلمة المرور القديمة
    fs::write(&f.settings, legacy_json(&hash_password("old111"), "", true, false)).unwrap();

    migrate_settings_into_db_at(&conn, &f.settings, &f.matching).unwrap();
    let back = load_auth(&conn).unwrap();
    assert!(verify_password(&back.admin_hash, "new111"), "الجديدة فضلت شغالة");
    assert!(!verify_password(&back.admin_hash, "old111"), "القديمة ما رجعتش");
    // والملف القديم اتنضف برضه عشان ما يفضلش فيه سر
    assert!(!fs::read_to_string(&f.settings).unwrap().contains("hash"));
}

// التثبيت الجديد: مفيش ملف إعدادات خالص
#[test]
fn fresh_install_without_settings_file() {
    let f = Fixture::new("nojson");
    let conn = open_db(f.db.to_str().unwrap()).expect("قاعدة البيانات");
    let report = migrate_settings_into_db_at(&conn, &f.settings, &f.matching).unwrap();
    assert!(!report.moved_anything());
    assert!(report.warning.is_empty());
    let a = load_auth(&conn).unwrap();
    assert!(!a.admin_set && !a.viewer_set);
}

// ملف إعدادات تالف والقاعدة فيها كلمة مرور: البرنامج يفتح ويكمّل، والملف يتساب
#[test]
fn corrupt_json_with_db_password_is_only_a_warning() {
    let f = Fixture::new("corrupt-ok");
    let conn = open_db(f.db.to_str().unwrap()).expect("قاعدة البيانات");
    let mut a = load_auth(&conn).unwrap();
    a.admin_hash = hash_password("abc123");
    a.admin_set = true;
    save_auth(&conn, &a).unwrap();
    fs::write(&f.settings, "{ ده مش JSON").unwrap();

    let report = migrate_settings_into_db_at(&conn, &f.settings, &f.matching).expect("مش خطأ قاتل");
    assert!(!report.warning.is_empty());
    assert_eq!(fs::read_to_string(&f.settings).unwrap(), "{ ده مش JSON");
    assert!(verify_password(&load_auth(&conn).unwrap().admin_hash, "abc123"));
}

// ملف إعدادات تالف ومفيش كلمة مرور في القاعدة: خطأ واضح بدل ما يفتح مقفول في سكوت
#[test]
fn corrupt_json_without_db_password_is_an_error() {
    let f = Fixture::new("corrupt-bad");
    fs::write(&f.settings, "null").unwrap();
    let conn = open_db(f.db.to_str().unwrap()).expect("قاعدة البيانات");
    let r = migrate_settings_into_db_at(&conn, &f.settings, &f.matching);
    assert!(r.is_err());
}

// ====================== ملف ذاكرة الاستيراد ======================

#[test]
fn matching_file_roundtrip_and_clear() {
    let f = Fixture::new("mi");
    assert!(matching_db::load_file(&f.matching).unwrap().is_none());
    let mi = MatchingImport {
        at: "2026-12-19 10:00".to_string(),
        file: "matching.json".to_string(),
        seen: vec!["buy|2026-12-01".to_string()],
        opened: true,
        days: vec![SeenDay {
            key: "buy|2026-12-01".to_string(),
            sheep: 3.0,
            goats: 1.0,
            cows: 0.0,
            sheep_total: 180000.0,
            goats_total: 30000.0,
            cows_total: 0.0,
            total: 210000.0,
        }],
    };
    matching_db::save_file(&f.matching, &mi).unwrap();
    assert_eq!(matching_db::load_file(&f.matching).unwrap(), Some(mi));

    // ملف تاني جنبه ما بيتأثرش (كل حالة في ملفها)
    assert!(matching_db::load_file(&f.dir.join("other.db")).unwrap().is_none());

    matching_db::clear_file(&f.matching).unwrap();
    assert!(matching_db::load_file(&f.matching).unwrap().is_none());
}

// لو الترحيل فشل في نصه (الملف مش قابل للكتابة)، ملف الإعدادات بيفضل فيه كلمة المرور
#[test]
fn failed_matching_write_keeps_the_settings_file() {
    let f = Fixture::new("bad-matching");
    let admin = hash_password("abc123");
    let json = legacy_json(&admin, "", true, false);
    fs::write(&f.settings, &json).unwrap();
    let conn = open_db(f.db.to_str().unwrap()).expect("قاعدة البيانات");
    // مسار ذاكرة الاستيراد جوه مجلد مش موجود = مستحيل يتكتب
    let bad = f.dir.join("مش-موجود").join("sahl_v2_matching.db");
    let r = migrate_settings_into_db_at(&conn, &f.settings, &bad);
    assert!(r.is_err());
    // الملف زي ما هو، فالكلمة لسه فيه والفتحة الجاية تحاول تاني
    assert_eq!(fs::read_to_string(&f.settings).unwrap(), json);
}

// الأداة الخارجية بتكتب البصمة والأعلام في سطر واحد: الدخول يشتغل على طول
#[test]
fn external_reset_row_is_usable() {
    let f = Fixture::new("reset");
    let conn = open_db(f.db.to_str().unwrap()).expect("قاعدة البيانات");
    // نفس اللي هتعمله أداة الريسيت
    conn.execute(
        "UPDATE auth SET hash = ?1, is_set = 1, is_off = 0 WHERE role = 'admin'",
        [hash_password("new999")],
    )
    .unwrap();
    let a = load_auth(&conn).unwrap();
    assert!(a.admin_set && !a.admin_off);
    assert!(verify_password(&a.admin_hash, "new999"));

    // وحساب العرض كذلك
    conn.execute(
        "UPDATE auth SET hash = ?1, is_set = 1 WHERE role = 'viewer'",
        [hash_password("view11")],
    )
    .unwrap();
    let a: Auth = load_auth(&conn).unwrap();
    assert!(a.viewer_set);
    assert!(verify_password(&a.viewer_hash, "view11"));
}

// ملف الإعدادات الجديد (مسارات بس) بيتقري ويكتب زي ما هو
#[test]
fn settings_file_keeps_only_the_paths() {
    let f = Fixture::new("paths");
    let s = Settings {
        export_dir: Some("D:\\تصدير".to_string()),
        import_dir: None,
        theme: None,
    };
    save_settings_file_at(&f.settings, &s).unwrap();
    let back = load_settings_file_at(&f.settings);
    assert_eq!(back.export_dir, s.export_dir);
    assert_eq!(back.import_dir, None);
}

// نفس البصمة اللي بيطلعها كود البايثون المكتوب في docs/password-reset.md
// (ملح ثابت 0123456789abcdef، كلمة المرور abc123). لو الخوارزمية اتغيرت،
// الأداة الخارجية هتكتب بصمة البرنامج ما يقبلهاش — الاختبار ده بيقفل الباب ده.
#[test]
fn documented_python_hash_is_accepted() {
    let from_docs = "v1$0123456789abcdef$659c2df7b8976d3ecad95be2e87277ee623fc01c7176c97000f4749f988434e5";
    assert!(verify_password(from_docs, "abc123"));
    assert!(!verify_password(from_docs, "abc124"));
    // والبصمة اللي البرنامج بيعملها بتتقري بنفس الصيغة
    let ours = hash_password("abc123");
    assert!(verify_password(&ours, "abc123"));
    assert_eq!(ours.split('$').count(), 3);
}

// الفتح الحقيقي للبرنامج (Store::open) على تثبيت قديم موجود:
// الملف القديم فيه كلمة المرور وتتبّع الاستيراد، وبعد الفتح الكلمة القديمة
// لازم تشتغل من القاعدة، والتتبّع يبقى في ملفه، والملف يتنضف.
// (بنستخدم مجلد ملف الاختبار نفسه، لأن Store::open بياخد مجلد ملف التشغيل.)
#[test]
fn store_open_keeps_an_existing_password_working() {
    use baseet_core::model::Named;

    let dir = std::env::current_exe()
        .expect("مسار الاختبار")
        .parent()
        .expect("مجلد الاختبار")
        .to_path_buf();
    let settings = dir.join("sahl_v2_settings.json");
    let db = dir.join("sahl_v2.db");
    let matching = dir.join("sahl_v2_matching.db");
    // ملف الإعدادات الجديد كمان: أي بقايا من تشغيل سابق تمنع الترحيل
    let new_settings = dir.join("baseet_settings.json");
    for p in [&settings, &db, &matching, &new_settings] {
        let _ = fs::remove_file(p);
    }

    // تثبيت قديم: كلمة المرور في الملف، والقاعدة فيها بيانات
    let admin = hash_password("abc123");
    fs::write(&settings, legacy_json(&admin, "", true, false)).expect("ملف الإعدادات");
    {
        let conn = open_db(db.to_str().unwrap()).expect("قاعدة البيانات");
        let mut d = Db::default();
        d.version = 8;
        d.items.push(Named {
            id: 1,
            name: "خراف".to_string(),
            service: false,
            last_price: None,
            subs: vec![],
            person: None,
            opening: 0.0,
        });
        d.next_item_id = 2;
        save_db(&conn, &d).expect("حفظ البيانات");
    }

    let store = baseet_core::store::Store::open().expect("البرنامج بيفتح");
    // الدخول بكلمة المرور القديمة زي ما هي
    store
        .auth_login("admin", "abc123")
        .expect("كلمة المرور القديمة شغالة");
    assert!(store.auth_login("admin", "wrong1").is_err(), "الغلط مرفوض");
    let st = store.auth_state();
    assert!(st.admin_set && st.admin_ready && !st.admin_off);
    assert!(st.has_data, "البيانات لسه موجودة");

    // ذاكرة الاستيراد في ملفها المستقل جوه مجلد database (البرنامج بينقلها أول فتح)، والبرنامج شايفها
    let matching_now = baseet_core::paths::matching_db_path();
    let mi = matching_db::load_file(&matching_now)
        .expect("قراءة الملف")
        .expect("التتبّع اتنقل");
    assert_eq!(mi.seen, vec!["buy|2026-09-22", "sale|2026-09-22"]);
    assert!(store.matching.is_some());

    // وملف الإعدادات اتنقل للاسم الجديد وبقى مسارات بس
    let text = fs::read_to_string(&new_settings).expect("ملف الإعدادات الجديد");
    assert!(!text.contains("hash"), "مفيش بصمة في الملف: {}", text);
    assert!(!text.contains("seen"), "مفيش تتبّع في الملف: {}", text);
    assert!(!settings.exists(), "ملف الإعدادات القديم اتنقل للاسم الجديد");

    drop(store);
    let _ = fs::remove_dir_all(baseet_core::paths::db_paths().dir.clone());
    for p in [&settings, &db, &matching, &new_settings] {
        let _ = fs::remove_file(p);
    }
}
