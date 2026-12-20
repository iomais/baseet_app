// تثبيت البرنامج على طريقة الماك: تسحب أيقونة «سهل» على فولدر «التطبيقات»
// فينسخ ملف التشغيل وبياناته لمجلد التثبيت، يعمل اختصار على سطح المكتب،
// يسجّل نفسه في «البرامج والميزات»، ويفتح النسخة المتثبتة.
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

// اسم الاختصار على سطح المكتب
pub const SHORTCUT_NAME: &str = "سهل";

// ملف الإزالة اللي بيتحط جوه مجلد التثبيت (بيشاور عليه «البرامج والميزات»)
pub const UNINSTALL_EXE: &str = "sahl_uninstall.exe";

// اللي بيتنقل مع التثبيت
const DATA_DIRS: [&str; 2] = ["database", "backups"];
const DATA_FILES: [&str; 1] = [crate::paths::SETTINGS_FILE];

// مفتاح «البرامج والميزات» في الكنترول بانل (للمستخدم الحالي)
pub const UNINSTALL_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Sahl";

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
    fs::write(dir.join(SKIP_FILE), "portable\n").map_err(|e| format!("تعذّر حفظ الاختيار: {}", e))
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
        return Err(format!("ملف التشغيل مش موجود في {}", source.display()));
    }
    if norm(source) == norm(target) {
        return Err("البرنامج شغال من مجلد التثبيت نفسه".into());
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
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(payload))
        .map_err(|e| format!("حزمة التثبيت مش سليمة: {}", e))?;
    progress(8, "تجهيز مجلد التثبيت");
    fs::create_dir_all(target)
        .map_err(|e| format!("تعذّر إنشاء مجلد التثبيت {}: {}", target.display(), e))?;

    let mut rep = InstallReport::default();
    let total = zip.len().max(1);
    for i in 0..zip.len() {
        let mut entry = zip
            .by_index(i)
            .map_err(|e| format!("تعذّر قراءة الحزمة: {}", e))?;
        let name = entry.name().to_string();
        if name.is_empty() || name.ends_with('/') {
            continue;
        }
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
                    "تعذّر استبدال {} (لو البرنامج مفتوح، اقفله وجرب تاني): {}",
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
        return Err("الحزمة مش فيها ملف التشغيل".into());
    }
    let size = fs::metadata(&exe).map(|m| m.len()).unwrap_or(0);
    if size < 1024 * 1024 {
        return Err("ملف التشغيل في الحزمة ناقص".into());
    }
    // ملفات الواجهة لازم تكون اتفتحت كلها جنبه (الحزمة فيها البرنامج كامل مش الexe لوحده)
    if !target.join("ui").join("index.html").is_file() {
        return Err("ملفات البرنامج في الحزمة ناقصة (مفيش ui)".into());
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
    let ps = std::env::temp_dir().join("sahl_shell.ps1");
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
$s.Description='سهل — برنامج المحاسبة'\r\n\
$s.Save()\r\n\
if (-not (Test-Path $lnk)) {{ throw 'no shortcut' }}\r\n\
Write-Output $lnk\r\n"
    );
    let line = run_powershell(&script)?;
    Ok(PathBuf::from(line))
}

#[cfg(not(windows))]
pub fn make_shortcut(_exe: &Path, _name: &str) -> Result<PathBuf, String> {
    Err("الاختصار بيتعمل على ويندوز بس".into())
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
    reg_add("DisplayName", "REG_SZ", "سهل")?;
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
    Err("التسجيل في البرامج والميزات على ويندوز بس".into())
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

// إزالة البرنامج: الاختصار، السجل، وملفات البرنامج.
// البيانات (database و backups و sahl_settings.json) بتفضل مكانها إلا لو
// المستخدم وافق صريح على مسحها.
#[cfg(windows)]
pub fn remove_program(dir: &Path, exe: &Path, keep_data: bool) -> Result<(), String> {
    let _ = remove_shortcut(SHORTCUT_NAME);
    let _ = unregister_uninstall();

    // 1) ملفات البرنامج بتتشال على طول (مفيش منها حاجة شغالة دلوقتي)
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

    // 2) ملف التشغيل نفسه بيتشال بعد ما العملية تقفل
    schedule_delete(exe, dir, keep_data)?;

    if !failed.is_empty() {
        return Err(format!(
            "اتشال البرنامج، بس فيه ملفات مقدرناش نشيلها: {}",
            failed.join(" | ")
        ));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn remove_program(_dir: &Path, _exe: &Path, _keep_data: bool) -> Result<(), String> {
    Err("الإزالة على ويندوز بس".into())
}

// ملفات المستخدم اللي بتفضل بعد الإزالة لو طلب يحتفظ ببياناته
fn is_user_data(name: &str) -> bool {
    name == crate::paths::DB_DIR
        || name == crate::paths::BACKUP_DIR
        || name == crate::paths::SETTINGS_FILE
}

// حذف ملف التشغيل بعد ما العملية تقفل: سكربت cmd صغير بيتشغل بعد ثانيتين
#[cfg(windows)]
fn schedule_delete(exe: &Path, dir: &Path, keep_data: bool) -> Result<(), String> {
    let script_path = std::env::temp_dir().join("sahl_uninstall.cmd");
    let mut script = String::from("@echo off\r\n");
    script.push_str("ping -n 3 127.0.0.1 >nul\r\n");
    script.push_str(&format!("del /f /q \"{}\"\r\n", exe.display()));
    if !keep_data {
        script.push_str(&format!("rmdir /s /q \"{}\"\r\n", dir.display()));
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
        .map_err(|e| format!("تعذّر فتح النسخة المتثبتة: {}", e))?;
    Ok(())
}
