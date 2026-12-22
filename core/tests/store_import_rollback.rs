// اختبارات على مستوى الـStore (مجلد تطبيق مؤقت عن طريق BASEET_APP_DIR):
//  ١) «تراجع» بعد الاستيراد ما يرجّعش القاعدة القديمة فوق المستوردة.
//  ٢) نسخة الجلسة ما تفتحش شرط «صدّر قبل التهيئة».
//  ٣) نسخة الأمان قبل الاستيراد بتاخد اسم لوحدها لكل استيراد.
//  ٤) تغيير كلمة المرور من غير جلسة مدير مرفوض لما المدير مالوش كلمة مرور.
//  ٥) ترجيع الجلسة بيرجّع ذاكرة استيراد Matching كمان.
//  ٦) فشل نسخة الأمان بيوقف الاستيراد.

use std::fs;
use std::path::PathBuf;

use baseet_core::matching_db;
use baseet_core::model::Db;
use baseet_core::paths;
use baseet_core::settings::MatchingImport;
use baseet_core::store::Store;

fn tmp_app_dir(tag: &str) -> PathBuf {
    let mut d = std::env::temp_dir();
    d.push(format!("baseet-store-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn safety_copies() -> usize {
    fs::read_dir(paths::backup_dir())
        .map(|it| {
            it.flatten()
                .filter(|e| e.file_name().to_string_lossy().starts_with("before-import-"))
                .count()
        })
        .unwrap_or(0)
}

#[test]
fn store_import_and_session_safety() {
    let dir = tmp_app_dir("main");
    std::env::set_var("BASEET_APP_DIR", &dir);

    let mut st = Store::open().expect("فتح البرنامج على مجلد مؤقت");

    // ٢) نسخة الجلسة مش «تصدير»: شرط التهيئة لازم يفضل مقفول
    assert!(!st.reset_db_done, "لسه محدش صدّر");
    st.begin_session().expect("بداية جلسة");
    assert!(!st.reset_db_done, "نسخة بداية الجلسة ما تفتحش شرط التصدير قبل التهيئة");

    // ١) التراجع يتفضّى بعد الاستيراد
    let empty = Db::default();
    st.undo.push(&empty, &None);
    assert_eq!(st.undo.len(), 1);
    let export = dir.join("exported.db");
    st.db_export(&export).expect("تصدير");
    assert!(!st.reset_db_done, "التصدير العادي (جلسة/نسخة أمان) ما يعلّمش «تم التصدير»");
    st.db_import(&export).expect("استيراد");
    assert!(st.undo.is_empty(), "قايمة التراجع لازم تتفضّى بعد الاستيراد");

    // ٣) استيرادين ورا بعض: كل واحد بياخد نسخة أمان باسمه
    let before = safety_copies();
    st.db_import(&export).expect("استيراد تاني");
    st.db_import(&export).expect("استيراد تالت");
    assert_eq!(safety_copies(), before + 2, "مفيش نسخة أمان بتتكتب فوق التانية");

    // ٤) من غير جلسة مدير: مرفوض لما المدير مالوش كلمة مرور
    let err = st
        .auth_set_password("viewer", "", "abc123", false)
        .expect_err("لازم يترفض");
    assert!(err.contains("سجّل الدخول"), "{}", err);
    // ومن جلسة المدير بيعدّي
    st.auth_set_password("viewer", "", "abc123", true).expect("من جلسة المدير");

    // ٥) ترجيع الجلسة بيرجّع ذاكرة استيراد Matching
    let mi = MatchingImport {
        at: "2026-12-22 10:00".to_string(),
        file: "hesabat_data.json".to_string(),
        seen: vec!["buy|2026-12-22".to_string()],
        ..Default::default()
    };
    matching_db::save_file(&paths::matching_db_path(), &mi).expect("كتابة ذاكرة الاستيراد");
    st.begin_session().expect("بداية جلسة جديدة");
    matching_db::clear_file(&paths::matching_db_path()).expect("مسح الذاكرة أثناء الجلسة");
    assert!(matching_db::load_file(&paths::matching_db_path()).unwrap().is_none());
    st.rollback_session().expect("ترجيع الجلسة");
    let back = matching_db::load_file(&paths::matching_db_path())
        .unwrap()
        .expect("ذاكرة الاستيراد رجعت مع الجلسة");
    assert_eq!(back.seen, vec!["buy|2026-12-22".to_string()]);

    // ٦) فشل نسخة الأمان بيوقف الاستيراد (على أنظمة الملفات اللي بتسمح بمنع الكتابة)
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let backups = paths::backup_dir();
        let perms = fs::metadata(&backups).unwrap().permissions();
        fs::set_permissions(&backups, fs::Permissions::from_mode(0o500)).unwrap();
        let res = st.db_import(&export);
        fs::set_permissions(&backups, perms).unwrap();
        let err = res.expect_err("الاستيراد لازم يقف لو مفيش نسخة أمان");
        assert!(err.contains("نسخة أمان"), "{}", err);
    }

    st.end_session();
    let _ = fs::remove_dir_all(&dir);
}
