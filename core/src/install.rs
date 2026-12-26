// تثبيت البرنامج على طريقة الماك: تسحب أيقونة «بسيط» على فولدر «التطبيقات»
// فينسخ ملف التشغيل وبياناته لمجلد التثبيت، يعمل اختصار على سطح المكتب،
// يسجّل نفسه في «البرامج والميزات»، ويفتح النسخة المتثبتة.
//
// قاعدة البيانات بتقعد جنب ملف التشغيل (database/baseet.db)، فلازم تتنقل مع التثبيت:
// التثبيت الجديد عمره ما يبدأ بدفتر فاضي وبيانات المستخدم في مكان تاني.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

// اسم ملف التشغيل جوه مجلد التثبيت
pub const EXE_NAME: &str = "baseet_desktop.exe";

// علامة في مجلد المصدر: «البرنامج اتثبت من هنا» + مسار النسخة المتثبتة
pub const MARKER_FILE: &str = "baseet_install.txt";

// علامة «شغّله من هنا من غير تثبيت» عشان ما نسألوش كل مرة
pub const SKIP_FILE: &str = "baseet_portable.txt";

// اسم الاختصار على سطح المكتب
pub const SHORTCUT_NAME: &str = "بسيط";

// ملف الإزالة اللي بيتحط جوه مجلد التثبيت (بيشاور عليه «البرامج والميزات»)
pub const UNINSTALL_EXE: &str = "baseet_uninstall.exe";

// اللي بيتنقل مع التثبيت (المجلدين نفسهم بيتنسخوا في copy_tree تحت)
const DATA_FILES: [&str; 1] = [crate::paths::SETTINGS_FILE];

// مفتاح «البرامج والميزات» في الكنترول بانل (للمستخدم الحالي)
pub const UNINSTALL_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Baseet";

// مجلد التثبيت: %LOCALAPPDATA%\Programs\Baseet على ويندوز.
// BASEET_INSTALL_DIR بيغيّره (بيتستخدم في الاختبار على لينكس).
pub fn target_dir() -> Option<PathBuf> {
    if let Some(v) = std::env::var_os("BASEET_INSTALL_DIR") {
        let p = PathBuf::from(v);
        if !p.as_os_str().is_empty() {
            return Some(p);
        }
    }
    #[cfg(windows)]
    {
        if let Some(v) = std::env::var_os("LOCALAPPDATA") {
            let p = PathBuf::from(v);
            if !p.as_os_str().is_empty() {
                return Some(p.join("Programs").join("Baseet"));
            }
        }
    }
    None
}

fn norm(p: &Path) -> String {
    let q = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let s = q.to_string_lossy().to_string();
    if cfg!(windows) {
        s.to_lowercase()
    } else {
        s
    }
}

// البرنامج شغال من مجلد التثبيت نفسه؟
pub fn is_installed_in(exe: &Path) -> bool {
    let Some(dir) = exe.parent() else {
        return false;
    };
    let Some(t) = target_dir() else {
        return false;
    };
    norm(dir) == norm(&t)
}

// ---------------- حالة التثبيت ----------------

// نسخة «بسيط» المتثبتة على الجهاز (من «البرامج والميزات»)، وبتتأكد إن ملف التشغيل لسه موجود
#[cfg(windows)]
fn registry_version() -> Option<String> {
    let mut cmd = std::process::Command::new("reg");
    cmd.args(["query", UNINSTALL_KEY, "/v", "DisplayVersion"]);
    crate::update::hide_window(&mut cmd);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    for line in text.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 3 && parts[0] == "DisplayVersion" {
            return Some(parts[2].to_string());
        }
    }
    None
}

#[cfg(not(windows))]
fn registry_version() -> Option<String> {
    None
}

// إصدار البرنامج اللي جوه حزمة المثبت: بيتقرا من manifest.json اللي جوه الحزمة،
// عشان المثبت يقارن ويُسجّل نفس إصدار البرنامج اللي هو شايله بالظبط.
pub fn payload_version(payload: &[u8]) -> Option<String> {
    use std::io::Read;
    let bytes = payload_zip(payload).ok()?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
    let mut entry = zip.by_name("manifest.json").ok()?;
    let mut text = String::new();
    entry.read_to_string(&mut text).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let s = v.get("version")?.as_str()?.trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

// حزمة المثبت بقت xz حوالين zip مخزّن من غير ضغط (xz هو اللي بيضغط، وzip بيفضل
// بنفس شكله اللي كل الكود بيقراه). الدالة دي بترجّع بايتات الـzip.
pub fn payload_zip(payload: &[u8]) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut out = Vec::new();
    xz2::read::XzDecoder::new(payload)
        .read_to_end(&mut out)
        .map_err(|e| format!("حزمة التثبيت غير سليمة: {}", e))?;
    if out.is_empty() {
        return Err("حزمة التثبيت فاضية".into());
    }
    Ok(out)
}

