// مثبت «بسيط»: ملف منفصل (installer.exe) جواه حزمة البرنامج (exe + ui).
// بيفتح نافذة السحب والإفلات، وأول ما الأيقونة تتفلت على فولدر «التطبيقات»:
// نسخ البرنامج لمجلد البرامج، اختصار على سطح المكتب، تسجيل في «البرامج والميزات»،
// وفتح البرنامج. البيانات بتفضل مكانها لو البرنامج متثبت قبل كده.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::OnceLock;

use tauri::Emitter;

// آخر نسبة اتقالت للواجهة: الواجهة بتقراها لو سماع الأحداث مش مسموح
static LAST_PCT: AtomicU8 = AtomicU8::new(0);

// الواجهة بلغت إنها اترسمت (عشان نعرف لو النافذة علّقت قبل أول رسم)
static FRONTEND_READY: AtomicBool = AtomicBool::new(false);

// ====================== سجل التشخيص ======================
// ملف نصي (installer.log) جنب ملف التشغيل. بنكتب أول سطر في main قبل أي حاجة،
// وبنكتب أي panic، وكل خطوة مهمة — عشان لو النافذة ما ظهرتش يبقى فيه أثر على الجهاز.
static LOG_PATH: OnceLock<PathBuf> = OnceLock::new();

fn log_path() -> &'static PathBuf {
    LOG_PATH.get_or_init(|| {
        let beside_exe = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("installer.log")));
        if let Some(p) = beside_exe {
            if std::fs::OpenOptions::new().create(true).append(true).open(&p).is_ok() {
                return p;
            }
        }
        std::env::temp_dir().join("baseet_installer.log")
    })
}

pub fn log(msg: &str) {
    let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path())
    {
        let _ = writeln!(f, "[{}] {}", stamp, msg);
        let _ = f.flush();
    }
}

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
// فك الحزمة بيتعمل مرة واحدة وبيتخزن: قبل كده كان بيتفك مع كل نداء (تلات مرات عند الفتح).
static PAYLOAD_VERSION: OnceLock<Option<String>> = OnceLock::new();

fn payload_version(app: &tauri::AppHandle) -> String {
    let cached = PAYLOAD_VERSION.get_or_init(|| {
        let t = std::time::Instant::now();
        let v = baseet_core::install::payload_version(PAYLOAD);
        log(&format!(
            "فك الحزمة لأول مرة: {} مللي، الإصدار {:?}",
            t.elapsed().as_millis(),
            v
        ));
        v
    });
    cached
        .clone()
        .unwrap_or_else(|| app.package_info().version.to_string())
}

#[tauri::command]
async fn installer_info(app: tauri::AppHandle) -> InstallerInfo {
    log("installer_info");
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
async fn install_check(app: tauri::AppHandle) -> baseet_core::install::InstallDecision {
    log("install_check");
    let d = baseet_core::install::check_install(&payload_version(&app));
    log(&format!("install_check: {:?}", d.state));
    d
}

#[tauri::command]
async fn install_run(app: tauri::AppHandle) -> Result<baseet_core::install::InstallReport, String> {
    log("install_run");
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
async fn portable_exe() -> Result<String, String> {
    log("portable_exe");
    let dir = std::env::temp_dir().join("baseet-portable");
    let dest = dir.join(baseet_core::install::EXE_NAME);
    let size = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
    if size == 0 {
        baseet_core::install::extract_payload_entry(PAYLOAD, baseet_core::install::EXE_NAME, &dest)?;
    }
    Ok(dest.display().to_string())
}

// الواجهة بتناديها أول ما ترسم: بتمنع تحذير «النافذة ما فتحتش»
#[tauri::command]
fn frontend_ready() {
    FRONTEND_READY.store(true, Ordering::Relaxed);
    log("الواجهة جاهزة");
}

#[tauri::command]
fn close_app(app: tauri::AppHandle) {
    log("close_app");
    app.exit(0);
}

fn main() {
    // أول حاجة خالص: السجل. قبل أي بناء أو نافذة.
    log("=== بدء تشغيل المثبت ===");
    log(&format!("السجل: {}", log_path().display()));
    std::panic::set_hook(Box::new(|info| {
        let loc = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_else(|| "?".to_string());
        log(&format!("PANIC في {} — {}", loc, info));
    }));
    log(&format!("exe: {:?}", std::env::current_exe()));
    log(&format!("مجلد الملفات المؤقتة: {:?}", std::env::temp_dir()));
    log(&format!("حجم الحزمة: {} بايت", PAYLOAD.len()));

    let result = tauri::Builder::default()
        .setup(|app| {
            // الإضافة بتتسجل بعد ما النافذة اتعملت، مش قبلها
            log("setup: النافذة اتعملت");
            if let Err(e) = app.handle().plugin(tauri_plugin_drag::init()) {
                log(&format!("setup: فشل تسجيل drag: {}", e));
            } else {
                log("setup: drag مسجل");
            }
            // حرس: لو الواجهة ما بلغتش إنها جاهزة في ١٢ ثانية، بنكتب ده في السجل
            // وبنطلع رسالة واضحة بدل نافذة شفافة مش باينة
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_secs(12));
                if !FRONTEND_READY.load(Ordering::Relaxed) {
                    log("تحذير: الواجهة ما بلغتش الجاهزية في ١٢ ثانية");
                    let _ = rfd::MessageDialog::new()
                        .set_level(rfd::MessageLevel::Error)
                        .set_title("تثبيت بسيط")
                        .set_description(format!(
                            "المثبت ما قدرش يرسم النافذة.\n\nفي ملف تفاصيل جنب المثبت:\n{}",
                            log_path().display()
                        ))
                        .show();
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            installer_info,
            install_check,
            install_status,
            install_run,
            open_installed_apps,
            portable_exe,
            frontend_ready,
            close_app
        ])
        .run(tauri::generate_context!());
    match result {
        Ok(()) => log("=== قفل عادي ==="),
        Err(e) => log(&format!("=== خطأ في التشغيل: {} ===", e)),
    }
}
