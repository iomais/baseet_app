// كلمات المرور في قاعدة البيانات (جدول auth) وذاكرة استيراد matching في ملفها.

use std::fs;
use std::path::PathBuf;

use baseet_core::auth::{hash_password, verify_password};
use baseet_core::db::{load_auth, open_db, save_auth, save_db};
use baseet_core::matching_db;
use baseet_core::model::Db;
use baseet_core::settings::{
    load_settings_file_at, save_settings_file_at, Auth, MatchingImport,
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
    let db = dir.join("baseet.db");
    let matching = dir.join("baseet_matching.db");
    let settings = dir.join("baseet_settings.json");
    for p in [&db, &matching, &settings] {
        let _ = fs::remove_file(p);
    }

    // قاعدة فيها بيانات وكلمة مرور في جدول auth
    let admin = hash_password("abc123");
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
        let mut auth = load_auth(&conn).unwrap();
        auth.admin_hash = admin;
        auth.admin_set = true;
        save_auth(&conn, &auth).expect("حفظ كلمة المرور");
    }

    let store = baseet_core::store::Store::open().expect("البرنامج بيفتح");
    store
        .auth_login("admin", "abc123")
        .expect("كلمة المرور شغالة");
    assert!(store.auth_login("admin", "wrong1").is_err(), "الغلط مرفوض");
    let st = store.auth_state();
    assert!(st.admin_set && st.admin_ready && !st.admin_off);
    assert!(st.has_data, "البيانات لسه موجودة");

    drop(store);
    let _ = fs::remove_dir_all(baseet_core::paths::db_paths().dir.clone());
    for p in [&db, &matching, &settings] {
        let _ = fs::remove_file(p);
    }
}