// استخراج ملف واحد من حزمة المثبت (زي ملف التشغيل) لمكان على القرص.
// بيتستخدم للنسخة المحمولة: المستخدم بيسحب الأيقونة بره النافذة فينسخ ملف البرنامج
// نفسه زي ما هو، من غير تثبيت.
pub fn extract_payload_entry(payload: &[u8], name: &str, dest: &Path) -> Result<(), String> {
    use std::io::Read;
    let bytes = payload_zip(payload)?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|e| format!("تعذّر فتح حزمة المثبت: {}", e))?;
    let mut entry = zip
        .by_name(name)
        .map_err(|e| format!("تعذّر قراءة {} من الحزمة: {}", name, e))?;
    let mut buf = Vec::with_capacity(entry.size() as usize);
    entry
        .read_to_end(&mut buf)
        .map_err(|e| format!("تعذّر قراءة {}: {}", name, e))?;
    if let Some(dir) = dest.parent() {
        fs::create_dir_all(dir)
            .map_err(|e| format!("تعذّر تجهيز مجلد النسخة المحمولة: {}", e))?;
    }
    fs::write(dest, &buf).map_err(|e| format!("تعذّر كتابة النسخة المحمولة: {}", e))?;
    Ok(())
}

pub fn installed_version() -> Option<String> {
    let v = registry_version()?;
    let v = v.trim().to_string();
    if v.is_empty() {
        return None;
    }
    // السجل ممكن يفضل من تثبيت اتشال باليد: لازم ملف التشغيل يكون موجود
    let exe = target_dir()?.join(EXE_NAME);
    if !exe.is_file() {
        return None;
    }
    Some(v)
}

// مقارنة نسخ على شكل 0.6.26 (أي جزء مش رقم بيتجاهل)
pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    fn parts(v: &str) -> Vec<u64> {
        v.split(|c: char| !c.is_ascii_digit())
            .filter(|s| !s.is_empty())
            .map(|s| s.parse::<u64>().unwrap_or(0))
            .collect()
    }
    let mut x = parts(a);
    let mut y = parts(b);
    let n = x.len().max(y.len());
    x.resize(n, 0);
    y.resize(n, 0);
    x.cmp(&y)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallState {
    // مفيش نسخة متثبتة: تثبيت أول مرة
    Fresh,
    // المتثبت أقدم: تحديث
    Update,
    // نفس النسخة: مفيش تثبيت
    Same,
    // المتثبت أحدث: مفيش رجوع لنسخة أقدم
    Older,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct InstallDecision {
    pub state: InstallState,
    pub installed: String,
    pub incoming: String,
}

// القرار قبل أي كتابة: هل نثبت، نحدّث، ولا نرفض؟
pub fn check_install(version: &str) -> InstallDecision {
    let installed = installed_version();
    let (state, shown) = match &installed {
        None => (InstallState::Fresh, String::new()),
        Some(v) => {
            let st = match compare_versions(v, version) {
                std::cmp::Ordering::Less => InstallState::Update,
                std::cmp::Ordering::Equal => InstallState::Same,
                std::cmp::Ordering::Greater => InstallState::Older,
            };
            (st, v.clone())
        }
    };
    InstallDecision {
        state,
        installed: shown,
        incoming: version.to_string(),
    }
}

// ملفات المستخدم في جذر مجلد التثبيت: عمر التنضيف ما بيلمسها
fn is_user_file(name: &str) -> bool {
    if name == crate::paths::DB_DIR || name == crate::paths::BACKUP_DIR {
        return true;
    }
    // أي ملف إعدادات (بالاسم الجديد أو القديم) بيتحمى
    if name.ends_with("_settings.json") {
        return true;
    }
    name == crate::paths::DB_FILE
        || name == crate::paths::MATCHING_DB_FILE
        || name == MARKER_FILE
        || name == SKIP_FILE
}

// ملف بيقول البرنامج حطّ إيه بنفسه في مجلد التثبيت. التنضيف بيمسح الملفات اللي
// البرنامج نفسه حطّها زمان ومش في النسخة الجديدة — وأي حاجة تانية للمستخدم بتفضل.
pub const INSTALLED_MANIFEST: &str = "installed_files.json";

fn read_manifest(target: &Path) -> HashSet<String> {
    let path = target.join(INSTALLED_MANIFEST);
    let Ok(text) = fs::read_to_string(&path) else {
        return HashSet::new();
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
        return HashSet::new();
    };
    v.get("files")
        .and_then(|f| f.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str())
                .map(|x| x.replace('\\', "/"))
                .collect()
        })
        .unwrap_or_default()
}

fn write_manifest(target: &Path, files: &HashSet<String>) -> std::io::Result<()> {
    let mut list: Vec<&String> = files.iter().collect();
    list.sort();
    let body = serde_json::json!({ "files": list });
    let path = target.join(INSTALLED_MANIFEST);
    let tmp = target.join(format!("{}.tmp", INSTALLED_MANIFEST));
    fs::write(&tmp, serde_json::to_string_pretty(&body)?)?;
    fs::rename(&tmp, &path)
}

