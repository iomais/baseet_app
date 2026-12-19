// ذاكرة استيراد matching: ملف قاعدة بيانات لوحده جنب ملف التشغيل (sahl_v2_matching.db).
//
// كانت في sahl_v2_settings.json مع مجلدات التصدير. مكانها هنا لأنها بيانات
// (أيام اتستوردت من ملف الحسابات الخارجي وأرقامها) مش تفضيل، وبقت في ملف مستقل
// عن قاعدة بيانات المحاسبة نفسها.
//
// الجدول صف واحد بس (id = 1): آخر استيراد — وقته، والملف، والأيام اللي اتستوردت
// (seen)، وهل اتسجل رصيد افتتاحي (opened)، وصور الأيام بأرقامها (days).
//
// مش بنستخدم WAL هنا عن قصد: الملف صغير وبيتكتب مرة كل استيراد، والوضع الافتراضي
// بيخلي ملف .db لوحده كامل بعد كل كتابة (مفيد لو حد نسخ الملف بنفسه).

use std::path::Path;

use rusqlite::{params, Connection};

use crate::settings::MatchingImport;

const CREATE: &str = "CREATE TABLE IF NOT EXISTS import_state (
         id INTEGER PRIMARY KEY CHECK (id = 1),
         at TEXT NOT NULL DEFAULT '',
         file TEXT NOT NULL DEFAULT '',
         opened INTEGER NOT NULL DEFAULT 0,
         seen TEXT NOT NULL DEFAULT '[]',
         days TEXT NOT NULL DEFAULT '[]');";

fn init(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(CREATE)
}

// فتح/إنشاء الملف. ملف جديد = ذاكرة فاضية (أول استيراد زي أول مرة).
pub fn open(path: &Path) -> Result<Connection, String> {
    let conn = Connection::open(path).map_err(|e| {
        format!(
            "تعذّر فتح ملف ذاكرة الاستيراد:\n{}\n\n{}\n\nتأكد من وجود المجلد ومن أن الملف غير مفتوح في برنامج آخر، ومن أن لك صلاحية كتابة فيه.",
            path.display(),
            e
        )
    })?;
    init(&conn).map_err(|e| {
        format!(
            "تعذّر تجهيز ملف ذاكرة الاستيراد:\n{}\n\n{}",
            path.display(),
            e
        )
    })?;
    Ok(conn)
}

// قراءة آخر استيراد. مفيش صف = مفيش استيراد قبل كده.
pub fn load(conn: &Connection) -> rusqlite::Result<Option<MatchingImport>> {
    let mut st = conn.prepare("SELECT at, file, opened, seen, days FROM import_state WHERE id = 1")?;
    let mut rows = st.query([])?;
    let Some(r) = rows.next()? else {
        return Ok(None);
    };
    let seen_json: String = r.get(3)?;
    let days_json: String = r.get(4)?;
    Ok(Some(MatchingImport {
        at: r.get(0)?,
        file: r.get(1)?,
        opened: r.get(2)?,
        seen: serde_json::from_str(&seen_json).unwrap_or_default(),
        days: serde_json::from_str(&days_json).unwrap_or_default(),
    }))
}

// كتابة آخر استيراد (صف واحد، بيتبدّل بالكامل)
pub fn save(conn: &Connection, mi: &MatchingImport) -> rusqlite::Result<()> {
    let seen = serde_json::to_string(&mi.seen)
        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    let days = serde_json::to_string(&mi.days)
        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    conn.execute(
        "INSERT INTO import_state (id, at, file, opened, seen, days) VALUES (1, ?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(id) DO UPDATE SET at = excluded.at, file = excluded.file,
             opened = excluded.opened, seen = excluded.seen, days = excluded.days",
        params![mi.at, mi.file, mi.opened, seen, days],
    )?;
    Ok(())
}

// ====================== نسخة مختصرة بالمسار ======================
// كل عملية بتفتح الملف وتقفله: التتبّع بيتغيّر مرة كل استيراد، فمفيش داعي
// نسيب اتصال مفتوح، وأي أداة تانية بتقرا الملف بتلاقيه محدّث.

pub fn load_file(path: &Path) -> Result<Option<MatchingImport>, String> {
    let conn = open(path)?;
    load(&conn).map_err(|e| format!("تعذّر قراءة ذاكرة الاستيراد:\n{}\n\n{}", path.display(), e))
}

pub fn save_file(path: &Path, mi: &MatchingImport) -> Result<(), String> {
    let conn = open(path)?;
    save(&conn, mi).map_err(|e| format!("تعذّر حفظ ذاكرة الاستيراد:\n{}\n\n{}", path.display(), e))
}

// مسح التتبّع (بعد تراجع بيرجّع الحالة لما قبل أول استيراد)
pub fn clear(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM import_state WHERE id = 1", [])?;
    Ok(())
}

pub fn clear_file(path: &Path) -> Result<(), String> {
    let conn = open(path)?;
    clear(&conn).map_err(|e| format!("تعذّر مسح ذاكرة الاستيراد:\n{}\n\n{}", path.display(), e))
}
