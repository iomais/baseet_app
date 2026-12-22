use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

// قاعدة البيانات الأساسية (SQLite).
pub const DB_FILE: &str = "baseet.db";

// أسماء القاعدة القديمة: بتتنقل للاسم الجديد أول تشغيل، والقديم بيتحفظ في نسخة أمان
// جوه backups/before-rename-<وقت> قبل ما يتشال.
pub const LEGACY_DB_FILES: [&str; 2] = ["sahl.db", "sahl_v2.db"];

// ذاكرة استيراد matching في قاعدة بيانات لوحدها (برضه جوه مجلد database)
pub const MATCHING_DB_FILE: &str = "baseet_matching.db";
pub const LEGACY_MATCHING_DB_FILES: [&str; 2] = ["sahl_matching.db", "sahl_v2_matching.db"];

// كل ملفات قواعد البيانات جوه المجلد ده جنب ملف التشغيل
pub const DB_DIR: &str = "database";

// إعدادات البرنامج (ملف JSON صغير جنب ملف التشغيل)
pub const SETTINGS_FILE: &str = "baseet_settings.json";

// ملفات الإعدادات القديمة: بتتقري مرة واحدة عند الفتح عشان يتنقل اللي فيها، وبعدها بتتشال
pub const LEGACY_SETTINGS_FILES: [&str; 2] = ["sahl_settings.json", "sahl_v2_settings.json"];

// مجلد النسخ اليومية جنب ملف التشغيل
pub const BACKUP_DIR: &str = "backups";

// مجلد البرنامج = مجلد ملف التشغيل نفسه. المسارات مبنية عليه، مش على مجلد التشغيل،
// عشان اختصار على سطح المكتب بـ"بدء التشغيل" مختلف ما يفتحش دفتر تاني فاضي.
//
// على لينكس: لو مجلد ملف التشغيل بيتكتب فيه (نسخة محمولة مفكوكة) بنشتغل منه زي ويندوز،
// وإلا (حزمة deb أو AppImage، والمجلد بتاعهم للقراءة بس) بنستخدم مجلد بيانات المستخدم:
// $XDG_DATA_HOME/baseet أو ~/.local/share/baseet.
pub fn app_dir() -> PathBuf {
    // للاختبارات بس: مجلد تطبيق مؤقت بدل مجلد ملف التشغيل
    if let Some(v) = std::env::var_os("BASEET_APP_DIR") {
        let p = PathBuf::from(v);
        if !p.as_os_str().is_empty() {
            return p;
        }
    }
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));

    #[cfg(windows)]
    {
        return exe_dir
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from("."));
    }

    #[cfg(not(windows))]
    {
        if let Some(d) = &exe_dir {
            if dir_is_writable(d) {
                return d.clone();
            }
        }
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| !p.as_os_str().is_empty())
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(|h| PathBuf::from(h).join(".local").join("share"))
            })
            .unwrap_or_else(std::env::temp_dir);
        let dir = base.join("baseet");
        let _ = fs::create_dir_all(&dir);
        dir
    }
}

// بنجرّب نكتب ملف ونشيله: أصدق اختبار للصلاحية من فحص الأذونات
#[cfg(not(windows))]
fn dir_is_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".baseet-write-{}", std::process::id()));
    match fs::OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

// ====================== مجلد قاعدة البيانات ======================

// المسارات اللي البرنامج شغال بيها، بعد نقل القاعدة لمجلد database (لو محتاجة نقل)
#[derive(Clone, Debug)]
pub struct DbPaths {
    pub dir: PathBuf,
    pub db: PathBuf,
    pub matching: PathBuf,
    // اتنقلت من مكانها القديم في الفتحة دي؟
    pub moved: bool,
    // مشكلة مش قاتلة (مثلًا: تعذّر النقل، فاشتغلنا من المكان القديم)
    pub warning: String,
}

static RESOLVED: OnceLock<DbPaths> = OnceLock::new();

pub fn db_paths() -> &'static DbPaths {
    RESOLVED.get_or_init(|| migrate_db_dir_at(&app_dir()))
}

pub fn db_path() -> PathBuf {
    db_paths().db.clone()
}

pub fn matching_db_path() -> PathBuf {
    db_paths().matching.clone()
}

pub fn settings_path() -> PathBuf {
    app_dir().join(SETTINGS_FILE)
}