// تنضيف وقت التثبيت: بيمسح بس الملفات اللي البرنامج نفسه حطّها في نسخة قديمة
// (المسجلة في المانيفست) ومش موجودة في النسخة الجديدة. ملفات المستخدم ما بتتلمسش،
// ولو مفيش مانيفست (نسخة قديمة) مفيش أي حاجة بتتشال.
fn cleanup_stale(target: &Path, keep: &HashSet<String>) -> u64 {
    let previous = read_manifest(target);
    if previous.is_empty() {
        return 0;
    }
    cleanup_stale_list(target, &previous, keep)
}

fn cleanup_stale_list(target: &Path, previous: &HashSet<String>, keep: &HashSet<String>) -> u64 {
    let mut removed = 0u64;
    let mut dirs: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();
    for rel in previous {
        if keep.contains(rel) || rel.is_empty() {
            continue;
        }
        // حماية زيادة: بيانات المستخدم ما بتتشال حتى لو اتكتبت في المانيفست بالغلط
        let base = rel.rsplit('/').next().unwrap_or(rel);
        let top = rel.split('/').next().unwrap_or(rel);
        if is_user_file(base)
            || top == crate::paths::DB_DIR
            || top == crate::paths::BACKUP_DIR
        {
            continue;
        }
        let path = target.join(rel);
        if !path.is_file() {
            continue;
        }
        if fs::remove_file(&path).is_ok() {
            removed += 1;
            if let Some(p) = path.parent() {
                dirs.insert(p.to_path_buf());
            }
        }
    }
    // المجلدات اللي فضلت فاضية من ملفات البرنامج بتتشال (الأعمق الأول)
    let mut dirs: Vec<PathBuf> = dirs.into_iter().collect();
    dirs.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
    for d in dirs {
        let _ = fs::remove_dir(&d);
    }
    removed
}

// مسار النسخة المتثبتة اللي اتثبتت من المجلد ده (لو العلامة موجودة)
pub fn marker_target(dir: &Path) -> Option<PathBuf> {
    let raw = fs::read_to_string(dir.join(MARKER_FILE)).ok()?;
    let line = raw.lines().next().unwrap_or("").trim().to_string();
    if line.is_empty() {
        None
    } else {
        Some(PathBuf::from(line))
    }
}

pub fn write_marker(dir: &Path, target: &Path) -> Result<(), String> {
    fs::write(dir.join(MARKER_FILE), format!("{}\n", target.display()))
        .map_err(|e| format!("تعذّر كتابة علامة التثبيت: {}", e))
}

pub fn is_skipped(dir: &Path) -> bool {
    dir.join(SKIP_FILE).is_file()
}

pub fn write_skip(dir: &Path) -> Result<(), String> {
    fs::write(dir.join(SKIP_FILE), "portable\n").map_err(|e| format!("تعذّر حفظ الاختيار: {}", e))
}

// نتيجة التثبيت (بتترجع للواجهة عشان تتأكد قبل ما تقفل)
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct InstallReport {
    pub files: usize,
    pub bytes: u64,
    // عدد الملفات القديمة اللي اتشالت وقت التحديث
    pub removed: u64,
    // عدد الفواتير في النسخة المتثبتة بعد النسخ (إثبات إن البيانات اتنقلت)
    pub invoices: i64,
    // النسخة المتثبتة كان عندها بيانات فمستبدلناهاش
    pub kept_data: bool,
    pub shortcut: bool,
    // اتسجّل في «البرامج والميزات»
    pub registered: bool,
}

fn copy_tree(
    src: &Path,
    dst: &Path,
    rep: &mut InstallReport,
    progress: &mut dyn FnMut(u8, &str),
    at: u8,
    label: &str,
) -> Result<(), String> {
    if !src.is_dir() {
        return Ok(());
    }
    progress(at, label);
    fs::create_dir_all(dst).map_err(|e| format!("تعذّر إنشاء {}: {}", dst.display(), e))?;
    let entries = fs::read_dir(src).map_err(|e| format!("تعذّر قراءة {}: {}", src.display(), e))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("تعذّر قراءة {}: {}", src.display(), e))?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        let md = entry
            .metadata()
            .map_err(|e| format!("تعذّر قراءة معلومات {}: {}", from.display(), e))?;
        if md.is_dir() {
            copy_tree(&from, &to, rep, progress, at, label)?;
            continue;
        }
        if !md.is_file() {
            continue;
        }
        // ملف قفل التشغيل مش بيانات: ما يتنقلش مع التثبيت
        if entry.file_name().to_string_lossy() == crate::single::DATA_LOCK_FILE {
            continue;
        }
        fs::copy(&from, &to).map_err(|e| format!("تعذّر نسخ {}: {}", from.display(), e))?;
        let after = fs::metadata(&to).map(|m| m.len()).unwrap_or(0);
        if after != md.len() {
            return Err(format!("نسخة {} غير مطابقة للأصل", from.display()));
        }
        rep.files += 1;
        rep.bytes += after;
    }
    Ok(())
}

