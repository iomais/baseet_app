// اختبار من الأول لآخره: حزمة فيها ملف التشغيل في الجذر وملفات الواجهة جوه ui/
// بتتفك وتتطبق على مجلد برنامج فيه نسخ قديمة من ملفات الواجهة في الجذر.
use std::fs;
use std::io::Write;
use std::path::PathBuf;

use baseet_core::update::{apply_package, plan_package, read_package};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("baseet_pkg_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn package_puts_ui_files_in_ui_folder_and_clears_root() {
    let root = tmp("end2end");
    let zip_path = root.join("baseet-update.zip");
    let ui = ["index.html", "app.js", "invoice.js", "styles.css"];
    {
        let f = fs::File::create(&zip_path).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let opts: zip::write::FileOptions<'_, ()> =
            zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut list = vec!["baseet_desktop.exe".to_string()];
        list.extend(ui.iter().map(|n| format!("ui/{}", n)));
        z.start_file("manifest.json", opts).unwrap();
        z.write_all(format!("{{\"version\":\"0.7.0\",\"files\":{:?}}}", list).as_bytes())
            .unwrap();
        z.start_file("baseet_desktop.exe", opts).unwrap();
        z.write_all(b"new exe").unwrap();
        for n in ui {
            z.start_file(format!("ui/{}", n), opts).unwrap();
            z.write_all(format!("new {}", n).as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }

    // مجلد البرنامج زي اللي عنده: exe + ملفات واجهة في الجذر + ملفات بيانات
    let app = root.join("app");
    fs::create_dir_all(&app).unwrap();
    fs::write(app.join("baseet_desktop.exe"), "old exe").unwrap();
    for n in ui {
        fs::write(app.join(n), format!("old {}", n)).unwrap();
    }
    fs::write(app.join("sahl_v2.db"), "db").unwrap();
    fs::write(app.join("sahl_v2_settings.json"), "{}").unwrap();
    fs::create_dir_all(app.join("backups")).unwrap();
    fs::write(app.join("backups/day.db"), "b").unwrap();

    let staging = root.join("staging");
    let pkg = read_package(&zip_path, &staging).unwrap();
    assert_eq!(pkg.version, "0.7.0");
    let plan = plan_package(&app, &pkg).unwrap();
    let backup = apply_package(&app, &plan, "baseet_desktop.exe").unwrap();

    // ملفات الواجهة كلها جوه ui
    for n in ui {
        assert!(app.join("ui").join(n).is_file(), "ناقص ui/{}", n);
        assert_eq!(
            fs::read_to_string(app.join("ui").join(n)).unwrap(),
            format!("new {}", n)
        );
        // ومفيش نسخة في الجذر
        assert!(!app.join(n).exists(), "لسه فيه {} في الجذر", n);
    }
    // ملف التشغيل اتحدّث، والبيانات ما اتلمستش
    assert_eq!(fs::read_to_string(app.join("baseet_desktop.exe")).unwrap(), "new exe");
    assert_eq!(fs::read_to_string(app.join("sahl_v2.db")).unwrap(), "db");
    assert_eq!(fs::read_to_string(app.join("sahl_v2.settings.json".replace(".settings", "_settings"))).unwrap(), "{}");
    assert!(app.join("backups/day.db").is_file());

    // والنسخة الاحتياطية فيها القديم، والرجوع بيرجّعه
    backup.rollback().unwrap();
    assert_eq!(fs::read_to_string(app.join("index.html")).unwrap(), "old index.html");
    assert_eq!(fs::read_to_string(app.join("baseet_desktop.exe")).unwrap(), "old exe");
}
