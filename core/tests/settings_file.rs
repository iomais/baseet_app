// اختبار ملف الإعدادات الحالي (baseet_settings.json): المسارات والوضع الليلي بيتكتبوا
// ويتقروا زي ما هم.
use std::fs;

use baseet_core::settings::{load_settings, save_settings_file};

fn dir() -> std::path::PathBuf {
    std::env::current_exe()
        .expect("مسار الاختبار")
        .parent()
        .expect("مجلد الاختبار")
        .to_path_buf()
}

#[test]
fn settings_file_keeps_paths_and_theme() {
    let d = dir();
    let new = d.join("baseet_settings.json");
    let _ = fs::remove_file(&new);

    let mut s = load_settings();
    s.export_dir = Some("D:\\exp".to_string());
    s.import_dir = Some("D:\\imp".to_string());
    s.theme = Some("dark".to_string());
    save_settings_file(&s).unwrap();

    let back = load_settings();
    assert_eq!(back.export_dir.as_deref(), Some("D:\\exp"));
    assert_eq!(back.import_dir.as_deref(), Some("D:\\imp"));
    assert_eq!(back.theme.as_deref(), Some("dark"));

    let text = fs::read_to_string(&new).unwrap();
    assert!(text.contains("export_dir") && text.contains("import_dir") && text.contains("theme"));

    let _ = fs::remove_file(&new);
}