// عدد الفواتير في ملف قاعدة بيانات (للتحقق بعد النسخ)
pub fn db_invoices(path: &Path) -> i64 {
    let Ok(conn) =
        rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
    else {
        return -1;
    };
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM invoices", [], |r| r.get(0))
        .unwrap_or(-1);
    let ok: String = conn
        .query_row("PRAGMA quick_check", [], |r| r.get(0))
        .unwrap_or_default();
    if ok != "ok" {
        return -1;
    }
    n
}

// التثبيت نفسه: من مجلد المصدر (اللي فيه ملف التشغيل الشغال) لمجلد التثبيت.
// لازم القاعدة تكون مقفولة قبل النداء ده عشان النسخ يبقى من ملف متسق.
pub fn install_from(
    source: &Path,
    target: &Path,
    exe_name: &str,
    version: &str,
    progress: &mut dyn FnMut(u8, &str),
) -> Result<InstallReport, String> {
    let src_exe = source.join(exe_name);
    if !src_exe.is_file() {
        return Err(format!("ملف التشغيل غير موجود في {}", source.display()));
    }
    if norm(source) == norm(target) {
        return Err("البرنامج يعمل من مجلد التثبيت نفسه".into());
    }
    progress(5, "تجهيز مجلد التثبيت");
    fs::create_dir_all(target)
        .map_err(|e| format!("تعذّر إنشاء مجلد التثبيت {}: {}", target.display(), e))?;

    let mut rep = InstallReport::default();

    // 1) ملف التشغيل
    progress(12, "نسخ ملف التشغيل");
    let dst_exe = target.join(exe_name);
    if dst_exe.exists() {
        fs::remove_file(&dst_exe).map_err(|e| {
            format!(
                "تعذّر استبدال ملف التشغيل القديم (إذا كان البرنامج مفتوحًا من الاختصار، فأغلقه ثم أعد المحاولة): {}",
                e
            )
        })?;
    }
    fs::copy(&src_exe, &dst_exe).map_err(|e| format!("تعذّر نسخ ملف التشغيل: {}", e))?;
    let want = fs::metadata(&src_exe).map(|m| m.len()).unwrap_or(0);
    let got = fs::metadata(&dst_exe).map(|m| m.len()).unwrap_or(0);
    if want == 0 || want != got {
        return Err("نسخة ملف التشغيل غير مطابقة للأصل".into());
    }
    rep.files += 1;
    rep.bytes += got;
    progress(55, "نسخ ملف التشغيل");

    // 2) البيانات: قاعدة البيانات والنسخ اليومية والإعدادات
    let src_db = source.join("database").join(crate::paths::DB_FILE);
    let dst_db = target.join("database").join(crate::paths::DB_FILE);
    if dst_db.is_file() {
        // متثبت قبل كده وعنده قاعدة بيانات: عمرنا ما بنستبدل بيانات المستخدم
        rep.kept_data = true;
    } else {
        copy_tree(
            &source.join("database"),
            &target.join("database"),
            &mut rep,
            progress,
            66,
            "نسخ قاعدة البيانات",
        )?;
        copy_tree(
            &source.join("backups"),
            &target.join("backups"),
            &mut rep,
            progress,
            78,
            "نسخ النسخ الاحتياطية",
        )?;
        for f in DATA_FILES {
            let from = source.join(f);
            if from.is_file() {
                progress(84, "نسخ الإعدادات");
                let to = target.join(f);
                fs::copy(&from, &to).map_err(|e| format!("تعذّر نسخ {}: {}", from.display(), e))?;
                let n = fs::metadata(&to).map(|m| m.len()).unwrap_or(0);
                rep.files += 1;
                rep.bytes += n;
            }
        }
    }

    // 3) التحقق: القاعدة اللي في مجلد التثبيت بتفتح وبتقرا، وعدد فواتيرها زي الأصل
    let src_count = if src_db.is_file() {
        db_invoices(&src_db)
    } else {
        -1
    };
    if dst_db.is_file() {
        rep.invoices = db_invoices(&dst_db);
        if rep.invoices < 0 {
            return Err("قاعدة البيانات في مجلد التثبيت غير سليمة".into());
        }
        if src_count >= 0 && src_count != rep.invoices {
            return Err(format!(
                "عدد الفواتير في النسخة المثبَّتة ({}) لا يطابق الأصل ({})",
                rep.invoices, src_count
            ));
        }
    }

    // 4) الاختصار على سطح المكتب
    progress(90, "عمل الاختصار");
    rep.shortcut = make_shortcut(&dst_exe, SHORTCUT_NAME).is_ok();

    // 5) التسجيل في «البرامج والميزات»
    progress(96, "التسجيل في البرامج والميزات");
    rep.registered = register_uninstall(target, &dst_exe, version).is_ok();

    progress(100, "تم");
    Ok(rep)
}

