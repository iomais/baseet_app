// تثبيت البرنامج: «تثبيت سهل؟» → نسخ ملف التشغيل وبياناته لمجلد التثبيت،
// اختصار على سطح المكتب، وفتح النسخة المتثبتة.
//
// قاعدة البيانات بتقعد جنب ملف التشغيل (database/sahl.db)، فلازم تتنقل مع التثبيت:
// التثبيت الجديد عمره ما يبدأ بدفتر فاضي وبيانات المستخدم في مكان تاني.

use std::fs;
use std::path::{Path, PathBuf};

// اسم ملف التشغيل جوه مجلد التثبيت
pub const EXE_NAME: &str = "sahl_desktop.exe";

// علامة في مجلد المصدر: «البرنامج اتثبت من هنا» + مسار النسخة المتثبتة
pub const MARKER_FILE: &str = "sahl_install.txt";

// علامة «شغّله من هنا من غير تثبيت» عشان ما نسألوش كل مرة
pub const SKIP_FILE: &str = "sahl_portable.txt";

// اللي بيتنقل مع التثبيت
const DATA_DIRS: [&str; 2] = ["database", "backups"];
const DATA_FILES: [&str; 1] = [crate::paths::SETTINGS_FILE];

// مجلد التثبيت: %LOCALAPPDATA%\Programs\Sahl على ويندوز.
// SAHL_INSTALL_DIR بيغيّره (بيتستخدم في الاختبار على لينكس).
pub fn target_dir() -> Option<PathBuf> {
    if let Some(v) = std::env::var_os("SAHL_INSTALL_DIR") {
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
                return Some(p.join("Programs").join("Sahl"));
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
    fs::write(dir.join(SKIP_FILE), "portable\n")
        .map_err(|e| format!("تعذّر حفظ الاختيار: {}", e))
}

// نتيجة التثبيت (بتترجع للواجهة عشان تتأكد قبل ما تقفل)
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct InstallReport {
    pub files: usize,
    pub bytes: u64,
    // عدد الفواتير في النسخة المتثبتة بعد النسخ (إثبات إن البيانات اتنقلت)
    pub invoices: i64,
    // النسخة المتثبتة كان عندها بيانات فمستبدلناهاش
    pub kept_data: bool,
    pub shortcut: bool,
}

fn copy_tree(src: &Path, dst: &Path, rep: &mut InstallReport) -> Result<(), String> {
    if !src.is_dir() {
        return Ok(());
    }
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
            copy_tree(&from, &to, rep)?;
            continue;
        }
        if !md.is_file() {
            continue;
        }
        fs::copy(&from, &to).map_err(|e| format!("تعذّر نسخ {}: {}", from.display(), e))?;
        let after = fs::metadata(&to).map(|m| m.len()).unwrap_or(0);
        if after != md.len() {
            return Err(format!("نسخة {} مش مطابقة للأصل", from.display()));
        }
        rep.files += 1;
        rep.bytes += after;
    }
    Ok(())
}

