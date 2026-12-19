// اختبار ملف الإعدادات: بيتنقل من الملف القديم للملف الجديد (sahl_settings.json)،
// وفيه تلات حاجات بس: آخر مجلد تصدير، آخر مجلد استيراد، وخيار إظهار صفوف البيع.
use std::fs;

use sahl_core::settings::{load_settings, migrate_legacy_settings_file, save_settings_file};

fn dir() -> std::path::PathBuf {
    std::env::current_exe()
        .expect("مسار الاختبار")
        .parent()
        .expect("مجلد الاختبار")
        .to_path_buf()
}

#[test]
fn legacy_file_moves_to_new_name_and_three_values_round_trip() {
    let d = dir();
    let new = d.join("sahl_settings.json");
    let old = d.join("sahl_v2_settings.json");
    let _ = fs::remove_file(&new);
    let _ = fs::remove_file(&old);

    // الملف القديم فيه المسارين بس
    fs::write(&old, r#"{"export_dir":"D:\\exp","import_dir":"D:\\imp"}"#).unwrap();
    let warning = migrate_legacy_settings_file();
    assert!(warning.is_none(), "تحذير غير متوقع: {:?}", warning);
    assert!(!old.exists(), "الملف القديم لازم يتشال");
    assert!(new.exists(), "الملف الجديد لازم يتكتب");

    let s = load_settings();
    assert_eq!(s.export_dir.as_deref(), Some("D:\\exp"));
    assert_eq!(s.import_dir.as_deref(), Some("D:\\imp"));
    assert!(!s.hide_buy, "الافتراضي: صفوف البيع بتظهر");

    // القيمة التالتة (خيار تصدير الحصحصة) بتتحفظ وبتتقرا
    let mut s2 = s.clone();
    s2.hide_buy = true;
    s2.export_dir = Some("E:\\another".to_string());
    save_settings_file(&s2).unwrap();
    let back = load_settings();
    assert!(back.hide_buy);
    assert_eq!(back.export_dir.as_deref(), Some("E:\\another"));
    let text = fs::read_to_string(&new).unwrap();
    assert!(text.contains("hide_buy"), "المفتاح لازم يبقى في الملف: {}", text);
    assert!(text.contains("export_dir") && text.contains("import_dir"));

    let _ = fs::remove_file(&new);
}