// تثبيت من حزمة المثبت: الحزمة (zip) جواها ملف التشغيل وملفات الواجهة،
// وبتتفك في مجلد التثبيت. ملفات المستخدم (database و backups و الإعدادات)
// مش موجودة في الحزمة، فإعادة التثبيت ما بتمسحش بياناته.
pub fn install_payload(
    payload: &[u8],
    target: &Path,
    version: &str,
    progress: &mut dyn FnMut(u8, &str),
) -> Result<InstallReport, String> {
    let bytes = payload_zip(payload)?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|e| format!("حزمة التثبيت غير سليمة: {}", e))?;
    // قبل أي كتابة: هل فيه نسخة متثبتة؟ نفس النسخة أو أحدث = مفيش تثبيت
    let decision = check_install(version);
    match decision.state {
        InstallState::Same => {
            return Err(format!(
                "بسيط مثبَّت بالفعل بالنسخة {}، ولا حاجة لإعادة التثبيت.",
                version
            ))
        }
        InstallState::Older => {
            return Err(format!(
                "النسخة المثبَّتة ({}) أحدث من نسخة الملف ({}). لا يمكن الرجوع إلى نسخة أقدم.",
                decision.installed, version
            ))
        }
        _ => {}
    }

    progress(8, "تجهيز مجلد التثبيت");
    fs::create_dir_all(target)
        .map_err(|e| format!("تعذّر إنشاء مجلد التثبيت {}: {}", target.display(), e))?;

    let mut rep = InstallReport::default();
    let mut keep: HashSet<String> = HashSet::new();
    let total = zip.len().max(1);
    for i in 0..zip.len() {
        let mut entry = zip
            .by_index(i)
            .map_err(|e| format!("تعذّر قراءة الحزمة: {}", e))?;
        let name = entry.name().to_string();
        if name.is_empty() || name.ends_with('/') {
            continue;
        }
        keep.insert(name.clone());
        // حماية: مفيش ملف يطلع بره مجلد التثبيت
        if name.contains("..") || name.starts_with('/') || name.starts_with('\\') || name.contains(':') {
            return Err(format!("مسار غير مسموح في الحزمة: {}", name));
        }
        let out = target.join(&name);
        if let Some(d) = out.parent() {
            fs::create_dir_all(d).map_err(|e| format!("تعذّر إنشاء {}: {}", d.display(), e))?;
        }
        if out.exists() {
            fs::remove_file(&out).map_err(|e| {
                format!(
                    "تعذّر استبدال {} (إذا كان البرنامج مفتوحًا، فأغلقه ثم أعد المحاولة): {}",
                    out.display(),
                    e
                )
            })?;
        }
        let mut w = fs::File::create(&out).map_err(|e| format!("تعذّر كتابة {}: {}", out.display(), e))?;
        std::io::copy(&mut entry, &mut w).map_err(|e| format!("تعذّر نسخ {}: {}", out.display(), e))?;
        let n = fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
        rep.files += 1;
        rep.bytes += n;
        let pct = 10 + ((i + 1) * 60 / total) as u8;
        progress(pct, "نسخ ملفات البرنامج");
    }

    let exe = target.join(EXE_NAME);
    if !exe.is_file() {
        return Err("الحزمة لا تحتوي على ملف التشغيل".into());
    }
    let size = fs::metadata(&exe).map(|m| m.len()).unwrap_or(0);
    if size < 1024 * 1024 {
        return Err("ملف التشغيل في الحزمة ناقص".into());
    }
    // ملفات الواجهة لازم تكون اتفتحت كلها جنبه (الحزمة فيها البرنامج كامل مش الexe لوحده)
    if !target.join("ui").join("index.html").is_file() {
        return Err("ملفات البرنامج في الحزمة ناقصة (لا يوجد ui)".into());
    }

    // تنضيف: ملفات النسخة القديمة اللي البرنامج نفسه حطّها ومش في الحزمة دي بتتشال.
    // ملفات المستخدم (أي حاجة مش في مانيفست التثبيت) ما بتتلمسش خالص.
    rep.removed = cleanup_stale(target, &keep);
    // مانيفست النسخة الجديدة: بيسجّل اللي البرنامج حطّه، وعليه بيتحدد تنضيف المرة الجاية
    if write_manifest(target, &keep).is_err() {
        // مش مشكلة توقف التثبيت: أسوأ حاجة إن تنضيف النسخة الجاية ما يحصلش
    }

    // الاختصار على سطح المكتب
    progress(76, "عمل الاختصار");
    rep.shortcut = make_shortcut(&exe, SHORTCUT_NAME).is_ok();

    // التسجيل في «البرامج والميزات»
    progress(88, "التسجيل في البرامج والميزات");
    rep.registered = register_uninstall(target, &exe, version).is_ok();

    // القاعدة اللي في مجلد التثبيت (لو موجودة من قبل) لازم تكون سليمة
    let db = target.join("database").join(crate::paths::DB_FILE);
    if db.is_file() {
        rep.kept_data = true;
        rep.invoices = db_invoices(&db);
    }

    progress(100, "تم");
    Ok(rep)
}

