#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// برنامج صغير جنب بسيط: بيعيّن كلمة مرور جديدة لحساب من حسابات بسيط.
//
// بيشتغل على قاعدة البيانات مباشرة (جدول auth في database/baseet.db)، وبيستخدم نفس
// دالة البصمة اللي في baseet_core عشان الصيغة تفضل واحدة. الشرح الكامل في
// docs/password-reset.md.
//
// قواعد البرنامج:
//   - مبيلمسش الملف وبسيط شغال (بيقفل ويقول اقفله الأول).
//   - بياخد نسخة أمان (VACUUM INTO) قبل أي كتابة.
//   - بيرفض أي ملف مش قاعدة بيانات بسيط.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::State;

mod auth;

// أسماء قاعدة بيانات بسيط (الجديد database/baseet.db، والقديم قبل ما يتغيّر الاسم)،
// وملف البرنامج الصغير اللي بيفتكر فيه المجلد
const DB_CANDIDATES: [&str; 6] = [
    "database/baseet.db",
    "database/sahl.db",
    "database/sahl_v2.db",
    "baseet.db",
    "sahl.db",
    "sahl_v2.db",
];
const SETTINGS_FILE: &str = "sahl_passwords.json";

#[derive(Default)]
struct AppState {
    folder: Mutex<Option<PathBuf>>,
}

// مكان قاعدة البيانات جوه مجلد بسيط (الجديد الأول، وبعده القديم)
fn find_db(folder: &std::path::Path) -> Result<PathBuf, String> {
    for rel in DB_CANDIDATES {
        let p = folder.join(rel);
        if p.is_file() {
            return Ok(p);
        }
    }
    // الرسالة بتقول بحثنا فين، عشان لو القاعدة اتنقلت تاني نعرف نطلب المكان الصح
    Err(format!(
        "مفيش قاعدة بيانات (baseet.db أو sahl.db) في {} ولا جوه مجلد database ولا جنب البرنامج",
        folder.display()
    ))
}

// حساب واحد زي ما الواجهة بتعرضه
#[derive(Serialize, Clone)]
struct AccountDto {
    role: String,
    label: String,
    has_password: bool,
}

// الحالة الكاملة اللي الواجهة بترسمها
#[derive(Serialize)]
struct ViewDto {
    folder: String,
    accounts: Vec<AccountDto>,
    // بسيط شغال دلوقتي: الواجهة بتطلع رسالة «اقفل بسيط الأول»
    locked: bool,
    // سبب القفل (عملية شغالة أو قاعدة مشغولة) — سطر قصير للتوضيح
    why: String,
    // رسالة قصيرة (فاضي = كل حاجة تمام)
    problem: String,
    // فيه قاعدة بيانات سليمة في المجلد؟
    ready: bool,
}

#[derive(Default, Serialize, Deserialize)]
struct SavedSettings {
    #[serde(default)]
    folder: String,
}

// ====================== المسارات ======================

// مجلد البرنامج = مجلد ملف التشغيل (نفس قاعدة بسيط: الاختصار مايفتحش دفتر تاني)
fn app_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

fn settings_path() -> PathBuf {
    app_dir().join(SETTINGS_FILE)
}

