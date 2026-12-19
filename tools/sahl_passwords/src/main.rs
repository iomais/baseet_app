#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// برنامج صغير جنب سهل: بيعيّن كلمة مرور جديدة لحساب من حسابات سهل.
//
// بيشتغل على قاعدة البيانات مباشرة (جدول auth في sahl_v2.db)، وبيستخدم نفس
// دالة البصمة اللي في sahl_core عشان الصيغة تفضل واحدة. الشرح الكامل في
// docs/password-reset.md.
//
// قواعد البرنامج:
//   - مبيلمسش الملف وسهل شغال (بيقفل ويقول اقفله الأول).
//   - بياخد نسخة أمان (VACUUM INTO) قبل أي كتابة.
//   - بيرفض أي ملف مش قاعدة بيانات سهل.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::State;

// اسم قاعدة بيانات سهل، وملف البرنامج الصغير اللي بيفتكر فيه المجلد
const DB_FILE: &str = "sahl_v2.db";
const SETTINGS_FILE: &str = "sahl_passwords.json";

#[derive(Default)]
struct AppState {
    folder: Mutex<Option<PathBuf>>,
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
    // سهل شغال دلوقتي: الواجهة بتطلع رسالة «اقفل سهل الأول»
    locked: bool,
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

// مجلد البرنامج = مجلد ملف التشغيل (نفس قاعدة سهل: الاختصار مايفتحش دفتر تاني)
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
    folder.join(DB_FILE).is_file()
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

// ====================== هل سهل شغال؟ ======================

// سهل شغال = عملية سهل موجودة، أو ملف القاعدة مقفول علينا
fn sahl_running(db: &Path) -> bool {
    #[cfg(windows)]
    if process_running("sahl_desktop.exe") {
        return true;
    }
    // تفريغ الـWAL بيحتاج القاعدة تبقى مش مفتوحة عند حد تاني؛ لو رجع مشغولة يبقى فيه اتصال تاني
    if let Ok(conn) = rusqlite::Connection::open(db) {
        let _ = conn.busy_timeout(std::time::Duration::from_millis(0));
        let busy = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").is_err();
        let _ = conn.close();
        if busy {
            return true;
        }
    }
    false
}

#[cfg(windows)]
fn process_running(exe: &str) -> bool {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("tasklist")
        .args(["/FI", &format!("IMAGENAME eq {}", exe), "/NH"])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW: مفيش نافذة سوداء تطلع وتختفي
        .output();
    match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout)
            .to_ascii_lowercase()
            .contains(&exe.to_ascii_lowercase()),
        Err(_) => false,
    }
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
            // نفس قاعدة سهل: بصمة موجودة أو علامة التعيين = عليه كلمة مرور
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
        problem: String::new(),
        ready: false,
    };
    let Some(folder) = current_folder(state) else {
        dto.problem = "اختار مجلد سهل".to_string();
        return dto;
    };
    dto.folder = folder.to_string_lossy().to_string();
    let db = folder.join(DB_FILE);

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
        // مفيش جدول auth = الملف مش قاعدة بيانات سهل
        Err(_) => dto.problem = "الملف مش قاعدة بيانات سهل".to_string(),
    }
    drop(conn);

    if dto.ready && sahl_running(&db) {
        dto.locked = true;
    }
    dto
}

// ====================== الأوامر ======================

#[tauri::command]
fn state(state: State<AppState>) -> ViewDto {
    view(&state)
}

// اختيار مجلد سهل من الجهاز
#[tauri::command]
fn pick_folder(state: State<AppState>) -> ViewDto {
    let mut dlg = rfd::FileDialog::new().set_title("اختار مجلد سهل");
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
    // نفس قواعد سهل بالظبط (٦ خانات، حروف وأرقام إنجليزي)
    sahl_core::auth::check_password(&password)?;

    let Some(folder) = current_folder(&state) else {
        return Err("اختار مجلد سهل".to_string());
    };
    let db = folder.join(DB_FILE);
    if !db.is_file() {
        return Err("مفيش sahl_v2.db في المجلد ده".to_string());
    }
    if sahl_running(&db) {
        return Err("سهل مفتوح دلوقتي".to_string());
    }

    let conn = rusqlite::Connection::open(&db)
        .map_err(|e| format!("تعذّر فتح قاعدة البيانات: {}", e))?;
    let _ = conn.busy_timeout(std::time::Duration::from_millis(3000));

    // نتأكد إن الملف فعلاً قاعدة بيانات سهل قبل أي كتابة
    read_accounts(&conn).map_err(|_| "الملف مش قاعدة بيانات سهل".to_string())?;

    // نسخة أمان قبل أي كتابة (مرة واحدة كل دقيقة باسم وقتها)
    let backup = folder.join(format!(
        "{}.before-password-{}.bak",
        DB_FILE,
        chrono::Local::now().format("%Y-%m-%d_%H%M")
    ));
    if !backup.exists() {
        let p = backup.to_string_lossy().replace('\'', "''");
        conn.execute(&format!("VACUUM INTO '{}'", p), [])
            .map_err(|e| format!("تعذّر عمل نسخة أمان: {}", e))?;
    }

    let hash = sahl_core::auth::hash_password(&password);
    let changed = conn
        .execute(
            "UPDATE auth SET hash = ?1, is_set = 1, is_off = 0 WHERE role = ?2",
            rusqlite::params![hash, role],
        )
        .map_err(|e| format!("تعذّر حفظ كلمة المرور: {}", e))?;
    if changed == 0 {
        return Err("الحساب ده مش موجود في قاعدة البيانات".to_string());
    }
    // نخلي التغيير في ملف القاعدة نفسه مش في الـWAL بس
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
    drop(conn);

    Ok(view(&state))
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
            app_close
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