// ====================== سطح المكتب ======================

#[cfg(windows)]
fn run_powershell(script: &str) -> Result<String, String> {
    let ps = std::env::temp_dir().join("baseet_shell.ps1");
    // BOM عشان PowerShell 5 يقرا العربي صح
    let mut bytes: Vec<u8> = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(script.as_bytes());
    fs::write(&ps, &bytes).map_err(|e| format!("تعذّر تجهيز الأمر: {}", e))?;
    let mut cmd = std::process::Command::new("powershell");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-File",
        &ps.to_string_lossy().to_string(),
    ]);
    crate::update::hide_window(&mut cmd);
    let out = cmd
        .output()
        .map_err(|e| format!("تعذّر تشغيل PowerShell: {}", e))?;
    let _ = fs::remove_file(&ps);
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(format!("تعذّر تنفيذ الأمر: {}", err));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[cfg(windows)]
pub fn make_shortcut(exe: &Path, name: &str) -> Result<PathBuf, String> {
    let dir = exe
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let exe_s = exe.display().to_string().replace('\'', "''");
    let dir_s = dir.display().to_string().replace('\'', "''");
    let script = format!(
        "$ErrorActionPreference='Stop'\r\n\
$desktop=[Environment]::GetFolderPath('Desktop')\r\n\
if (-not $desktop) {{ throw 'no desktop' }}\r\n\
$lnk=Join-Path $desktop '{name}.lnk'\r\n\
$s=(New-Object -ComObject WScript.Shell).CreateShortcut($lnk)\r\n\
$s.TargetPath='{exe_s}'\r\n\
$s.WorkingDirectory='{dir_s}'\r\n\
$s.IconLocation='{exe_s},0'\r\n\
$s.Description='بسيط — برنامج المحاسبة'\r\n\
$s.Save()\r\n\
if (-not (Test-Path $lnk)) {{ throw 'no shortcut' }}\r\n\
Write-Output $lnk\r\n"
    );
    let line = run_powershell(&script)?;
    Ok(PathBuf::from(line))
}

#[cfg(not(windows))]
pub fn make_shortcut(_exe: &Path, _name: &str) -> Result<PathBuf, String> {
    Err("الاختصار يُنشأ على ويندوز فقط".into())
}

#[cfg(windows)]
pub fn remove_shortcut(name: &str) -> Result<(), String> {
    let script = format!(
        "$desktop=[Environment]::GetFolderPath('Desktop')\r\n\
$lnk=Join-Path $desktop '{name}.lnk'\r\n\
if (Test-Path $lnk) {{ Remove-Item $lnk -Force }}\r\n"
    );
    run_powershell(&script).map(|_| ())
}

#[cfg(not(windows))]
pub fn remove_shortcut(_name: &str) -> Result<(), String> {
    Ok(())
}

// ====================== البرامج والميزات ======================