fn load_saved() -> SavedSettings {
    std::fs::read_to_string(settings_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_saved(folder: &Path) -> Result<(), String> {
    let s = SavedSettings {
        folder: folder.to_string_lossy().to_string(),
    };
    let text = serde_json::to_string_pretty(&s).map_err(|e| e.to_string())?;
    std::fs::write(settings_path(), text).map_err(|e| format!("تعذّر حفظ الإعدادات: {}", e))
}

fn has_db(folder: &Path) -> bool {
    find_db(folder).is_ok()
}

// المجلد اللي بنشتغل عليه: المحفوظ، وإلا مجلد البرنامج نفسه، وإلا مفيش
fn current_folder(state: &State<AppState>) -> Option<PathBuf> {
    if let Ok(f) = state.folder.lock() {
        if let Some(p) = f.as_ref() {
            if has_db(p) {
                return Some(p.clone());
            }
        }
    }
    let saved = load_saved();
    if !saved.folder.trim().is_empty() {
        let p = PathBuf::from(&saved.folder);
        if has_db(&p) {
            return Some(p);
        }
    }
    let here = app_dir();
    if has_db(&here) {
        return Some(here);
    }
    None
}

// ====================== هل بسيط شغال؟ ======================

// بسيط شغال = فيه دليل حقيقي بس: عملية بسيط موجودة دلوقتي، أو القاعدة مقفولة
// بكتابة من برنامج تاني. أي شك أو خطأ مش متأكدين منه مايمنعش البرنامج يفتح.
fn sahl_running(db: &Path) -> Option<String> {
    if let Some(name) = sahl_process() {
        return Some(format!("عملية {}", name));
    }
    if db_write_locked(db) {
        return Some("القاعدة مشغولة بكتابة من برنامج تاني".to_string());
    }
    None
}

// أي عملية اسمها فيه sahl أو بسيط، ما عدا البرنامج الصغير نفسه.
// بنقرا أول عمود بس من tasklist (اسم الصورة) عشان مفيش تطابق وهمي من نص تاني.
#[cfg(windows)]
fn sahl_process() -> Option<String> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("tasklist")
        .args(["/FO", "CSV", "/NH"])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW: مفيش نافذة سوداء تطلع وتختفي
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    // البرنامج نفسه بيتعرف بالـPID مش بالاسم: لو الملف اتسمّى أي اسم تاني
    // (نسخة تانية من التحميل، أو اسم عربي) مايتحسبش «بسيط شغال».
    let me = std::process::id();
    for line in text.lines() {
        let cols: Vec<&str> = line.split("\",\"").collect();
        if cols.len() < 2 {
            continue;
        }
        let name = cols[0].trim_start_matches('"').trim();
        let pid: u32 = cols[1].trim_matches('"').trim().parse().unwrap_or(0);
        if name.is_empty() || pid == me {
            continue;
        }
        if is_sahl_exe(&name.to_ascii_lowercase()) {
            return Some(name.to_string());
        }
    }
    None
}

// أسماء برنامج بسيط المعروفة بس — مش أي حاجة فيها كلمة sahl
fn is_sahl_exe(name: &str) -> bool {
    matches!(
        name,
        "baseet_desktop.exe" | "sahl_desktop.exe" | "sahl.exe" | "sahl_app.exe" | "بسيط.exe" | "سهل.exe"
    )
}

#[cfg(not(windows))]
fn sahl_process() -> Option<String> {
    None
}

// حد تاني ماسك الكتابة على القاعدة؟ بنحاول ناخد القفل بنفسنا (BEGIN IMMEDIATE)
// ونسيبه على طول: لو خدناه يبقى محدش بيكتب دلوقتي، ولو رجع «مشغول» يبقى فيه
// كاتب حقيقي. ده دليل من القاعدة نفسها، مش تخمين من اسم عملية أو من خطأ عام.
fn db_write_locked(db: &Path) -> bool {
    let Ok(conn) = rusqlite::Connection::open(db) else {
        return false; // مقدرناش نفتح خالص: مش سبب كافي نمنع بيه البرنامج
    };
    let _ = conn.busy_timeout(std::time::Duration::from_millis(0));
    let busy = match conn.execute_batch("BEGIN IMMEDIATE;") {
        Ok(()) => {
            let _ = conn.execute_batch("ROLLBACK;");
            false
        }
        Err(rusqlite::Error::SqliteFailure(e, _)) => matches!(
            e.code,
            rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked
        ),
        Err(_) => false,
    };
    let _ = conn.close();
    busy
}

// ====================== قراءة الحسابات ======================

// اسم الدور بالعربي اللي بيتعرض في القائمة (مفيش أي وصف تحته)
fn label_for(role: &str) -> String {
    match role {
        "admin" => "المدير".to_string(),
        "viewer" => "العرض".to_string(),
        other => other.to_string(),
    }
}

fn read_accounts(conn: &rusqlite::Connection) -> rusqlite::Result<Vec<AccountDto>> {
    let mut st = conn.prepare("SELECT role, hash, is_set FROM auth ORDER BY role")?;
    let rows = st.query_map([], |r| {
        let role: String = r.get(0)?;
        let hash: String = r.get(1)?;
        let is_set: i64 = r.get(2)?;
        Ok((role, hash, is_set))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (role, hash, is_set) = row?;
        out.push(AccountDto {
            label: label_for(&role),
            role,
            // نفس قاعدة بسيط: بصمة موجودة أو علامة التعيين = عليه كلمة مرور
            has_password: is_set != 0 || !hash.is_empty(),
        });
    }
    Ok(out)
}

// ====================== الحالة ======================

fn view(state: &State<AppState>) -> ViewDto {
    let mut dto = ViewDto {
        folder: String::new(),
        accounts: Vec::new(),
        locked: false,
        why: String::new(),
        problem: String::new(),
        ready: false,
    };
    let Some(folder) = current_folder(state) else {
        dto.problem = "اختار مجلد بسيط".to_string();
        return dto;
    };
    dto.folder = folder.to_string_lossy().to_string();
    let db = match find_db(&folder) {
        Ok(p) => p,
        Err(e) => {
            dto.problem = e;
            return dto;
        }
    };

    let conn = match rusqlite::Connection::open_with_flags(
        &db,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    ) {
        Ok(c) => c,
        Err(e) => {
            dto.problem = format!("تعذّر فتح قاعدة البيانات: {}", e);
            return dto;
        }
    };
    match read_accounts(&conn) {
        Ok(accounts) if !accounts.is_empty() => {
            dto.accounts = accounts;
            dto.ready = true;
        }
        Ok(_) => dto.problem = "مفيش حسابات في الملف ده".to_string(),
        // مفيش جدول auth = الملف مش قاعدة بيانات بسيط
        Err(_) => dto.problem = "الملف مش قاعدة بيانات بسيط".to_string(),
    }
    drop(conn);

    if dto.ready {
        if let Some(why) = sahl_running(&db) {
            dto.locked = true;
            dto.why = why;
        }
    }
    dto
}

// ====================== الأوامر ======================

#[tauri::command]
fn state(state: State<AppState>) -> ViewDto {
    view(&state)
}

// اختيار مجلد بسيط من الجهاز
#[tauri::command]
fn pick_folder(state: State<AppState>) -> ViewDto {
    let mut dlg = rfd::FileDialog::new().set_title("اختار مجلد بسيط");
    if let Some(p) = current_folder(&state) {
        dlg = dlg.set_directory(p);
    }
    if let Some(p) = dlg.pick_folder() {
        if let Ok(mut f) = state.folder.lock() {
            *f = Some(p.clone());
        }
        let _ = save_saved(&p);
    }
    view(&state)
}

// تعيين كلمة مرور جديدة لحساب
#[tauri::command]
fn set_password(state: State<AppState>, role: String, password: String) -> Result<ViewDto, String> {
    if password.trim().is_empty() {
        return Err("اكتب كلمة المرور".to_string());
    }
    // نفس قواعد بسيط بالظبط (٦ خانات، حروف وأرقام إنجليزي)
    auth::check_password(&password)?;

    let Some(folder) = current_folder(&state) else {
        return Err("اختار مجلد بسيط".to_string());
    };
    let db = find_db(&folder)?;
    if sahl_running(&db).is_some() {
        return Err("بسيط مفتوح دلوقتي".to_string());
    }

    let conn = rusqlite::Connection::open(&db)
        .map_err(|e| format!("تعذّر فتح قاعدة البيانات: {}", e))?;
    let _ = conn.busy_timeout(std::time::Duration::from_millis(3000));

    // نتأكد إن الملف فعلاً قاعدة بيانات بسيط قبل أي كتابة
    read_accounts(&conn).map_err(|_| "الملف مش قاعدة بيانات بسيط".to_string())?;

    // نسخة أمان قبل أي كتابة (مرة واحدة كل دقيقة باسم وقتها)
    let db_name = db
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "baseet.db".to_string());
    let backup = db.with_file_name(format!(
        "{}.before-password-{}.bak",
        db_name,
        chrono::Local::now().format("%Y-%m-%d_%H%M")
    ));
    if !backup.exists() {
        let p = backup.to_string_lossy().replace('\'', "''");
        conn.execute(&format!("VACUUM INTO '{}'", p), [])
            .map_err(|e| format!("تعذّر عمل نسخة أمان: {}", e))?;
    }

    let hash = auth::hash_password(&password);
    // الكتابة جوه قفل كتابة: لو حد تاني بيكتب، السطر ده بيفشل بدل ما نكتب فوقه
    conn.execute_batch("BEGIN IMMEDIATE;")
        .map_err(|_| "بسيط مفتوح دلوقتي".to_string())?;
    let changed = conn
        .execute(
            "UPDATE auth SET hash = ?1, is_set = 1, is_off = 0 WHERE role = ?2",
            rusqlite::params![hash, role],
        )
        .map_err(|e| format!("تعذّر حفظ كلمة المرور: {}", e))?;
    if changed == 0 {
        let _ = conn.execute_batch("ROLLBACK;");
        return Err("الحساب ده مش موجود في قاعدة البيانات".to_string());
    }
    conn.execute_batch("COMMIT;")
        .map_err(|e| format!("تعذّر حفظ كلمة المرور: {}", e))?;
    // نخلي التغيير في ملف القاعدة نفسه مش في الـWAL بس
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
    drop(conn);

    Ok(view(&state))
}

// طول النافذة على قد المحتوى: بنغيّر الطول من هنا (Rust) عشان مايتعلّقش
// بإن النافذة قابلة للسحب أو لأ.
#[tauri::command]
fn fit_height(window: tauri::Window, height: f64) -> Result<(), String> {
    let h = height.clamp(240.0, 2000.0);
    let was = window.is_resizable().unwrap_or(false);
    if !was {
        let _ = window.set_resizable(true);
    }
    let r = window
        .set_size(tauri::LogicalSize::new(560.0, h))
        .map_err(|e| e.to_string());
    if !was {
        let _ = window.set_resizable(false);
    }
    r
}

#[tauri::command]
fn app_close(app: tauri::AppHandle) {
    app.exit(0);
}

fn main() {
    tauri::Builder::default()
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            state,
            pick_folder,
            set_password,
            fit_height,
            app_close
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
