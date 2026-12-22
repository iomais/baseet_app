// النسخ الاحتياطي اليومي التلقائي لقاعدة البيانات، وقائمة النسخ للاسترجاع بضغطة.
// كل حاجة هنا ملفات و SQLite بس؛ مفيش أي حاجة للواجهة.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::paths::daily_backup_name;

// عدد النسخ اليومية اللي بنحتفظ بيها (الأقدم بيتشال)
pub const KEEP_DAILY: usize = 30;

// نسخة واحدة معروضة في شاشة الإعدادات
#[derive(Serialize, Clone)]
pub struct BackupFile {
    pub file: String,
    pub path: String,
    pub day: String,
    pub time: String,
    pub size: u64,
    pub label: String,
    // نسخة أمان اتاخدت قبل استعادة (عشان تقدر ترجع للبيانات اللي كانت)
    pub safety: bool,
}

pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

// المجلد الافتراضي: backups جنب ملف التشغيل
pub fn dir() -> PathBuf {
    crate::paths::backup_dir()
}

fn ensure_dir(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| {
        format!(
            "تعذّر إنشاء مجلد النسخ الاحتياطي:\n{}\n\n{}\n\nتأكد من أن لك صلاحية كتابة في مجلد البرنامج.",
            dir.display(),
            e
        )
    })
}

// VACUUM INTO = ملف نضيف ومضغوط، وسليم حتى لو القاعدة مفتوحة وشغالة
pub fn vacuum_into(conn: &rusqlite::Connection, path: &Path) -> Result<(), String> {
    if path.exists() {
        fs::remove_file(path).map_err(|e| format!("تعذّر استبدال النسخة القديمة: {}", e))?;
    }
    let p = path.to_string_lossy().replace('\'', "''");
    conn.execute(&format!("VACUUM INTO '{}'", p), [])
        .map_err(|e| format!("تعذّر عمل النسخة: {}", e))?;
    Ok(())
}

// نسخة اليوم. لو اتعملت خلاص بترجع None (مش بنعمل أكتر من نسخة يومية في اليوم).
pub fn daily(conn: &rusqlite::Connection, dir: &Path, day: &str) -> Result<Option<PathBuf>, String> {
    ensure_dir(dir)?;
    let path = dir.join(daily_backup_name(day));
    if path.exists() {
        return Ok(None);
    }
    vacuum_into(conn, &path)?;
    let _ = prune_daily(dir, KEEP_DAILY);
    Ok(Some(path))
}

// مسار فريد لنسخة الأمان: الاسم بالثانية، ولو موجود بالفعل بنزيد -2 و-3…
// عشان استيرادين ورا بعض ما يكتبوش فوق بعض.
pub fn unique_safety_path(dir: &Path, prefix: &str, stamp: &str) -> std::path::PathBuf {
    let mut n = 1u32;
    loop {
        let name = if n == 1 {
            format!("{}-{}.db", prefix, stamp)
        } else {
            format!("{}-{}-{}.db", prefix, stamp, n)
        };
        let p = dir.join(name);
        if !p.exists() {
            return p;
        }
        n += 1;
    }
}

// اسم الملف: (نسخة أمان؟، اليوم، الوقت)
fn parse_name(file: &str) -> Option<(bool, String, String)> {
    let stem = file.strip_suffix(".db")?;
    // أسماء النسخ القديمة (sahl_v2-…) بتتقري زي الجديدة (sahl-…) عشان النسخ القديمة تفضل تتعرض وتترجع
    let (safety, rest) = match stem.strip_prefix("before-restore-").or_else(|| stem.strip_prefix("before-import-")) {
        Some(r) => (true, r),
        None => (false, strip_known_prefix(stem)?),
    };
    match rest.split_once('_') {
        Some((day, time)) => {
            // الوقت ٤ خانات (ساعة:دقيقة) أو ٦ (ساعة:دقيقة:ثانية) لنُسخ الأمان الجديدة،
            // ولو الاسم عليه رقم زيادة من التكرار (-2) بنشيله قبل القراءة
            let time = time.split('-').next().unwrap_or(time);
            if day.len() == 10
                && (time.len() == 4 || time.len() == 6)
                && time.chars().all(|c| c.is_ascii_digit())
            {
                Some((safety, day.to_string(), format!("{}:{}", &time[0..2], &time[2..4])))
            } else {
                None
            }
        }
        None => {
            if rest.len() == 10 && rest.chars().filter(|c| *c == '-').count() == 2 {
                Some((safety, rest.to_string(), String::new()))
            } else {
                None
            }
        }
    }
}