#[cfg(windows)]
fn reg_add(name: &str, ty: &str, value: &str) -> Result<(), String> {
    let mut cmd = std::process::Command::new("reg");
    cmd.args(["add", UNINSTALL_KEY, "/v", name, "/t", ty, "/d", value, "/f"]);
    crate::update::hide_window(&mut cmd);
    let out = cmd
        .output()
        .map_err(|e| format!("تعذّر تشغيل reg: {}", e))?;
    if !out.status.success() {
        return Err(format!(
            "تعذّر التسجيل في البرامج والميزات: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

// مدخل في «البرامج والميزات»: الاسم والإصدار والناشر والأيقونة وأمر الإزالة
#[cfg(windows)]
pub fn register_uninstall(target: &Path, exe: &Path, version: &str) -> Result<(), String> {
    let size_kb = dir_size(target) / 1024;
    let date = chrono::Local::now().format("%Y%m%d").to_string();
    let exe_s = exe.display().to_string();
    reg_add("DisplayName", "REG_SZ", "بسيط")?;
    reg_add("DisplayVersion", "REG_SZ", version)?;
    reg_add("Publisher", "REG_SZ", "Iomais")?;
    reg_add("DisplayIcon", "REG_SZ", &format!("{},0", exe_s))?;
    reg_add("InstallLocation", "REG_SZ", &target.display().to_string())?;
    // الإزالة بتبقى من ملف الإزالة اللي جنب البرنامج؛ ولو مش موجود (نسخة قديمة) من ملف التشغيل
    let uninstaller = target.join(UNINSTALL_EXE);
    let uninstall_cmd = if uninstaller.is_file() {
        format!("\"{}\"", uninstaller.display())
    } else {
        format!("\"{}\" --uninstall", exe_s)
    };
    reg_add("UninstallString", "REG_SZ", &uninstall_cmd)?;
    reg_add("InstallDate", "REG_SZ", &date)?;
    reg_add("EstimatedSize", "REG_DWORD", &size_kb.max(1).to_string())?;
    reg_add("NoModify", "REG_DWORD", "1")?;
    reg_add("NoRepair", "REG_DWORD", "1")?;
    Ok(())
}

#[cfg(not(windows))]
pub fn register_uninstall(_target: &Path, _exe: &Path, _version: &str) -> Result<(), String> {
    Err("التسجيل في البرامج والميزات متاح على ويندوز فقط".into())
}

#[cfg(windows)]
pub fn unregister_uninstall() -> Result<(), String> {
    let mut cmd = std::process::Command::new("reg");
    cmd.args(["delete", UNINSTALL_KEY, "/f"]);
    crate::update::hide_window(&mut cmd);
    let _ = cmd.output();
    Ok(())
}

#[cfg(not(windows))]
pub fn unregister_uninstall() -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
fn dir_size(dir: &Path) -> u64 {
    let mut total = 0u64;
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if let Ok(md) = entry.metadata() {
            if md.is_dir() {
                total += dir_size(&p);
            } else {
                total += md.len();
            }
        }
    }
    total
}

// ====================== الإزالة ======================

// رسالة «البرنامج مفتوح»: بتطلع قبل أي حذف، ومفيش أي حاجة بتتلمس قبلها.
pub const ERR_PROGRAM_RUNNING: &str =
    "البرنامج مفتوح الآن. أغلق نافذة «بسيط» أولًا، ثم اضغط «حاول مرة أخرى». لم يُحذف أي شيء.";

// البرنامج شغال دلوقتي؟ بنسأل نفس قفل النسخة الواحدة اللي البرنامج نفسه بياخده،
// فالإجابة هي نفسها اللي البرنامج بيعرفها: مفيش عملية تانية ولا ملف قفل قديم بيأثر.
pub fn program_is_running() -> bool {
    match crate::single::acquire() {
        Some(lock) => {
            drop(lock);
            false
        }
        None => true,
    }
}

// إزالة آمنة: بتتأكد الأول إن البرنامج مش شغال، وبتاخد القفل وتفضل ماسكاه لحد ما
// الإزالة تخلص، فمستحيل البرنامج يفتح في نص الإزالة. لو البرنامج شغال بترجع
// ERR_PROGRAM_RUNNING من غير ما تلمس أي ملف.
pub fn remove_program_if_closed(dir: &Path, exe: &Path, keep_data: bool) -> Result<(), String> {
    let Some(lock) = crate::single::acquire() else {
        return Err(ERR_PROGRAM_RUNNING.to_string());
    };
    let result = remove_program(dir, exe, keep_data);
    drop(lock);
    result
}

// إزالة البرنامج: ملفاته، وبعد النجاح الاختصار والسجل.
// البيانات (database و backups و baseet_settings.json) بتفضل مكانها إلا لو
// المستخدم وافق صريح على مسحها.
#[cfg(windows)]
pub fn remove_program(dir: &Path, exe: &Path, keep_data: bool) -> Result<(), String> {
    // 1) ملفات البرنامج بتتشال الأول. الاختصار والسجل بيتشالوا بعد النجاح، عشان لو
    //    ملف فشل يفضل للبرنامج مدخل في «البرامج والميزات» يقدر يعيد المحاولة منه.
    let mut failed: Vec<String> = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if norm(&p) == norm(exe) {
                continue; // ملف التشغيل بيتشال بعدين، وهو شغال دلوقتي
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if keep_data && is_user_data(&name) {
                continue;
            }
            let r = if p.is_dir() {
                fs::remove_dir_all(&p)
            } else {
                fs::remove_file(&p)
            };
            if let Err(e) = r {
                failed.push(format!("{}: {}", p.display(), e));
            }
        }
    }

    if !failed.is_empty() {
        return Err(format!(
            "تعذّرت إزالة بعض ملفات البرنامج، والبرنامج لسه مسجّل في «البرامج والميزات»: {}",
            failed.join(" | ")
        ));
    }

    // 2) الاختصار والسجل بعد ما الملفات اتشالت
    let _ = remove_shortcut(SHORTCUT_NAME);
    let _ = unregister_uninstall();

    // 3) ملف الإزالة نفسه بيتشال بعد ما العملية تقفل
    schedule_delete(exe, dir, keep_data)?;
    Ok(())
}

#[cfg(not(windows))]
pub fn remove_program(_dir: &Path, _exe: &Path, _keep_data: bool) -> Result<(), String> {
    Err("الإزالة متاحة على ويندوز فقط".into())
}

// ملفات المستخدم اللي بتفضل بعد الإزالة لو طلب يحتفظ ببياناته
#[cfg(windows)]
fn is_user_data(name: &str) -> bool {
    // مجلد القاعدة والنسخ بيتحموا كاسم مجلد، وأي ملف إعدادات (جديد أو قديم) بيتحمى باسمه
    name == crate::paths::DB_DIR
        || name == crate::paths::BACKUP_DIR
        || name == crate::paths::SETTINGS_FILE
        || name.ends_with("_settings.json")
}

// حذف ملف الإزالة نفسه بعد ما العملية تقفل: بيعيد المحاولة لحد ما الملف يتشال،
// لأن الملف مقفول طول ما نافذة الإزالة مفتوحة (المستخدم ممكن يفضل على شاشة «تمت الإزالة»).
#[cfg(windows)]
fn schedule_delete(exe: &Path, dir: &Path, keep_data: bool) -> Result<(), String> {
    let script_path = std::env::temp_dir().join("baseet_uninstall.cmd");
    let mut script = String::from("@echo off\r\nsetlocal\r\n");
    script.push_str(&format!("set \"EXE={}\"\r\n", exe.display()));
    script.push_str(&format!("set \"DIR={}\"\r\n", dir.display()));
    // 40 محاولة (~ثانية بين كل واحدة) وبعدها منكمل: لو الملف اتشال بدري الحلقة بتخلص فورًا
    script.push_str("for /l %%i in (1,1,40) do (\r\n");
    script.push_str("  if exist \"%EXE%\" (\r\n");
    script.push_str("    del /f /q \"%EXE%\" >nul 2>&1\r\n");
    script.push_str("    ping -n 2 127.0.0.1 >nul\r\n");
    script.push_str("  )\r\n");
    script.push_str(")\r\n");
    if !keep_data {
        script.push_str("rmdir /s /q \"%DIR%\" >nul 2>&1\r\n");
    }
    script.push_str("(goto) 2>nul & del \"%~f0\"\r\n");
    fs::write(&script_path, script.as_bytes())
        .map_err(|e| format!("تعذّر تجهيز حذف ملف التشغيل: {}", e))?;
    let mut cmd = std::process::Command::new("cmd");
    cmd.args(["/C", &script_path.to_string_lossy().to_string()]);
    crate::update::hide_window(&mut cmd);
    cmd.spawn()
        .map_err(|e| format!("تعذّر جدولة حذف ملف التشغيل: {}", e))?;
    Ok(())
}

// فتح النسخة المتثبتة (من غير نافذة كونسول)
pub fn launch(exe: &Path) -> Result<(), String> {
    let dir = exe
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let mut cmd = std::process::Command::new(exe);
    cmd.current_dir(dir);
    crate::update::hide_window(&mut cmd);
    cmd.spawn()
        .map_err(|e| format!("تعذّر فتح النسخة المثبَّتة: {}", e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let mut d = std::env::temp_dir();
        d.push(format!("baseet-cleanup-{}-{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn touch(dir: &Path, rel: &str) {
        let p = dir.join(rel);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&p, b"x").unwrap();
    }

    #[test]
    fn cleanup_removes_only_what_the_program_installed() {
        let dir = tmp("manifest");
        // النسخة القديمة: البرنامج حط الملفين دول
        touch(&dir, "baseet.exe");
        touch(&dir, "ui/old.html");
        // المستخدم حط الملفين دول بنفسه
        touch(&dir, "كشف الحساب.xlsx");
        touch(&dir, "ملفاتي/يناير.xlsx");

        let previous: HashSet<String> = ["baseet.exe", "ui/old.html"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let keep: HashSet<String> = ["baseet.exe"].iter().map(|s| s.to_string()).collect();

        let removed = cleanup_stale_list(&dir, &previous, &keep);

        assert_eq!(removed, 1, "لازم يتشال ملف واحد بس (اللي البرنامج حطه)");
        assert!(dir.join("baseet.exe").is_file(), "الملف اللي في النسخة الجديدة اتشال");
        assert!(!dir.join("ui/old.html").exists(), "ملف قديم من البرنامج ما اتشالش");
        assert!(dir.join("كشف الحساب.xlsx").is_file(), "ملف المستخدم في الجذر اتشال");
        assert!(dir.join("ملفاتي/يناير.xlsx").is_file(), "ملف المستخدم جوه مجلد اتشال");
    }

    #[test]
    fn no_manifest_means_nothing_is_deleted() {
        let dir = tmp("nomanifest");
        touch(&dir, "baseet.exe");
        touch(&dir, "أي حاجة.xlsx");
        let keep: HashSet<String> = ["baseet.exe"].iter().map(|s| s.to_string()).collect();
        // من غير مانيفست: نسخة قديمة، فمفيش أي حاجة بتتشال
        assert_eq!(cleanup_stale(&dir, &keep), 0);
        assert!(dir.join("أي حاجة.xlsx").is_file());
    }

    #[test]
    fn manifest_round_trip_and_protected_names() {
        let dir = tmp("roundtrip");
        let files: HashSet<String> = ["baseet.exe", "ui/index.html"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        write_manifest(&dir, &files).unwrap();
        assert_eq!(read_manifest(&dir), files);
        // حتى لو اسم محمي دخل المانيفست، ما بيتشالش
        touch(&dir, "backups/old.json");
        let previous: HashSet<String> = ["backups/old.json"].iter().map(|s| s.to_string()).collect();
        let keep: HashSet<String> = HashSet::new();
        assert_eq!(cleanup_stale_list(&dir, &previous, &keep), 0);
        assert!(dir.join("backups/old.json").is_file());
    }
}
