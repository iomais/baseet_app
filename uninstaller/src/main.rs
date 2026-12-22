// إزالة «بسيط»: ملف منفصل (baseet_uninstall.exe) بيتحط جوه مجلد التثبيت وقت التثبيت،
// وهو اللي بيشاور عليه «البرامج والميزات». نافذة واحدة بستايل المثبت:
// بتسأل عن البيانات الأول (الافتراضي: الإبقاء عليها)، وبعدين تشيل البرنامج.
// لو مش شغالة من النسخة المثبتة بترفض وبتقول السبب.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[derive(serde::Serialize)]
struct UninstallerInfo {
    installed: bool,
    dir: String,
}

fn current_paths() -> Result<(std::path::PathBuf, std::path::PathBuf), String> {
    let exe = std::env::current_exe().map_err(|e| format!("تعذّر تحديد مسار البرنامج: {}", e))?;
    let dir = exe
        .parent()
        .map(|p| p.to_path_buf())
        .ok_or("تعذّر تحديد مجلد البرنامج")?;
    Ok((dir, exe))
}

#[tauri::command]
fn uninstaller_info() -> UninstallerInfo {
    match current_paths() {
        Ok((dir, exe)) => UninstallerInfo {
            installed: baseet_core::install::is_installed_in(&exe),
            dir: dir.display().to_string(),
        },
        Err(_) => UninstallerInfo {
            installed: false,
            dir: String::new(),
        },
    }
}

// الإزالة نفسها: كل ملفات المجلد ما عدا ملف التشغيل الشغال،
// وملف التشغيل بيتشال بعد ما العملية تقفل. keep_data بيحمي قاعدة البيانات والنسخ والإعدادات.
#[tauri::command]
fn uninstall_run(keep_data: bool) -> Result<(), String> {
    let (dir, exe) = current_paths()?;
    if !baseet_core::install::is_installed_in(&exe) {
        return Err("الإزالة تتم من النسخة المثبَّتة فقط.".into());
    }
    baseet_core::install::remove_program(&dir, &exe, keep_data)
}

#[tauri::command]
fn close_app(app: tauri::AppHandle) {
    app.exit(0);
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            uninstaller_info,
            uninstall_run,
            close_app
        ])
        .run(tauri::generate_context!())
        .expect("تعذّر تشغيل نافذة الإزالة");
}
