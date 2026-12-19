use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

// قاعدة البيانات الأساسية (SQLite).
pub const DB_FILE: &str = "sahl_v2.db";

// ذاكرة استيراد matching في قاعدة بيانات لوحدها (برضه جوه مجلد database)
pub const MATCHING_DB_FILE: &str = "sahl_v2_matching.db";

// كل ملفات قواعد البيانات جوه المجلد ده جنب ملف التشغيل
pub const DB_DIR: &str = "database";

// إعدادات البرنامج (ملف JSON صغير جنب ملف التشغيل)
pub const SETTINGS_FILE: &str = "sahl_settings.json";

// ملف الإعدادات القديم: بيتقرا مرة واحدة عند الفتح عشان يتنقل اللي فيه، وبعدها بيتشال
pub const LEGACY_SETTINGS_FILE: &str = "sahl_v2_settings.json";

// مجلد النسخ اليومية جنب ملف التشغيل
pub const BACKUP_DIR: &str = "backups";

// مجلد البرنامج = مجلد ملف التشغيل نفسه. المسارات مبنية عليه، مش على مجلد التشغيل،
// عشان اختصار على سطح المكتب بـ"بدء التشغيل" مختلف ما يفتحش دفتر تاني فاضي.
pub fn app_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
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

pub fn legacy_settings_path() -> PathBuf {
    app_dir().join(LEGACY_SETTINGS_FILE)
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
    let legacy_db = base.join(DB_FILE);
    let legacy_match = base.join(MATCHING_DB_FILE);
    let new_db = dir.join(DB_FILE);
    let new_match = dir.join(MATCHING_DB_FILE);
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();

    let fallback = |warning: String| DbPaths {
        dir: base.to_path_buf(),
        db: legacy_db.clone(),
        matching: legacy_match.clone(),
        moved: false,
        warning,
    };

    if let Err(e) = fs::create_dir_all(&dir) {
        return fallback(format!(
            "تعذّر إنشاء مجلد قاعدة البيانات {}: {}",
            dir.display(),
            e
        ));
    }

    // القاعدة في المجلد الجديد موجودة؟ هي اللي بتحكم،
    // وأي نسخة قديمة في الجذر بتتغيّر تسميتها (مش بتتمسح أبدًا).
    if new_db.is_file() {
        let mut warning = String::new();
        for old in [&legacy_db, &legacy_match] {
            let mut all: Vec<PathBuf> = vec![old.clone()];
            for s in ["-wal", "-shm"] {
                all.push(side(old, s));
            }
            for f in all {
                if !f.is_file() {
                    continue;
                }
                let target = old_name(&f, &stamp);
                if fs::rename(&f, &target).is_err() {
                    warning = format!("تعذّر تغيير اسم النسخة القديمة {}", f.display());
                }
            }
        }
        return DbPaths {
            dir,
            db: new_db,
            matching: new_match,
            moved: false,
            warning,
        };
    }

    // مفيش قاعدة جديدة ومفيش قاعدة قديمة: تثبيت جديد
    if !legacy_db.is_file() {
        return DbPaths {
            dir,
            db: new_db,
            matching: new_match,
            moved: false,
            warning: String::new(),
        };
    }

    // ملفات النقل: (الأصل، الجديد) — اللي موجود بس، ومايتكتبش فوق حاجة موجودة
    let mut pairs: Vec<(PathBuf, PathBuf)> = Vec::new();
    for (old, new) in [(&legacy_db, &new_db), (&legacy_match, &new_match)] {
        pairs.push((old.clone(), new.clone()));
        for s in ["-wal", "-shm"] {
            pairs.push((side(old, s), side(new, s)));
        }
    }
    pairs.retain(|(s, d)| s.is_file() && !d.exists());

    let undo = |pairs: &Vec<(PathBuf, PathBuf)>| {
        for (_, d) in pairs {
            let _ = fs::remove_file(d);
        }
    };

    // 1) نسخة أمان الأول
    let safe = base
        .join(BACKUP_DIR)
        .join(format!("before-database-folder-{}", stamp));
    if fs::create_dir_all(&safe).is_err() {
        return fallback("تعذّر عمل نسخة أمان قبل نقل قاعدة البيانات، ففضلنا في المكان القديم".into());
    }
    for (src, _) in &pairs {
        if let Some(n) = src.file_name() {
            if fs::copy(src, safe.join(n)).is_err() {
                return fallback(format!(
                    "تعذّر عمل نسخة أمان من {}، ففضلنا في المكان القديم",
                    src.display()
                ));
            }
        }
    }

    // 2) نسخ جوه مجلد database
    for (src, dst) in &pairs {
        if fs::copy(src, dst).is_err() {
            undo(&pairs);
            return fallback(format!(
                "تعذّر نسخ {} إلى مجلد قاعدة البيانات، ففضلنا في المكان القديم",
                src.display()
            ));
        }
    }

    // 3) تحقق إن اللي اتنسخ مطابق للأصل
    for (src, dst) in &pairs {
        if !same_bytes(src, dst) {
            undo(&pairs);
            return fallback(
                "النسخة اللي في مجلد قاعدة البيانات مش مطابقة للأصل، ففضلنا في المكان القديم".into(),
            );
        }
    }

    // 4) بعد التحقق بس: مسح الأصل
    let mut warning = String::new();
    for (src, _) in &pairs {
        if fs::remove_file(src).is_err() {
            warning = format!("اتنقلت قاعدة البيانات، بس تعذّر مسح {}", src.display());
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
    format!("sahl_v2-{}.db", day)
}