// ملف الإعدادات القديم: أول واحد موجود من الأسماء القديمة (الأحدث الأول)
pub fn legacy_settings_path() -> PathBuf {
    let dir = app_dir();
    LEGACY_SETTINGS_FILES
        .iter()
        .map(|n| dir.join(n))
        .find(|p| p.is_file())
        .unwrap_or_else(|| dir.join(LEGACY_SETTINGS_FILES[0]))
}

// ملفات الإعدادات القديمة الموجودة فعلاً (للترحيل)
pub fn legacy_settings_files() -> Vec<PathBuf> {
    let dir = app_dir();
    LEGACY_SETTINGS_FILES.iter().map(|n| dir.join(n)).filter(|p| p.is_file()).collect()
}

fn side(p: &Path, suffix: &str) -> PathBuf {
    PathBuf::from(format!("{}{}", p.display(), suffix))
}

fn old_name(p: &Path, stamp: &str) -> PathBuf {
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    p.with_file_name(format!("{}.old-{}", name, stamp))
}

fn same_bytes(a: &Path, b: &Path) -> bool {
    match (fs::read(a), fs::read(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

// بينقل ملفات قاعدة البيانات لمجلد database أول مرة (مع -wal و -shm)، وبيرجّع المسارات.
// الترتيب الآمن: نسخة أمان ← نسخ ← تحقق ← بعد كده بس مسح الأصل.
// لو أي خطوة فشلت: بنمسح النسخ الجزئية والملفات الأصلية تفضل مكانها،
// والبرنامج بيكمّل شغل من المكان القديم (عمره ما بيفتح قاعدة فاضية).
pub fn migrate_db_dir_at(base: &Path) -> DbPaths {
    let dir = base.join(DB_DIR);
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let new_db = dir.join(DB_FILE);
    let new_match = dir.join(MATCHING_DB_FILE);

    // (الاسم القديم جوه database، الاسم الجديد)
    let dir_db_pairs: Vec<(PathBuf, PathBuf)> =
        LEGACY_DB_FILES.iter().map(|n| (dir.join(n), new_db.clone())).collect();
    let dir_match_pairs: Vec<(PathBuf, PathBuf)> =
        LEGACY_MATCHING_DB_FILES.iter().map(|n| (dir.join(n), new_match.clone())).collect();

    // كل الأسماء المحتملة في جذر البرنامج (الجديد الأول)
    let root_db_names: Vec<PathBuf> = std::iter::once(base.join(DB_FILE))
        .chain(LEGACY_DB_FILES.iter().map(|n| base.join(n)))
        .collect();
    let root_match_names: Vec<PathBuf> = std::iter::once(base.join(MATCHING_DB_FILE))
        .chain(LEGACY_MATCHING_DB_FILES.iter().map(|n| base.join(n)))
        .collect();

    // مش قادرين نعمل المجلد؟ بنكمّل من الجذر زي الأول
    if let Err(e) = fs::create_dir_all(&dir) {
        let db = root_db_names.iter().find(|p| p.is_file()).cloned().unwrap_or_else(|| root_db_names[0].clone());
        let matching = root_match_names
            .iter()
            .find(|p| p.is_file())
            .cloned()
            .unwrap_or_else(|| root_match_names[0].clone());
        return DbPaths {
            dir: base.to_path_buf(),
            db,
            matching,
            moved: false,
            warning: format!("تعذّر إنشاء مجلد قاعدة البيانات {}: {}", dir.display(), e),
        };
    }

    // 1) الأسماء القديمة اللي جوه database بتتحول للاسم الجديد (واحد بس بيتنقل، والباقي بيتحفظ باسم بتاريخ)
    for (old, new) in dir_db_pairs.iter().chain(dir_match_pairs.iter()) {
        if !old.is_file() {
            continue;
        }
        if new.is_file() {
            // الجديد موجود: هو الأصل، والقديم بيتغيّر اسمه (مش بيتمسح)
            let _ = fs::rename(old, old_name(old, &stamp));
            for sfx in ["-wal", "-shm"] {
                let o = side(old, sfx);
                if o.is_file() {
                    let _ = fs::rename(&o, old_name(&o, &stamp));
                }
            }
            continue;
        }
        if let Err(e) = safe_move_set(base, old, new, &stamp) {
            // فشل الترحيل: بنكمّل بالأسماء القديمة اللي في المجلد
            let matching = dir_match_pairs
                .iter()
                .find(|(o, _)| o.is_file())
                .map(|(o, _)| o.clone())
                .unwrap_or_else(|| new_match.clone());
            return DbPaths {
                dir,
                db: old.clone(),
                matching,
                moved: false,
                warning: e,
            };
        }
    }

    // 2) القاعدة الجديدة موجودة خلاص: أي نسخة سايبة في الجذر بتتغيّر تسميتها (مش بتتمسح)
    if new_db.is_file() {
        for old in root_db_names.iter().chain(root_match_names.iter()) {
            if old.is_file() {
                let _ = fs::rename(old, old_name(old, &stamp));
            }
            for sfx in ["-wal", "-shm"] {
                let o = side(old, sfx);
                if o.is_file() {
                    let _ = fs::rename(&o, old_name(&o, &stamp));
                }
            }
        }
        return DbPaths {
            dir,
            db: new_db,
            matching: new_match,
            moved: false,
            warning: String::new(),
        };
    }

    // 3) مفيش قاعدة في المجلد: ننقلها من الجذر (بالاسم الجديد أو أي اسم قديم)
    let src_db = root_db_names.iter().find(|p| p.is_file()).cloned();
    let src_match = root_match_names.iter().find(|p| p.is_file()).cloned();
    let Some(src_db) = src_db else {
        // تثبيت جديد
        return DbPaths {
            dir,
            db: new_db,
            matching: new_match,
            moved: false,
            warning: String::new(),
        };
    };
    if let Err(e) = safe_move_set(base, &src_db, &new_db, &stamp) {
        return DbPaths {
            dir: base.to_path_buf(),
            db: src_db,
            matching: src_match.unwrap_or(new_match),
            moved: false,
            warning: e,
        };
    }
    let mut warning = String::new();
    if let Some(sm) = src_match {
        if let Err(e) = safe_move_set(base, &sm, &new_match, &stamp) {
            warning = e;
        }
    }
    DbPaths {
        dir,
        db: new_db,
        matching: new_match,
        moved: true,
        warning,
    }
}

// نقل آمن لمجموعة ملفات القاعدة (الملف + -wal + -shm): نسخة أمان ← نسخ ← تحقق ← مسح الأصل.
// لو أي خطوة فشلت بيمسح النسخ الجزئية وبيرجّع خطأ، والأصل بيفضل زي ما هو.
fn safe_move_set(base: &Path, src: &Path, dst: &Path, stamp: &str) -> Result<(), String> {
    let mut pairs: Vec<(PathBuf, PathBuf)> = vec![(src.to_path_buf(), dst.to_path_buf())];
    for sfx in ["-wal", "-shm"] {
        pairs.push((side(src, sfx), side(dst, sfx)));
    }
    pairs.retain(|(s, d)| s.is_file() && !d.exists());
    if pairs.is_empty() {
        return Ok(());
    }
    let undo = |pairs: &Vec<(PathBuf, PathBuf)>| {
        for (_, d) in pairs {
            let _ = fs::remove_file(d);
        }
    };

    let safe = base.join(BACKUP_DIR).join(format!("before-rename-{}", stamp));
    if fs::create_dir_all(&safe).is_err() {
        return Err("تعذّر عمل نسخة أمان قبل تغيير أسماء ملفات القاعدة، ففضلنا على الأسماء القديمة".into());
    }
    for (s, _) in &pairs {
        if let Some(n) = s.file_name() {
            if fs::copy(s, safe.join(n)).is_err() {
                return Err(format!(
                    "تعذّر عمل نسخة أمان من {}، ففضلنا على الأسماء القديمة",
                    s.display()
                ));
            }
        }
    }
    for (s, d) in &pairs {
        if fs::copy(s, d).is_err() {
            undo(&pairs);
            return Err(format!(
                "تعذّر نسخ {}، ففضلنا على الأسماء القديمة",
                s.display()
            ));
        }
    }
    for (s, d) in &pairs {
        if !same_bytes(s, d) {
            undo(&pairs);
            return Err("النسخة الجديدة مش مطابقة للأصل، ففضلنا على الأسماء القديمة".into());
        }
    }
    for (s, _) in &pairs {
        let _ = fs::remove_file(s);
    }
    Ok(())
}

// الاسم المقترح لملف نسخة قاعدة البيانات
pub fn db_backup_name() -> String {
    format!("قاعدة بيانات المحاسبة {}.db", chrono::Local::now().format("%Y-%m-%d"))
}

// ====================== النسخ الاحتياطي ======================

pub fn backup_dir() -> PathBuf {
    app_dir().join(BACKUP_DIR)
}

// نسخة يومية واحدة لكل يوم
pub fn daily_backup_name(day: &str) -> String {
    format!("baseet-{}.db", day)
}
