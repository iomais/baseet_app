// الإزالة والبرنامج شغال: لازم ترفض قبل ما تلمس أي ملف، وبعد ما البرنامج يقفل تكمّل عادي.

use std::fs;
use std::path::PathBuf;

fn tmp(tag: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("baseet-uninstall-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

#[test]
fn refuses_to_remove_while_the_program_is_running() {
    let dir = tmp("running");
    let exe = dir.join("baseet_uninstall.exe");
    let app = dir.join("baseet_desktop.exe");
    fs::write(&exe, b"x").unwrap();
    fs::write(&app, b"x").unwrap();
    fs::create_dir_all(dir.join("database")).unwrap();
    fs::write(dir.join("database").join("baseet.db"), b"x").unwrap();
    fs::write(dir.join("baseet_settings.json"), b"{}").unwrap();

    // قفل النسخة الواحدة ماسك = البرنامج شغال
    let lock = baseet_core::single::acquire();
    assert!(
        baseet_core::install::program_is_running(),
        "طول ما القفل ماسك، البرنامج لازم يتحسب شغال"
    );

    let err = baseet_core::install::remove_program_if_closed(&dir, &exe, true)
        .expect_err("الإزالة لازم تترفض والبرنامج شغال");
    assert_eq!(err, baseet_core::install::ERR_PROGRAM_RUNNING);

    // مفيش أي حاجة اتشالت
    assert!(exe.is_file(), "ملف الإزالة لسه مكانه");
    assert!(app.is_file(), "ملف البرنامج لسه مكانه");
    assert!(dir.join("database").join("baseet.db").is_file(), "البيانات لسه مكانها");
    assert!(dir.join("baseet_settings.json").is_file(), "الإعدادات لسه مكانها");

    drop(lock);
    assert!(
        !baseet_core::install::program_is_running(),
        "بعد ما القفل يتفك، البرنامج مش شغال"
    );

    // وبعد ما البرنامج قفل، الفحص بيعدّي (على لينكس الإزالة نفسها متاحة على ويندوز بس،
    // فالمهم إن الرفض بقى مش رفض «البرنامج شغال»)
    let after = baseet_core::install::remove_program_if_closed(&dir, &exe, true);
    if let Err(e) = &after {
        assert_ne!(e.as_str(), baseet_core::install::ERR_PROGRAM_RUNNING);
    }

    let _ = fs::remove_dir_all(&dir);
}
