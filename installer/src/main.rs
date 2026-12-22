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
static PAYLOAD: &[u8] = include_bytes!("../payload.zip");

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

// نسبة التقدم الحالية (الواجهة بتسأل عنها كل جزء من الثانية)
#[tauri::command]
fn install_status() -> u8 {
    LAST_PCT.load(Ordering::Relaxed)
}

#[tauri::command]
fn close_app(app: tauri::AppHandle) {
    app.exit(0);
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            installer_info,
            install_check,
            install_status,
            install_run,
            close_app
        ])
        .run(tauri::generate_context!())
        .expect("تعذّر تشغيل المثبت");
}
