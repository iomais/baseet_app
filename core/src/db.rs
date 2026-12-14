use rusqlite::{params, Connection};

use crate::model::*;

pub fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT);
         CREATE TABLE IF NOT EXISTS items (
             pos INTEGER NOT NULL, id INTEGER PRIMARY KEY, name TEXT NOT NULL,
             service INTEGER NOT NULL DEFAULT 0, last_price REAL);
         CREATE TABLE IF NOT EXISTS accounts (
             pos INTEGER NOT NULL, id INTEGER PRIMARY KEY, name TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS sub_accounts (
             account_id INTEGER NOT NULL, pos INTEGER NOT NULL, id INTEGER NOT NULL, name TEXT NOT NULL,
             person INTEGER, opening REAL NOT NULL DEFAULT 0,
             PRIMARY KEY (account_id, id));
         CREATE TABLE IF NOT EXISTS treasuries (
             pos INTEGER NOT NULL, id INTEGER PRIMARY KEY, name TEXT NOT NULL);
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
         CREATE TABLE IF NOT EXISTS trader_rows (
             pos INTEGER PRIMARY KEY, acc INTEGER NOT NULL, sub INTEGER NOT NULL,
             date TEXT NOT NULL, note TEXT NOT NULL DEFAULT '',
             qty REAL NOT NULL DEFAULT 0, cows REAL NOT NULL DEFAULT 0, goats REAL NOT NULL DEFAULT 0,
             sheep REAL NOT NULL DEFAULT 0, price REAL NOT NULL DEFAULT 0,
             total REAL NOT NULL DEFAULT 0, paid REAL NOT NULL DEFAULT 0, imported INTEGER NOT NULL DEFAULT 1);
         CREATE TABLE IF NOT EXISTS slaughter_daily (
             date TEXT PRIMARY KEY, cows REAL NOT NULL DEFAULT 0,
             goats REAL NOT NULL DEFAULT 0, sheep REAL NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS slaughter_annual (
             year INTEGER NOT NULL, month INTEGER NOT NULL,
             cows REAL NOT NULL DEFAULT 0, goats REAL NOT NULL DEFAULT 0, sheep REAL NOT NULL DEFAULT 0,
             PRIMARY KEY (year, month));
         CREATE TABLE IF NOT EXISTS person_tx (
             no INTEGER PRIMARY KEY, date TEXT NOT NULL, from_acc INTEGER NOT NULL, from_sub INTEGER NOT NULL,
             to_acc INTEGER NOT NULL, to_sub INTEGER NOT NULL, amount REAL NOT NULL, notes TEXT NOT NULL DEFAULT '',
             from_tr INTEGER, to_tr INTEGER,
             vkind INTEGER NOT NULL DEFAULT 0, vno INTEGER NOT NULL DEFAULT 0);",
    )?;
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
    Ok(())
}

pub fn open_db(path: &str) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    init_schema(&conn)?;
    Ok(conn)
}

// فيه بيانات محفوظة؟ (بنكتب version في meta مع كل حفظ)
pub fn db_has_data(conn: &Connection) -> rusqlite::Result<bool> {
    let n: i64 = conn.query_row("SELECT COUNT(*) FROM meta", [], |r| r.get(0))?;
    Ok(n > 0)
}

