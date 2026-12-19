use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

// قاعدة البيانات الأساسية (SQLite).
pub const DB_FILE: &str = "sahl.db";

// الأسماء القديمة (اتغيّرت لـ sahl.db / sahl_matching.db): بتتنقل للأسماء الجديدة أول تشغيل
pub const LEGACY_DB_FILE: &str = "sahl_v2.db";

// ذاكرة استيراد matching في قاعدة بيانات لوحدها (برضه جوه مجلد database)
pub const MATCHING_DB_FILE: &str = "sahl_matching.db";
pub const LEGACY_MATCHING_DB_FILE: &str = "sahl_v2_matching.db";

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
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let new_db = dir.join(DB_FILE);
    let new_match = dir.join(MATCHING_DB_FILE);
    let dir_legacy_db = dir.join(LEGACY_DB_FILE);
    let dir_legacy_match = dir.join(LEGACY_MATCHING_DB_FILE);
    let root_db = base.join(DB_FILE);
    let root_legacy_db = base.join(LEGACY_DB_FILE);
    let root_match = base.join(MATCHING_DB_FILE);
    let root_legacy_match = base.join(LEGACY_MATCHING_DB_FILE);

    // مش قادرين نعمل المجلد؟ بنكمّل من الجذر زي الأول
    if let Err(e) = fs::create_dir_all(&dir) {
        let db = if root_db.is_file() { root_db } else { root_legacy_db };
        let matching = if root_match.is_file() { root_match } else { root_legacy_match };
        return DbPaths {
            dir: base.to_path_buf(),
            db,
            matching,
            moved: false,
            warning: format!("تعذّر إنشاء مجلد قاعدة البيانات {}: {}", dir.display(), e),
        };
    }

    // 1) الأسماء القديمة اللي جوه database بتتحول للأسماء الجديدة
    for (old, new) in [(&dir_legacy_db, &new_db), (&dir_legacy_match, &new_match)] {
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
            // فشل التغيير: بنكمّل بالأسماء القديمة اللي في المجلد
            let matching = if dir_legacy_match.is_file() {
                dir_legacy_match.clone()
            } else {
                new_match.clone()
            };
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
        for old in [&root_db, &root_legacy_db, &root_match, &root_legacy_match] {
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

    // 3) مفيش قاعدة في المجلد: ننقلها من الجذر (بالاسم القديم أو الجديد)
    let src_db = if root_db.is_file() { root_db } else { root_legacy_db };
    let src_match = if root_match.is_file() { root_match } else { root_legacy_match };
    if !src_db.is_file() {
        // تثبيت جديد
        return DbPaths {
            dir,
            db: new_db,
            matching: new_match,
            moved: false,
            warning: String::new(),
        };
    }
    if let Err(e) = safe_move_set(base, &src_db, &new_db, &stamp) {
        return DbPaths {
            dir: base.to_path_buf(),
            db: src_db,
            matching: src_match,
            moved: false,
            warning: e,
        };
    }
    let mut warning = String::new();
    if src_match.is_file() {
        if let Err(e) = safe_move_set(base, &src_match, &new_match, &stamp) {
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
    format!("sahl-{}.db", day)
}
