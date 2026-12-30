use rusqlite::{params, Connection};

use crate::model::*;
use crate::settings::Auth;

// أسماء الدورين في جدول auth. الأدوات الخارجية بتدور عليهم بالنص ده بالظبط.
pub const ROLE_ADMIN: &str = "admin";
pub const ROLE_VIEWER: &str = "viewer";

pub fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         -- FULL مش NORMAL: دفتر محاسبة، والحفظ اللي رجع بعد قطع الكهربا لازم يكون على القرص فعلًا
         PRAGMA synchronous = FULL;
         CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT);
         CREATE TABLE IF NOT EXISTS items (
             pos INTEGER NOT NULL, id INTEGER PRIMARY KEY, name TEXT NOT NULL,
             service INTEGER NOT NULL DEFAULT 0, last_price REAL,
             opening REAL NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS accounts (
             pos INTEGER NOT NULL, id INTEGER PRIMARY KEY, name TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS sub_accounts (
             account_id INTEGER NOT NULL, pos INTEGER NOT NULL, id INTEGER NOT NULL, name TEXT NOT NULL,
             person INTEGER, opening REAL NOT NULL DEFAULT 0,
             PRIMARY KEY (account_id, id));
         CREATE TABLE IF NOT EXISTS treasuries (
             pos INTEGER NOT NULL, id INTEGER PRIMARY KEY, name TEXT NOT NULL,
             opening REAL NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS invoices (
             pos INTEGER PRIMARY KEY, kind INTEGER NOT NULL, no INTEGER NOT NULL, date TEXT NOT NULL,
             account INTEGER, sub INTEGER, treasury INTEGER, notes TEXT NOT NULL DEFAULT '',
             credit INTEGER NOT NULL DEFAULT 0, saved INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS invoice_lines (
             inv_pos INTEGER NOT NULL, pos INTEGER NOT NULL, item INTEGER NOT NULL,
             qty REAL NOT NULL, price REAL NOT NULL, PRIMARY KEY (inv_pos, pos));
         CREATE TABLE IF NOT EXISTS treasury_tx (
             no INTEGER PRIMARY KEY, date TEXT NOT NULL, from_id INTEGER, to_id INTEGER NOT NULL,
             amount REAL NOT NULL, notes TEXT NOT NULL DEFAULT '');
         CREATE TABLE IF NOT EXISTS persons (
             pos INTEGER NOT NULL, id INTEGER PRIMARY KEY, name TEXT NOT NULL,
             employee INTEGER NOT NULL DEFAULT 0, supplier INTEGER NOT NULL DEFAULT 0, customer INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS person_tx (
             no INTEGER PRIMARY KEY, date TEXT NOT NULL, from_acc INTEGER NOT NULL, from_sub INTEGER NOT NULL,
             to_acc INTEGER NOT NULL, to_sub INTEGER NOT NULL, amount REAL NOT NULL, notes TEXT NOT NULL DEFAULT '',
             from_tr INTEGER, to_tr INTEGER,
             vkind INTEGER NOT NULL DEFAULT 0, vno INTEGER NOT NULL DEFAULT 0);
         -- تخصيص السند على فواتير مفتوحة: صف لكل (سند، فاتورة).
         -- من غير الجدول ده كان التخصيص بيضيع مع إعادة فتح البرنامج، والفاتورة ترجع مفتوحة.
         -- inv_kind: نوع الفاتورة (1 مبيعات، 0 مشتريات) — أرقام النوعين مستقلة.
         CREATE TABLE IF NOT EXISTS person_tx_allocs (
             tx_no INTEGER NOT NULL, pos INTEGER NOT NULL, inv_no INTEGER NOT NULL,
             inv_kind INTEGER NOT NULL DEFAULT 0,
             amount REAL NOT NULL, PRIMARY KEY (tx_no, pos));
         -- كلمات مرور الحسابين: صف لكل دور، والصفين بيتعملوا هنا عشان أي أداة
         -- خارجية تلاقيهم على طول. صيغة البصمة في auth.rs، والشرح في docs/password-reset.md.
         --   role    = admin (كل حاجة) أو viewer (قراءة فقط)
         --   hash    = v1$<ملح>$<بصمة>  (فاضي = مفيش كلمة مرور)
         --   is_set  = كلمة المرور اتعيّنت (منفصلة عن البصمة عن قصد)
         --   is_off  = المدير شال كلمة مروره بقرار منه (للدور admin بس)
         CREATE TABLE IF NOT EXISTS auth (
             role TEXT PRIMARY KEY,
             hash TEXT NOT NULL DEFAULT '',
             is_set INTEGER NOT NULL DEFAULT 0,
             is_off INTEGER NOT NULL DEFAULT 0);
         INSERT OR IGNORE INTO auth (role) VALUES ('admin');
         INSERT OR IGNORE INTO auth (role) VALUES ('viewer');",
    )?;
    // قواعد قديمة: الرصيد الافتتاحي للصنف كان في الذاكرة بس (بيضيع مع إعادة التشغيل)
    let _ = conn.execute("ALTER TABLE items ADD COLUMN opening REAL NOT NULL DEFAULT 0", []);
    // قواعد قديمة: أضف طرف الخزينة لتحويلات الأشخاص
    // قواعد قديمة: عمود ربط الحساب الفرعي بشخص
    let _ = conn.execute("ALTER TABLE sub_accounts ADD COLUMN person INTEGER", []);
    // قواعد قديمة: رصيد افتتاحي للحساب الفرعي، وعلامة الآجل على الفاتورة (افتراضي نقدي)
    let _ = conn.execute("ALTER TABLE sub_accounts ADD COLUMN opening REAL NOT NULL DEFAULT 0", []);
    let _ = conn.execute("ALTER TABLE invoices ADD COLUMN credit INTEGER NOT NULL DEFAULT 0", []);
    let _ = conn.execute("ALTER TABLE person_tx ADD COLUMN from_tr INTEGER", []);
    let _ = conn.execute("ALTER TABLE person_tx ADD COLUMN to_tr INTEGER", []);
    // قواعد قديمة: نوع السند ورقمه (سند قبض/صرف). الافتراضي 0 = تحويل عادي
    let _ = conn.execute("ALTER TABLE person_tx ADD COLUMN vkind INTEGER NOT NULL DEFAULT 0", []);
    let _ = conn.execute("ALTER TABLE person_tx ADD COLUMN vno INTEGER NOT NULL DEFAULT 0", []);
    // قواعد قديمة: رصيد افتتاحي للخزينة (بيجي من matching أو بيتكتب بإيد)
    let _ = conn.execute("ALTER TABLE treasuries ADD COLUMN opening REAL NOT NULL DEFAULT 0", []);
    // قواعد قديمة: نوع الفاتورة جوه التخصيص. السداد القديم كان بيتخزن برقم الفاتورة بس،
    // والنوع بيستنتج من السند نفسه: save_voucher مكانش بيقبل غير فواتير من نوع السند،
    // فسند القبض (vkind = 1) تخصيصه على مبيعات (kind = 1) وسند الصرف على مشتريات (kind = 0).
    // الاستنتاج ده مؤكد مش تخمين، فمفيش صف بيضيع في الترقية.
    if has_table(conn, "person_tx_allocs") && !has_column(conn, "person_tx_allocs", "inv_kind") {
        let _ = conn.execute("ALTER TABLE person_tx_allocs ADD COLUMN inv_kind INTEGER NOT NULL DEFAULT 0", []);
        let _ = conn.execute(
            "UPDATE person_tx_allocs SET inv_kind = COALESCE(
                 (SELECT CASE WHEN p.vkind = 1 THEN 1 ELSE 0 END FROM person_tx p WHERE p.no = person_tx_allocs.tx_no), 0)",
            [],
        );
    }
    // تبويب «المركز المالي» اتشال من البرنامج بقرار المستخدم: قيمه القديمة (البنوك
    // والنقدية والبنود اللي كان كاتبها بإيده) بتتمسح من قاعدة البيانات نهائي،
    // عشان مايفضلش أي أثر للتبويب المحذوف في الملفات القديمة.
    let _ = conn.execute("DELETE FROM meta WHERE key = 'recon'", []);
    Ok(())
}

pub fn open_db(path: &str) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    init_schema(&conn)?;
    Ok(conn)
}

// إغلاق نضيف للقاعدة: بنفرّغ الـWAL في ملف القاعدة وبعدها بنرجّع الوضع العادي (DELETE)،
// وساعتها SQLite بيحذف ملفات -wal و -shm. أي خطأ بيتجاهل عن قصد:
// الخروج مبيتعلقش ومبيتأخرش، والبيانات آمنة في كل الحالات
// (لو فشل التفريغ الـWAL بيفضل زي ما هو والبرنامج بيكمّله أول ما يفتح تاني).
pub fn close_clean(conn: &Connection) {
    // مفيش أي انتظار لقفل: لو فيه نسخة تانية مفتوحة بنكمّل خروج عادي على طول
    let _ = conn.execute_batch("PRAGMA busy_timeout = 0;");
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
    let _ = conn.execute_batch("PRAGMA journal_mode = DELETE;");
}

// فيه بيانات محفوظة؟ (بنكتب version في meta مع كل حفظ)
pub fn db_has_data(conn: &Connection) -> rusqlite::Result<bool> {
    let n: i64 = conn.query_row("SELECT COUNT(*) FROM meta", [], |r| r.get(0))?;
    Ok(n > 0)
}

// بيكتب كل البيانات في معاملة واحدة (يا كلها يا ولا حاجة)
pub fn save_db(conn: &Connection, db: &Db) -> rusqlite::Result<()> {
    save_db_pending(conn, db, &[])
}

/// نفس الحفظ، بس مع نسخة «اللي على القرص» من الفاتورة اللي بتتعدل دلوقتي:
/// `pending` = (ترتيب الفاتورة، نسختها المحفوظة). None معناها مسودة جديدة لسه مكانت على القرص.
/// كده تعديلات الشاشة بتفضل معلقة لحد «حفظ الفاتورة»، ولو خرج من غير حفظ القرص زي ما هو.
pub fn save_db_pending(
    conn: &Connection,
    db: &Db,
    pending: &[(usize, Option<&Invoice>)],
) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    for t in [
        "meta", "items", "accounts", "sub_accounts", "treasuries", "invoices", "invoice_lines", "treasury_tx",
        "persons", "person_tx", "person_tx_allocs",
    ] {
        tx.execute(&format!("DELETE FROM {}", t), [])?;
    }
    tx.execute("INSERT INTO meta (key, value) VALUES ('version', ?1)", params![db.version.to_string()])?;
    if let Some(m) = db.main_account {
        tx.execute("INSERT INTO meta (key, value) VALUES ('main_account', ?1)", params![m.to_string()])?;
    }
    tx.execute("INSERT INTO meta (key, value) VALUES ('next_item_id', ?1)", params![db.next_item_id.to_string()])?;
    tx.execute("INSERT INTO meta (key, value) VALUES ('next_account_id', ?1)", params![db.next_account_id.to_string()])?;
    tx.execute("INSERT INTO meta (key, value) VALUES ('next_treasury_id', ?1)", params![db.next_treasury_id.to_string()])?;
    if let Some(d) = &db.opening_date {
        tx.execute("INSERT INTO meta (key, value) VALUES ('opening_date', ?1)", params![d])?;
    }
    {
        let mut st = tx
            .prepare("INSERT INTO items (pos, id, name, service, last_price, opening) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")?;
        for (p, n) in db.items.iter().enumerate() {
            st.execute(params![p as i64, n.id, n.name, n.service, n.last_price, n.opening])?;
        }
        let mut sa = tx.prepare("INSERT INTO accounts (pos, id, name) VALUES (?1, ?2, ?3)")?;
        let mut ss = tx.prepare("INSERT INTO sub_accounts (account_id, pos, id, name, person, opening) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")?;
        for (p, a) in db.accounts.iter().enumerate() {
            sa.execute(params![p as i64, a.id, a.name])?;
            for (q, s) in a.subs.iter().enumerate() {
                ss.execute(params![a.id, q as i64, s.id, s.name, s.person, s.opening])?;
            }
        }
        let mut stt = tx.prepare("INSERT INTO treasuries (pos, id, name, opening) VALUES (?1, ?2, ?3, ?4)")?;
        for (p, n) in db.treasuries.iter().enumerate() {
            stt.execute(params![p as i64, n.id, n.name, n.opening])?;
        }
        let mut si = tx.prepare(
            "INSERT INTO invoices (pos, kind, no, date, account, sub, treasury, notes, credit, saved)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        )?;
        let mut sl = tx.prepare("INSERT INTO invoice_lines (inv_pos, pos, item, qty, price) VALUES (?1, ?2, ?3, ?4, ?5)")?;
        for (p, i) in db.invoices.iter().enumerate() {
            let src: &Invoice = match pending.iter().find(|(idx, _)| *idx == p) {
                Some((_, Some(committed))) => committed, // الفاتورة اللي بتتعدل: بنكتب نسخة القرص
                Some((_, None)) => continue,             // مسودة جديدة، لسه مش على القرص
                None => i,
            };
            // المسودة مش بتتكتب على القرص غير لما تتحفظ
            if src.draft && !src.saved {
                continue;
            }
            si.execute(params![p as i64, src.kind, src.no, src.date, src.account, src.sub, src.treasury, src.notes, src.credit, src.saved])?;
            for (q, l) in src.lines.iter().enumerate() {
                sl.execute(params![p as i64, q as i64, l.item, l.qty, l.price])?;
            }
        }
        let mut sx = tx.prepare(
            "INSERT INTO treasury_tx (no, date, from_id, to_id, amount, notes) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        for t in &db.transactions {
            sx.execute(params![t.no, t.date, t.from, t.to, t.amount, t.notes])?;
        }
        let mut sp = tx.prepare(
            "INSERT INTO persons (pos, id, name, employee, supplier, customer) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        for (p, x) in db.persons.iter().enumerate() {
            sp.execute(params![p as i64, x.id, x.name, x.employee, x.supplier, x.customer])?;
        }
        let mut spt = tx.prepare(
            "INSERT INTO person_tx (no, date, from_acc, from_sub, to_acc, to_sub, amount, notes, from_tr, to_tr, vkind, vno)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        )?;
        let mut spta = tx.prepare("INSERT INTO person_tx_allocs (tx_no, pos, inv_no, inv_kind, amount) VALUES (?1, ?2, ?3, ?4, ?5)")?;
        for t in &db.person_tx {
            spt.execute(params![t.no, t.date, t.from_acc, t.from_sub, t.to_acc, t.to_sub, t.amount, t.notes, t.from_tr, t.to_tr, t.vkind, t.vno])?;
            for (q, a) in t.allocs.iter().enumerate() {
                spta.execute(params![t.no, q as i64, a.no, a.kind, a.amount])?;
            }
        }
    }
    tx.commit()
}

pub fn row_named(r: &rusqlite::Row<'_>) -> rusqlite::Result<Named> {
    Ok(Named { id: r.get(0)?, name: r.get(1)?, service: false, last_price: None, subs: vec![], person: None, opening: 0.0 })
}

// هل الجدول موجود؟ (لقواعد قديمة وملفات نسخ قديمة)
fn has_table(conn: &Connection, table: &str) -> bool {
    conn.query_row("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1", params![table], |_| Ok(()))
        .is_ok()
}

// هل الجدول فيه العمود ده؟ (لقواعد قديمة وملفات نسخ قديمة)
fn has_column(conn: &Connection, table: &str, column: &str) -> bool {
    let sql = format!("PRAGMA table_info({})", table);
    let Ok(mut st) = conn.prepare(&sql) else { return false };
    let Ok(rows) = st.query_map([], |r| r.get::<_, String>(1)) else { return false };
    let names: Vec<String> = rows.flatten().collect();
    names.iter().any(|n| n.eq_ignore_ascii_case(column))
}

pub fn load_db(conn: &Connection) -> rusqlite::Result<Db> {
    let mut db = Db::default();
    let meta = |k: &str| -> Option<String> {
        conn.query_row("SELECT value FROM meta WHERE key = ?1", params![k], |r| r.get::<_, String>(0))
            .ok()
    };
    db.version = meta("version").and_then(|v| v.parse().ok()).unwrap_or(0);
    db.main_account = meta("main_account").and_then(|v| v.parse().ok());
    db.next_item_id = meta("next_item_id").and_then(|v| v.parse().ok()).unwrap_or(0);
    db.next_account_id = meta("next_account_id").and_then(|v| v.parse().ok()).unwrap_or(0);
    db.next_treasury_id = meta("next_treasury_id").and_then(|v| v.parse().ok()).unwrap_or(0);
    db.opening_date = meta("opening_date").filter(|d| !d.trim().is_empty());

    // قاعدة قديمة (قبل 0.6.6) مالهاش عمود الرصيد الافتتاحي للصنف — بنقراها عادي وبنعتبره صفر
    let items_sql = if has_column(conn, "items", "opening") {
        "SELECT id, name, service, last_price, opening FROM items ORDER BY pos"
    } else {
        "SELECT id, name, service, last_price, 0 FROM items ORDER BY pos"
    };
    db.items = conn
        .prepare(items_sql)?
        .query_map([], |r| {
            Ok(Named {
                id: r.get(0)?,
                name: r.get(1)?,
                service: r.get(2)?,
                last_price: r.get(3)?,
                subs: vec![],
                person: None,
                opening: r.get::<_, Option<f64>>(4)?.unwrap_or(0.0),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut accs = conn
        .prepare("SELECT id, name FROM accounts ORDER BY pos")?
        .query_map([], row_named)?
        .collect::<Result<Vec<_>, _>>()?;
    {
        let mut ss = conn.prepare("SELECT id, name, person, opening FROM sub_accounts WHERE account_id = ?1 ORDER BY pos")?;
        for a in &mut accs {
            a.subs = ss
                .query_map(params![a.id], |r| {
                    Ok(Named {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        service: false,
                        last_price: None,
                        subs: vec![],
                        person: r.get(2)?,
                        opening: r.get::<_, Option<f64>>(3)?.unwrap_or(0.0),
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
        }
    }
    db.accounts = accs;

    db.treasuries = conn
        .prepare("SELECT id, name, opening FROM treasuries ORDER BY pos")?
        .query_map([], |r| {
            Ok(Named {
                id: r.get(0)?,
                name: r.get(1)?,
                service: false,
                last_price: None,
                subs: vec![],
                person: None,
                opening: r.get::<_, Option<f64>>(2)?.unwrap_or(0.0),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let heads = conn
        .prepare("SELECT pos, kind, no, date, account, sub, treasury, notes, credit, saved FROM invoices ORDER BY pos")?
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                Invoice {
                    kind: r.get(1)?,
                    no: r.get(2)?,
                    date: r.get(3)?,
                    account: r.get(4)?,
                    sub: r.get(5)?,
                    treasury: r.get(6)?,
                    notes: r.get(7)?,
                    credit: r.get::<_, Option<bool>>(8)?.unwrap_or(false),
                    lines: vec![],
                    saved: r.get(9)?,
                    draft: false, // اللي بيتقرا من القرص مش مسودة
                },
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    {
        let mut sl = conn.prepare("SELECT item, qty, price FROM invoice_lines WHERE inv_pos = ?1 ORDER BY pos")?;
        for (pos, mut inv) in heads {
            inv.lines = sl
                .query_map(params![pos], |r| Ok(Line { item: r.get(0)?, qty: r.get(1)?, price: r.get(2)? }))?
                .collect::<Result<Vec<_>, _>>()?;
            db.invoices.push(inv);
        }
    }

    db.transactions = conn
        .prepare("SELECT no, date, from_id, to_id, amount, notes FROM treasury_tx ORDER BY no")?
        .query_map([], |r| {
            Ok(TreasuryTx {
                no: r.get(0)?,
                date: r.get(1)?,
                from: r.get(2)?,
                to: r.get(3)?,
                amount: r.get(4)?,
                notes: r.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    // قراءة الجدول لازم تفشل بخطأ ظاهر لو حصلت مشكلة: قائمة فاضية هنا معناها
    // إن أول حفظ بعدها يمسح جدول الأشخاص كله من القرص.
    db.persons = conn
        .prepare("SELECT id, name, employee, supplier, customer FROM persons ORDER BY pos")
        // قاعدة قديمة جدًا: الأعمدة التلاتة (موظف/مورد/عميل) كانت في مكان تاني
        .or_else(|_| conn.prepare("SELECT id, name, 0, 0, 0 FROM persons ORDER BY pos"))
        .and_then(|mut st| -> rusqlite::Result<Vec<Person>> {
            let v = st
                .query_map([], |r| {
                    Ok(Person { id: r.get(0)?, name: r.get(1)?, employee: r.get(2)?, supplier: r.get(3)?, customer: r.get(4)? })
                })?
                .collect::<Result<Vec<_>, _>>();
            v
        })?;
    db.person_tx = conn
        .prepare("SELECT no, date, from_acc, from_sub, to_acc, to_sub, amount, notes, from_tr, to_tr, vkind, vno FROM person_tx ORDER BY no")
        // ملفات قديمة (قبل تحويل الخزينة ↔ الشخص) مفيهاش عمودي from_tr وto_tr
        .or_else(|_| {
            conn.prepare("SELECT no, date, from_acc, from_sub, to_acc, to_sub, amount, notes, NULL, NULL, 0, 0 FROM person_tx ORDER BY no")
        })
        .and_then(|mut st| -> rusqlite::Result<Vec<PersonTx>> {
            let v = st
                .query_map([], |r| {
                    Ok(PersonTx {
                        no: r.get(0)?,
                        date: r.get(1)?,
                        from_acc: r.get(2)?,
                        from_sub: r.get(3)?,
                        to_acc: r.get(4)?,
                        to_sub: r.get(5)?,
                        from_tr: r.get(8)?,
                        to_tr: r.get(9)?,
                        amount: r.get(6)?,
                        notes: r.get(7)?,
                        vkind: r.get(10)?,
                        vno: r.get(11)?,
                        allocs: Vec::new(),
                    })
                })?
                .collect::<Result<Vec<_>, _>>();
            v
        })?;
    // تخصيص السندات على الفواتير: قاعدة قديمة (قبل ما التخصيص يتخزن) مالهاش الجدول ده،
    // فبنعتبر التخصيص فاضي فيها بدل ما نرفض فتحها.
    if has_table(conn, "person_tx_allocs") {
        let mut sa = conn.prepare("SELECT inv_no, inv_kind, amount FROM person_tx_allocs WHERE tx_no = ?1 ORDER BY pos")?;
        for t in &mut db.person_tx {
            t.allocs = sa
                .query_map(params![t.no], |r| Ok(Alloc { no: r.get(0)?, kind: r.get(1)?, amount: r.get(2)? }))?
                .collect::<Result<Vec<_>, _>>()?;
        }
    }
    Ok(db)
}

// ====================== كلمات المرور في القاعدة ======================
//
// قبل كده كانت البصمات في sahl_v2_settings.json. بقت هنا عشان أداة ريسيت خارجية
// تعدّل صف واحد مباشرة. القراءة بتتعمل في كل مرة (مش محفوظة في الذاكرة) عشان
// لو الأداة كتبت كلمة مرور جديدة والبرنامج شغال، الدخول بيها يشتغل على طول.

// قراءة الحسابين. لو الصف مش موجود (قاعدة قديمة أو أداة مسحت الجدول) بيرجع
// «مفيش كلمة مرور» بدل ما يفشل.
pub fn load_auth(conn: &Connection) -> rusqlite::Result<Auth> {
    let mut a = Auth::default();
    let mut st = conn.prepare("SELECT role, hash, is_set, is_off FROM auth")?;
    let rows = st.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, i64>(2)?,
            r.get::<_, i64>(3)?,
        ))
    })?;
    for row in rows {
        let (role, hash, is_set, is_off) = row?;
        // بصمة موجودة = كلمة مرور متعيّنة، حتى لو العلم مش مظبوط (أداة خارجية كتبت البصمة بس)
        let set = is_set != 0 || !hash.is_empty();
        match role.as_str() {
            ROLE_ADMIN => {
                a.admin_hash = hash;
                a.admin_set = set;
                a.admin_off = is_off != 0;
            }
            ROLE_VIEWER => {
                a.viewer_hash = hash;
                a.viewer_set = set;
            }
            _ => {}
        }
    }
    Ok(a)
}

// كتابة الحسابين في معاملة واحدة (الدورين مع بعض أو ولا حاجة)
pub fn save_auth(conn: &Connection, a: &Auth) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    for (role, hash, set, off) in [
        (ROLE_ADMIN, a.admin_hash.as_str(), a.admin_set, a.admin_off),
        (ROLE_VIEWER, a.viewer_hash.as_str(), a.viewer_set, false),
    ] {
        tx.execute(
            "INSERT INTO auth (role, hash, is_set, is_off) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(role) DO UPDATE SET hash = excluded.hash, is_set = excluded.is_set, is_off = excluded.is_off",
            params![role, hash, set as i64, off as i64],
        )?;
    }
    tx.commit()
}