// البادئات المعروفة للنسخ: الجديدة الأول، وبعدها القديمة عشان النسخ القديمة تفضل تتعرض وتترجع
fn strip_known_prefix(s: &str) -> Option<&str> {
    for p in ["baseet-", "sahl-", "sahl_v2-"] {
        if let Some(r) = s.strip_prefix(p) {
            return Some(r);
        }
    }
    None
}

// يوم/شهر/سنة زي باقي البرنامج (15/12/2026)، والوقت لو موجود
fn day_text(day: &str) -> String {
    match (day.get(0..4), day.get(5..7), day.get(8..10)) {
        (Some(y), Some(m), Some(d)) => format!("{}/{}/{}", d, m, y),
        _ => day.to_string(),
    }
}

fn label_of(safety: bool, day: &str, time: &str) -> String {
    let base = if time.is_empty() { day_text(day) } else { format!("{} {}", day_text(day), time) };
    if safety {
        format!("قبل الاستعادة {}", base)
    } else {
        base
    }
}

// النسخ الموجودة، الأحدث الأول. بيتجاهل أي ملف مش من نسخنا.
pub fn list(dir: &Path) -> Vec<BackupFile> {
    let mut out: Vec<BackupFile> = Vec::new();
    let Ok(rd) = fs::read_dir(dir) else { return out };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let Some((safety, day, time)) = parse_name(&name) else { continue };
        let path = e.path();
        let size = e.metadata().map(|m| m.len()).unwrap_or(0);
        out.push(BackupFile {
            file: name,
            path: path.to_string_lossy().to_string(),
            label: label_of(safety, &day, &time),
            day,
            time,
            size,
            safety,
        });
    }
    // الأحدث الأول: اليوم ثم الوقت، ونسخ الأمان أولًا لو نفس اللحظة
    out.sort_by(|a, b| {
        (b.day.as_str(), b.time.as_str(), b.safety)
            .cmp(&(a.day.as_str(), a.time.as_str(), a.safety))
    });
    out
}

// آخر نسخة يومية (لو فيه)
pub fn last_daily(dir: &Path) -> Option<BackupFile> {
    list(dir)
        .into_iter()
        .find(|b| !b.safety && b.time.is_empty())
}

// نحتفظ بآخر keep نسخة يومية بس، ومش بنلمس أي ملف تاني في المجلد
pub fn prune_daily(dir: &Path, keep: usize) -> Result<Vec<String>, String> {
    let mut daily: Vec<BackupFile> = list(dir)
        .into_iter()
        .filter(|b| !b.safety && b.time.is_empty())
        .collect();
    // الأحدث الأول خلاص، فنمسح اللي بعد keep
    let mut removed = Vec::new();
    if daily.len() <= keep {
        return Ok(removed);
    }
    for b in daily.drain(keep..) {
        if fs::remove_file(&b.path).is_ok() {
            removed.push(b.file);
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    // أسماء النسخ بتتفهم صح: يومية، بوقت، وقبل الاستعادة
    #[test]
    fn parses_our_names_only() {
        assert_eq!(parse_name("baseet-2026-12-15.db"), Some((false, "2026-12-15".into(), "".into())));
        assert_eq!(parse_name("sahl-2026-12-15.db"), Some((false, "2026-12-15".into(), "".into())));
        // النسخ القديمة باسمها القديم لسه بتتعرض وتترجع
        assert_eq!(parse_name("sahl_v2-2026-12-15.db"), Some((false, "2026-12-15".into(), "".into())));
        assert_eq!(
            parse_name("sahl_v2-2026-12-15_0930.db"),
            Some((false, "2026-12-15".into(), "09:30".into()))
        );
        assert_eq!(
            parse_name("before-restore-2026-12-15_1530.db"),
            Some((true, "2026-12-15".into(), "15:30".into()))
        );
        // العرض بصيغة البرنامج: يوم/شهر/سنة
        assert_eq!(label_of(false, "2026-12-15", ""), "15/12/2026");
        assert_eq!(label_of(true, "2026-12-15", "15:30"), "قبل الاستعادة 15/12/2026 15:30");
        assert_eq!(parse_name("sahl.db"), None);
        assert_eq!(parse_name("sahl_v2.db"), None);
        assert_eq!(parse_name("ملف تاني.db"), None);
        assert_eq!(parse_name("notes.txt"), None);
    }
}