// بيكتب كل البيانات في معاملة واحدة (يا كلها يا ولا حاجة)
pub fn save_db(conn: &Connection, db: &Db) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    for t in [
        "meta", "items", "accounts", "sub_accounts", "treasuries", "invoices", "invoice_lines", "treasury_tx",
        "persons", "person_tx", "slaughter_daily", "slaughter_annual", "trader_rows",
    ] {
        tx.execute(&format!("DELETE FROM {}", t), [])?;
    }
    tx.execute("INSERT INTO meta (key, value) VALUES ('version', ?1)", params![db.version.to_string()])?;
    if let Some(m) = db.main_account {
        tx.execute("INSERT INTO meta (key, value) VALUES ('main_account', ?1)", params![m.to_string()])?;
    }
    if let Ok(j) = serde_json::to_string(&db.recon) {
        tx.execute("INSERT INTO meta (key, value) VALUES ('recon', ?1)", params![j])?;
    }
    if let Ok(j) = serde_json::to_string(&db.slaughter_opening) {
        tx.execute("INSERT INTO meta (key, value) VALUES ('slaughter_opening', ?1)", params![j])?;
    }
    tx.execute("INSERT INTO meta (key, value) VALUES ('next_item_id', ?1)", params![db.next_item_id.to_string()])?;
    tx.execute("INSERT INTO meta (key, value) VALUES ('next_account_id', ?1)", params![db.next_account_id.to_string()])?;
    tx.execute("INSERT INTO meta (key, value) VALUES ('next_treasury_id', ?1)", params![db.next_treasury_id.to_string()])?;
    {
        let mut st = tx.prepare("INSERT INTO items (pos, id, name, service, last_price) VALUES (?1, ?2, ?3, ?4, ?5)")?;
        for (p, n) in db.items.iter().enumerate() {
            st.execute(params![p as i64, n.id, n.name, n.service, n.last_price])?;
        }
        let mut sa = tx.prepare("INSERT INTO accounts (pos, id, name) VALUES (?1, ?2, ?3)")?;
        let mut ss = tx.prepare("INSERT INTO sub_accounts (account_id, pos, id, name, person, opening) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")?;
        for (p, a) in db.accounts.iter().enumerate() {
            sa.execute(params![p as i64, a.id, a.name])?;
            for (q, s) in a.subs.iter().enumerate() {
                ss.execute(params![a.id, q as i64, s.id, s.name, s.person, s.opening])?;
            }
        }
        let mut stt = tx.prepare("INSERT INTO treasuries (pos, id, name) VALUES (?1, ?2, ?3)")?;
        for (p, n) in db.treasuries.iter().enumerate() {
            stt.execute(params![p as i64, n.id, n.name])?;
        }
        let mut si = tx.prepare(
            "INSERT INTO invoices (pos, kind, no, date, account, sub, treasury, notes, credit, saved)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        )?;
        let mut sl = tx.prepare("INSERT INTO invoice_lines (inv_pos, pos, item, qty, price) VALUES (?1, ?2, ?3, ?4, ?5)")?;
        for (p, i) in db.invoices.iter().enumerate() {
            si.execute(params![p as i64, i.kind, i.no, i.date, i.account, i.sub, i.treasury, i.notes, i.credit, i.saved])?;
            for (q, l) in i.lines.iter().enumerate() {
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
        let mut tr = tx.prepare(
            "INSERT INTO trader_rows (pos, acc, sub, date, note, qty, cows, goats, sheep, price, total, paid, imported)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        )?;
        for (p, r) in db.trader_rows.iter().enumerate() {
            tr.execute(params![p as i64, r.acc, r.sub, r.date, r.note, r.qty, r.cows, r.goats, r.sheep, r.price, r.total, r.paid, r.imported])?;
        }
        let mut sd = tx.prepare("INSERT INTO slaughter_daily (date, cows, goats, sheep) VALUES (?1, ?2, ?3, ?4)")?;
        for d in &db.slaughter_daily {
            sd.execute(params![d.date, d.cows, d.goats, d.sheep])?;
        }
        let mut sy = tx.prepare("INSERT INTO slaughter_annual (year, month, cows, goats, sheep) VALUES (?1, ?2, ?3, ?4, ?5)")?;
        for m in &db.slaughter_annual {
            sy.execute(params![m.year, m.month, m.cows, m.goats, m.sheep])?;
        }
        for t in &db.person_tx {
            spt.execute(params![t.no, t.date, t.from_acc, t.from_sub, t.to_acc, t.to_sub, t.amount, t.notes, t.from_tr, t.to_tr, t.vkind, t.vno])?;
        }
    }
    tx.commit()
}

pub fn row_named(r: &rusqlite::Row<'_>) -> rusqlite::Result<Named> {
    Ok(Named { id: r.get(0)?, name: r.get(1)?, service: false, last_price: None, subs: vec![], person: None, opening: 0.0 })
}

pub fn load_db(conn: &Connection) -> rusqlite::Result<Db> {
    let mut db = Db::default();
    let meta = |k: &str| -> Option<String> {
        conn.query_row("SELECT value FROM meta WHERE key = ?1", params![k], |r| r.get::<_, String>(0))
            .ok()
    };
    db.version = meta("version").and_then(|v| v.parse().ok()).unwrap_or(0);
    db.main_account = meta("main_account").and_then(|v| v.parse().ok());
    db.recon = meta("recon").and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default();
    db.next_item_id = meta("next_item_id").and_then(|v| v.parse().ok()).unwrap_or(0);
    db.next_account_id = meta("next_account_id").and_then(|v| v.parse().ok()).unwrap_or(0);
    db.next_treasury_id = meta("next_treasury_id").and_then(|v| v.parse().ok()).unwrap_or(0);

    db.slaughter_opening = meta("slaughter_opening")
        .and_then(|v| serde_json::from_str(&v).ok())
        .unwrap_or_default();
    db.trader_rows = conn
        .prepare("SELECT acc, sub, date, note, qty, cows, goats, sheep, price, total, paid, imported FROM trader_rows ORDER BY pos")?
        .query_map([], |r| {
            Ok(TraderRow {
                acc: r.get(0)?, sub: r.get(1)?, date: r.get(2)?, note: r.get(3)?,
                qty: r.get(4)?, cows: r.get(5)?, goats: r.get(6)?, sheep: r.get(7)?,
                price: r.get(8)?, total: r.get(9)?, paid: r.get(10)?, imported: r.get(11)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    db.slaughter_daily = conn
        .prepare("SELECT date, cows, goats, sheep FROM slaughter_daily ORDER BY date")?
        .query_map([], |r| {
            Ok(SlaughterDay { date: r.get(0)?, cows: r.get(1)?, goats: r.get(2)?, sheep: r.get(3)? })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    db.slaughter_annual = conn
        .prepare("SELECT year, month, cows, goats, sheep FROM slaughter_annual ORDER BY year, month")?
        .query_map([], |r| {
            Ok(SlaughterMonth { year: r.get(0)?, month: r.get(1)?, cows: r.get(2)?, goats: r.get(3)?, sheep: r.get(4)? })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    db.items = conn
        .prepare("SELECT id, name, service, last_price FROM items ORDER BY pos")?
        .query_map([], |r| {
            Ok(Named {
                id: r.get(0)?,
                name: r.get(1)?,
                service: r.get(2)?,
                last_price: r.get(3)?,
                subs: vec![],
                person: None,
                opening: 0.0,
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
        .prepare("SELECT id, name FROM treasuries ORDER BY pos")?
        .query_map([], row_named)?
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
    db.persons = conn
        .prepare("SELECT id, name, employee, supplier, customer FROM persons ORDER BY pos")
        .and_then(|mut st| -> rusqlite::Result<Vec<Person>> {
            let v = st
                .query_map([], |r| {
                    Ok(Person { id: r.get(0)?, name: r.get(1)?, employee: r.get(2)?, supplier: r.get(3)?, customer: r.get(4)? })
                })?
                .collect::<Result<Vec<_>, _>>();
            v
        })
        .unwrap_or_default();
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
                    })
                })?
                .collect::<Result<Vec<_>, _>>();
            v
        })
        .unwrap_or_default();
    Ok(db)
}
