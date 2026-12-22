// مثبت «بسيط»: ملف منفصل (installer.exe) جواه حزمة البرنامج (exe + ui).
// بيفتح نافذة السحب والإفلات، وأول ما الأيقونة تتفلت على فولدر «التطبيقات»:
// نسخ البرنامج لمجلد البرامج، اختصار على سطح المكتب، تسجيل في «البرامج والميزات»،
// وفتح البرنامج. البيانات بتفضل مكانها لو البرنامج متثبت قبل كده.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::atomic::{AtomicU8, Ordering};

use tauri::Emitter;

// آخر نسبة اتقالت للواجهة: الواجهة بتقراها لو سماع الأحداث مش مسموح
static LAST_PCT: AtomicU8 = AtomicU8::new(0);

// حزمة البرنامج (baseet_desktop.exe + ui) بتتحط جوه المثبت وقت البناء
static PAYLOAD: &[u8] = include_bytes!("../payload.xz");

// خطوة من خطوات التثبيت، بتروح للواجهة عشان شريط التقدم يمشي على الشغل الحقيقي
#[derive(Clone, serde::Serialize)]
struct InstallProgress {
    pct: u8,
    step: String,
}

#[derive(serde::Serialize)]
struct InstallerInfo {
    version: String,
    target: String,
    size: u64,
}

// إصدار الحزمة اللي جوه المثبت. لو المانيفست مش موجود (حزمة قديمة) بنرجع لإصدار المثبت نفسه.
fn payload_version(app: &tauri::AppHandle) -> String {
    baseet_core::install::payload_version(PAYLOAD)
        .unwrap_or_else(|| app.package_info().version.to_string())
}

#[tauri::command]
fn installer_info(app: tauri::AppHandle) -> InstallerInfo {
    InstallerInfo {
        version: payload_version(&app),
        target: baseet_core::install::target_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_default(),
        size: PAYLOAD.len() as u64,
    }
}

// حالة التثبيت قبل أي كتابة: تثبيت أول مرة / تحديث / نفس النسخة / أحدث متثبتة
#[tauri::command]
fn install_check(app: tauri::AppHandle) -> baseet_core::install::InstallDecision {
    baseet_core::install::check_install(&payload_version(&app))
}

#[tauri::command]
fn install_run(app: tauri::AppHandle) -> Result<baseet_core::install::InstallReport, String> {
    let target = baseet_core::install::target_dir().ok_or("تعذّر العثور على مجلد البرامج على الجهاز")?;
    let version = payload_version(&app);
    let mut progress = |pct: u8, step: &str| {
        LAST_PCT.store(pct, Ordering::Relaxed);
        let _ = app.emit(
            "install-progress",
            InstallProgress {
                pct,
                step: step.to_string(),
            },
        );
    };
    let rep = baseet_core::install::install_payload(PAYLOAD, &target, &version, &mut progress)?;
    baseet_core::install::launch(&target.join(baseet_core::install::EXE_NAME))?;
    Ok(rep)
}

// فتح روابط/برامج ويندوز من المثبت نفسه. ShellExecuteW بترجع رقم أكبر من 32 لو نجحت،
// وده اللي بيخلينا نعرف إن الإعدادات مش موجودة ونرجع للبديل.
#[cfg(windows)]
mod shell {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: *mut std::os::raw::c_void,
            lp_operation: *const u16,
            lp_file: *const u16,
            lp_parameters: *const u16,
            lp_directory: *const u16,
            n_show_cmd: i32,
        ) -> isize;
    }

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    pub fn open(file: &str, params: &str) -> bool {
        let op = wide("open");
        let f = wide(file);
        let p = wide(params);
        let params_ptr = if params.is_empty() { std::ptr::null() } else { p.as_ptr() };
        let rc = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                f.as_ptr(),
                params_ptr,
                std::ptr::null(),
                1, // SW_SHOWNORMAL
            )
        };
        rc > 32
    }
}

#[cfg(not(windows))]
mod shell {
    pub fn open(_file: &str, _params: &str) -> bool {
        false
    }
}

// قائمة التطبيقات المثبتة: الإعدادات (التطبيقات > التطبيقات المثبتة) الأول،
// ولو الجهاز مش فيه تطبيق الإعدادات أو رفض الفتح، «البرامج والميزات» الكلاسيكية.
#[tauri::command]
fn open_installed_apps() -> Result<(), String> {
    if shell::open("ms-settings:appsfeatures", "") {
        return Ok(());
    }
    if shell::open("control.exe", "appwiz.cpl") {
        return Ok(());
    }
    Err("تعذّر فتح قائمة التطبيقات على الجهاز ده".to_string())
}

// نسبة التقدم الحالية (الواجهة بتسأل عنها كل جزء من الثانية)
#[tauri::command]
fn install_status() -> u8 {
    LAST_PCT.load(Ordering::Relaxed)
}

// نسخة محمولة: بنفك ملف التشغيل من الحزمة مرة واحدة لمجلد مؤقت، ونرجّع مساره.
// الواجهة بتستخدمه في السحب الحقيقي (DoDragDrop) فالمستخدم بيسحب الأيقونة على سطح
// المكتب أو أي فولدر ويتنسخ ملف البرنامج زي ما هو، من غير تثبيت.
#[tauri::command]
fn portable_exe() -> Result<String, String> {
    let dir = std::env::temp_dir().join("baseet-portable");
    let dest = dir.join(baseet_core::install::EXE_NAME);
    let size = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
    if size == 0 {
        baseet_core::install::extract_payload_entry(PAYLOAD, baseet_core::install::EXE_NAME, &dest)?;
    }
    Ok(dest.display().to_string())
}

#[tauri::command]
fn close_app(app: tauri::AppHandle) {
    app.exit(0);
}

fn main() {
    tauri::Builder::default()
        // سحب الملف بره النافذة: الإضافة بتنادي DoDragDrop بنظام ويندوز نفسه
        .plugin(tauri_plugin_drag::init())
        .invoke_handler(tauri::generate_handler![
            installer_info,
            install_check,
            install_status,
            install_run,
            open_installed_apps,
            portable_exe,
            close_app
        ])
        .run(tauri::generate_context!())
        .expect("تعذّر تشغيل المثبت");
}