// عدد الفواتير في ملف قاعدة بيانات (للتحقق بعد النسخ)
pub fn db_invoices(path: &Path) -> i64 {
    let Ok(conn) = rusqlite::Connection::open_with_flags(
        path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    ) else {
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
pub fn install_from(source: &Path, target: &Path, exe_name: &str) -> Result<InstallReport, String> {
    let src_exe = source.join(exe_name);
    if !src_exe.is_file() {
        return Err(format!("ملف التشغيل مش موجود في {}", source.display()));
    }
    if norm(source) == norm(target) {
        return Err("البرنامج شغال من مجلد التثبيت نفسه".into());
    }
    fs::create_dir_all(target)
        .map_err(|e| format!("تعذّر إنشاء مجلد التثبيت {}: {}", target.display(), e))?;

    let mut rep = InstallReport::default();

    // 1) ملف التشغيل
    let dst_exe = target.join(exe_name);
    if dst_exe.exists() {
        fs::remove_file(&dst_exe).map_err(|e| {
            format!(
                "تعذّر استبدال ملف التشغيل القديم (لو البرنامج متفتح من الاختصار، اقفله وجرب تاني): {}",
                e
            )
        })?;
    }
    fs::copy(&src_exe, &dst_exe).map_err(|e| format!("تعذّر نسخ ملف التشغيل: {}", e))?;
    let want = fs::metadata(&src_exe).map(|m| m.len()).unwrap_or(0);
    let got = fs::metadata(&dst_exe).map(|m| m.len()).unwrap_or(0);
    if want == 0 || want != got {
        return Err("نسخة ملف التشغيل مش مطابقة للأصل".into());
    }
    rep.files += 1;
    rep.bytes += got;

    // 2) البيانات: قاعدة البيانات والنسخ اليومية والإعدادات
    let src_db = source.join("database").join(crate::paths::DB_FILE);
    let dst_db = target.join("database").join(crate::paths::DB_FILE);
    let target_has_db = dst_db.is_file();
    if target_has_db {
        // متثبت قبل كده وعنده قاعدة بيانات: عمرنا ما بنستبدل بيانات المستخدم
        rep.kept_data = true;
    } else {
        for d in DATA_DIRS {
            copy_tree(&source.join(d), &target.join(d), &mut rep)?;
        }
        for f in DATA_FILES {
            let from = source.join(f);
            if from.is_file() {
                let to = target.join(f);
                fs::copy(&from, &to).map_err(|e| format!("تعذّر نسخ {}: {}", from.display(), e))?;
                let n = fs::metadata(&to).map(|m| m.len()).unwrap_or(0);
                rep.files += 1;
                rep.bytes += n;
            }
        }
    }

    // 3) التحقق: القاعدة اللي في مجلد التثبيت بتفتح وبتقرا، وعدد فواتيرها زي الأصل
    let src_count = if src_db.is_file() { db_invoices(&src_db) } else { -1 };
    if dst_db.is_file() {
        rep.invoices = db_invoices(&dst_db);
        if rep.invoices < 0 {
            return Err("قاعدة البيانات في مجلد التثبيت مش سليمة".into());
        }
        if src_count >= 0 && src_count != rep.invoices {
            return Err(format!(
                "عدد الفواتير في النسخة المتثبتة ({}) مش زي الأصل ({})",
                rep.invoices, src_count
            ));
        }
    }

    // 4) الاختصار على سطح المكتب
    rep.shortcut = make_shortcut(&dst_exe, "سهل").is_ok();

    Ok(rep)
}

// الاختصار على سطح المكتب (ويندوز): PowerShell بينشئ .lnk حقيقي في مسار سطح المكتب
// الحالي للمستخدم (مش مسار ثابت، عشان OneDrive ما يلخبطش).
#[cfg(windows)]
pub fn make_shortcut(exe: &Path, name: &str) -> Result<PathBuf, String> {
    let dir = exe.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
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
$s.Description='سهل — برنامج المحاسبة'\r\n\
$s.Save()\r\n\
if (-not (Test-Path $lnk)) {{ throw 'no shortcut' }}\r\n\
Write-Output $lnk\r\n"
    );
    let ps = std::env::temp_dir().join("sahl_shortcut.ps1");
    // BOM عشان PowerShell 5 يقرا العربي صح
    let mut bytes: Vec<u8> = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(script.as_bytes());
    fs::write(&ps, &bytes).map_err(|e| format!("تعذّر تجهيز الاختصار: {}", e))?;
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
        return Err(format!("تعذّر عمل الاختصار: {}", err));
    }
    let line = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Ok(PathBuf::from(line))
}

#[cfg(not(windows))]
pub fn make_shortcut(_exe: &Path, _name: &str) -> Result<PathBuf, String> {
    Err("الاختصار بيتعمل على ويندوز بس".into())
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
        .map_err(|e| format!("تعذّر فتح النسخة المتثبتة: {}", e))?;
    Ok(())
}
