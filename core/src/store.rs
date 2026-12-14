// طبقة البيانات المشتركة بين واجهة سطح المكتب القديمة (Slint) والجديدة (Tauri).
// مفيش أي حاجة للواجهة هنا: لا Slint ولا Tauri، بس قاعدة البيانات والقواعد.

use std::fs;

use serde::Serialize;

use crate::db::{db_has_data, load_db, open_db, save_db};
use crate::invoice::{available_for_sale, item_code, last_purchase_price, stock, InvSession, InvoiceView};
use crate::treasury::{
    delete_tx, ep_options, ep_parse, save_add, save_transfer, save_voucher, statement, tx_detail,
    voucher_detail, voucher_options, EpOption, StmtRow, TxDto, VoucherDto, VoucherOptions,
};
use crate::ledger::{self, LedgerView};
use crate::slaughter::{self, SlaughterAnnualView, SlaughterDailyView};
use crate::lists::{self, kind_from_str};
use crate::model::*;
use crate::paths::db_path;
use crate::settings::{load_settings, NameAccount, NameItem, NamePerson, NamesFile, Settings};

pub struct Store {
    pub db: Db,
    pub settings: Settings,
    pub sess: InvSession,
    // التهيئة مسموحة بس بعد تصدير الأسماء وقاعدة البيانات (زي الواجهة القديمة)
    pub reset_names_done: bool,
    pub reset_db_done: bool,
    conn: rusqlite::Connection,
}

// ====================== أشكال البيانات للواجهة ======================

#[derive(Serialize, Clone)]
pub struct SubDto {
    pub index: usize,
    pub id: u32,
    pub name: String,
    pub person: Option<u32>,
    pub person_name: String,
    pub opening: f64,
    pub opening_text: String,
}

#[derive(Serialize, Clone)]
pub struct ItemDto {
    pub index: usize,
    pub id: u32,
    pub name: String,
    pub service: bool,
}

#[derive(Serialize, Clone)]
pub struct AccountDto {
    pub index: usize,
    pub id: u32,
    pub name: String,
    pub subs: Vec<SubDto>,
}

#[derive(Serialize, Clone)]
pub struct TreasuryDto {
    pub index: usize,
    pub id: u32,
    pub name: String,
}

#[derive(Serialize, Clone)]
pub struct PersonDto {
    pub index: usize,
    pub id: u32,
    pub name: String,
    pub supplier: bool,
    pub customer: bool,
    pub employee: bool,
    /// النوع المعروض: "supplier" أو "customer" — لما الشخص مسجل الاتنين بنختار واحد بشكل ثابت
    pub role: String,
}

#[derive(Serialize, Clone)]
pub struct ListsDto {
    pub items: Vec<ItemDto>,
    pub accounts: Vec<AccountDto>,
    pub treasuries: Vec<TreasuryDto>,
    pub persons: Vec<PersonDto>,
    pub db_path: String,
}

impl Store {
    /// يفتح قاعدة البيانات في مجلد البرنامج. لو مش قادرة تفتح أو تتكتب، بيرجع رسالة واضحة.
    pub fn open() -> Result<Self, String> {
        let path = db_path();
        let db_str = path.to_string_lossy().to_string();
        let conn = open_db(&db_str).map_err(|e| {
            format!(
                "تعذّر فتح قاعدة البيانات:\n{}\n\n{}\n\nاتأكد إن المجلد موجود وإن الملف مش مفتوح في برنامج تاني، وإن لك صلاحية كتابة فيه.",
                path.display(),
                e
            )
        })?;
        // قاعدة بيانات جديدة ومعزولة: مش بنقرا ولا بنستورد أي ملف من نسخة قديمة.
        // لو الملف الجديد مش موجود، بنبدأ بقاعدة فاضية (الحسابات الافتراضية بس).
        let mut db: Db = if db_has_data(&conn).unwrap_or(false) {
            load_db(&conn).unwrap_or_default()
        } else {
            Db::default()
        };
        db.migrate();
        let settings = load_settings();
        // فتح جلسة الفواتير: بتضمن وجود مسودة شراء ومسودة بيع وظبط الافتراضيات
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        let sess = InvSession::open(&mut db, &today);
        save_db(&conn, &db)
            .map_err(|e| format!("تعذّر حفظ قاعدة البيانات في:\n{}\n\n{}", path.display(), e))?;
        Ok(Store {
            db,
            settings,
            sess,
            reset_names_done: false,
            reset_db_done: false,
            conn,
        })
    }


    // نسخة من قاعدة البيانات في ملف تاني (VACUUM INTO = ملف نضيف ومضغوط)
    pub fn db_export(&mut self, path: &std::path::Path) -> Result<(), String> {
        // ممنوع التصدير فوق قاعدة البيانات الشغّالة نفسها
        if let (Ok(a), Ok(b)) = (fs::canonicalize(path), fs::canonicalize(db_path())) {
            if a == b {
                return Err("اختر ملفًا غير قاعدة البيانات الحالية".into());
            }
        }
        self.persist()?;
        if path.exists() {
            fs::remove_file(path).map_err(|e| format!("تعذّر استبدال الملف: {}", e))?;
        }
        let p = path.to_string_lossy().replace('\'', "''");
        self.conn
            .execute(&format!("VACUUM INTO '{}'", p), [])
            .map_err(|e| format!("تعذّر تصدير القاعدة: {}", e))?;
        self.reset_db_done = true;
        Ok(())
    }

    // استبدال كل البيانات ببيانات ملف تاني
    pub fn db_import(&mut self, path: &std::path::Path) -> Result<(), String> {
        let src = rusqlite::Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .map_err(|e| format!("تعذّر فتح الملف: {}", e))?;
        if !db_has_data(&src).unwrap_or(false) {
            return Err("الملف ليس قاعدة بيانات المحاسبة (أو فاضي)".into());
        }
        let mut db = load_db(&src).map_err(|e| format!("تعذّر قراءة الملف: {}", e))?;
        db.migrate();
        self.db = db;
        // جلسة الفواتير من الأول: مسودة شراء ومسودة بيع وظبط الافتراضيات
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        self.sess = InvSession::open(&mut self.db, &today);
        self.persist()?;
        Ok(())
    }

    pub fn persist(&self) -> Result<(), String> {
        save_db(&self.conn, &self.db)
            .map_err(|e| format!("تعذّر حفظ البيانات: {} — آخر تعديل لسه مش محفوظ على القرص", e))
    }

    pub fn save_settings(&self) -> Result<(), String> {
        crate::settings::save_settings_file(&self.settings)
    }

    pub fn lists(&self) -> ListsDto {
        ListsDto {
            items: self
                .db
                .items
                .iter()
                .enumerate()
                .map(|(index, n)| ItemDto {
                    index,
                    id: n.id,
                    name: n.name.clone(),
                    service: n.service,
                })
                .collect(),
            accounts: self
                .db
                .accounts
                .iter()
                .enumerate()
                .map(|(index, a)| AccountDto {
                    index,
                    id: a.id,
                    name: a.name.clone(),
                    subs: a
                        .subs
                        .iter()
                        .enumerate()
                        .map(|(index, s)| SubDto {
                            index,
                            id: s.id,
                            name: s.name.clone(),
                            person: s.person,
                            person_name: s
                                .person
                                .and_then(|p| self.db.persons.iter().find(|x| x.id == p))
                                .map(|x| x.name.clone())
                                .unwrap_or_default(),
                            opening: s.opening,
                            opening_text: if s.opening.abs() < 0.005 {
                                String::new()
                            } else {
                                crate::text::fmt_money(s.opening)
                            },
                        })
                        .collect(),
                })
                .collect(),
            treasuries: self
                .db
                .treasuries
                .iter()
                .enumerate()
                .map(|(index, t)| TreasuryDto {
                    index,
                    id: t.id,
                    name: t.name.clone(),
                })
                .collect(),
            persons: self
                .db
                .persons
                .iter()
                .enumerate()
                .map(|(index, p)| PersonDto {
                    index,
                    id: p.id,
                    name: p.name.clone(),
                    supplier: p.supplier,
                    customer: p.customer,
                    employee: p.employee,
                    role: crate::accounts::person_role(&self.db, p),
                })
                .collect(),
            db_path: db_path().display().to_string(),
        }
    }

    // ====================== التبويب الأول ======================

    pub fn add(&mut self, kind: &str, name: &str) -> Result<ListsDto, String> {
        let k = kind_from_str(kind)?;
        match k {
            lists::KIND_ITEMS => lists::add_named(&mut self.db.items, name, &mut self.db.next_item_id)?,
            lists::KIND_ACCOUNTS => {
                lists::add_named(&mut self.db.accounts, name, &mut self.db.next_account_id)?
            }
            lists::KIND_TREASURIES => {
                lists::add_named(&mut self.db.treasuries, name, &mut self.db.next_treasury_id)?
            }
            _ => lists::add_person(&mut self.db.persons, name)?,
        }
        self.persist()?;
        Ok(self.lists())
    }

    pub fn rename(&mut self, kind: &str, index: i32, name: &str) -> Result<ListsDto, String> {
        let k = kind_from_str(kind)?;
        lists::rename_in_list(&mut self.db, k, index, name)?;
        self.persist()?;
        Ok(self.lists())
    }

    pub fn reorder(&mut self, kind: &str, from: i32, to: i32) -> Result<ListsDto, String> {
        let k = kind_from_str(kind)?;
        lists::reorder_in_list(&mut self.db, k, from, to)?;
        self.persist()?;
        Ok(self.lists())
    }

    pub fn delete(&mut self, kind: &str, index: i32) -> Result<ListsDto, String> {
        let k = kind_from_str(kind)?;
        lists::delete_from_list(&mut self.db, k, index)?;
        self.persist()?;
        Ok(self.lists())
    }

    pub fn set_item(&mut self, id: u32, name: &str, service: bool) -> Result<ListsDto, String> {
        lists::save_item(&mut self.db, id, name, service)?;
        self.persist()?;
        Ok(self.lists())
    }

    pub fn set_person(
        &mut self,
        id: u32,
        name: &str,
        supplier: bool,
        customer: bool,
        employee: bool,
    ) -> Result<ListsDto, String> {
        lists::save_person(&mut self.db, id, name, supplier, customer, employee)?;
        self.persist()?;
        Ok(self.lists())
    }

    pub fn add_sub(
        &mut self,
        account_index: usize,
        name: &str,
        person: Option<u32>,
    ) -> Result<ListsDto, String> {
        lists::add_sub(&mut self.db, account_index, name, person)?;
        self.persist()?;
        Ok(self.lists())
    }

    pub fn set_sub_person(
        &mut self,
        account_index: usize,
        sub: i32,
        person: Option<u32>,
    ) -> Result<ListsDto, String> {
        lists::set_sub_person(&mut self.db, account_index, sub, person)?;
        self.persist()?;
        Ok(self.lists())
    }

    pub fn rename_sub(
        &mut self,
        account_index: usize,
        sub_index: i32,
        name: &str,
    ) -> Result<ListsDto, String> {
        lists::rename_sub(&mut self.db, account_index, sub_index, name)?;
        self.persist()?;
        Ok(self.lists())
    }

    // الرصيد الافتتاحي لحساب فرعي (فاضي = صفر)
    pub fn set_sub_opening(
        &mut self,
        account_index: usize,
        sub_index: i32,
        text: String,
    ) -> Result<ListsDto, String> {
        let acc = self
            .db
            .accounts
            .get(account_index)
            .ok_or("الحساب غير موجود")?;
        let acc_id = acc.id;
        let sub = acc
            .subs
            .get(if sub_index < 0 { usize::MAX } else { sub_index as usize })
            .ok_or("الحساب الفرعي غير موجود")?;
        let sub_id = sub.id;
        crate::accounts::set_opening(&mut self.db, acc_id, sub_id, &text)?;
        self.persist()?;
        Ok(self.lists())
    }

    pub fn reorder_sub(
        &mut self,
        account_index: usize,
        from: i32,
        to: i32,
    ) -> Result<ListsDto, String> {
        lists::reorder_sub(&mut self.db, account_index, from, to)?;
        self.persist()?;
        Ok(self.lists())
    }

    pub fn delete_sub(&mut self, account_index: usize, sub_index: i32) -> Result<ListsDto, String> {
        lists::delete_sub(&mut self.db, account_index, sub_index)?;
        self.persist()?;
        Ok(self.lists())
    }


    // استيراد الأسماء (المنطق في crate::settings::import_names)
    pub fn import_names(&mut self, file: &NamesFile) -> Result<String, String> {
        let msg = crate::settings::import_names(&mut self.db, file)?;
        self.persist()?;
        Ok(msg)
    }

    // تصدير الأسماء اتعمل: التهيئة بقت مسموحة من ناحية الأسماء
    pub fn names_exported(&mut self) {
        self.reset_names_done = true;
    }

    // تهيئة البرنامج: مسح كل البيانات والبدء من جديد
    pub fn db_reset(&mut self) -> Result<(), String> {
        if !(self.reset_names_done && self.reset_db_done) {
            return Err("صدّر ملف الأسماء وقاعدة البيانات أولاً".into());
        }
        let mut db = Db::default();
        db.migrate();
        self.db = db;
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        self.sess = InvSession::open(&mut self.db, &today);
        self.persist()?;
        self.reset_names_done = false;
        self.reset_db_done = false;
        Ok(())
    }

    // ====================== الأسماء (تصدير) ======================

    pub fn export_names(&mut self) -> Result<NamesFile, String> {
        Ok(NamesFile {
            items: self
                .db
                .items
                .iter()
                .map(|n| NameItem {
                    name: n.name.clone(),
                    service: n.service,
                })
                .collect(),
            accounts: self
                .db
                .accounts
                .iter()
                .map(|a| NameAccount {
                    name: a.name.clone(),
                    subs: a.subs.iter().map(|s| s.name.clone()).collect(),
                    person_subs: vec![],
                })
                .collect(),
            treasuries: self.db.treasuries.iter().map(|t| t.name.clone()).collect(),
            persons: self
                .db
                .persons
                .iter()
                .map(|p| NamePerson {
                    name: p.name.clone(),
                    supplier: p.supplier,
                    customer: p.customer,
                    employee: p.employee,
                })
                .collect(),
        })
    }
}

// ====================== الفواتير (التبويب الثاني) ======================

#[derive(Serialize, Clone)]
pub struct ItemInfoDto {
    pub id: u32,
    pub name: String,
    pub service: bool,
    pub code: usize,
    pub stock: f64,
    pub available: f64,
    pub last_price: Option<f64>,
    pub price_text: String,
}

impl Store {
    pub fn inv_view(&self) -> InvoiceView {
        self.sess.view(&self.db)
    }

    pub fn item_info(&self, item: u32) -> Option<ItemInfoDto> {
        let it = self.db.items.iter().find(|i| i.id == item)?;
        let last = last_purchase_price(&self.db, item);
        Some(ItemInfoDto {
            id: it.id,
            name: it.name.clone(),
            service: it.service,
            code: item_code(&self.db, it.id),
            stock: stock(&self.db, it.id),
            available: available_for_sale(&self.db, it.id),
            last_price: last,
            price_text: last.map(crate::text::fmt_money).unwrap_or_default(),
        })
    }

    pub fn inv_set_header(
        &mut self,
        date: Option<String>,
        account: Option<Option<u32>>,
        sub: Option<Option<u32>>,
        treasury: Option<Option<u32>>,
        notes: Option<String>,
        credit: Option<bool>,
    ) -> Result<InvoiceView, String> {
        self.sess
            .set_header(&mut self.db, date, account, sub, treasury, notes, credit)?;
        self.persist()?;
        Ok(self.sess.view(&self.db))
    }

    pub fn inv_add_line(&mut self, item: u32, qty: String, price: String) -> Result<InvoiceView, String> {
        self.sess.add_line(&mut self.db, item, &qty, &price)?;
        self.persist()?;
        Ok(self.sess.view(&self.db))
    }

    pub fn inv_edit_line(&mut self, row: usize, qty: String, price: String) -> Result<InvoiceView, String> {
        self.sess.apply_edit(&mut self.db, row, &qty, &price)?;
        self.persist()?;
        Ok(self.sess.view(&self.db))
    }

    pub fn inv_delete_line(&mut self, row: usize) -> Result<InvoiceView, String> {
        self.sess.delete_line(&mut self.db, row)?;
        self.persist()?;
        Ok(self.sess.view(&self.db))
    }

    pub fn inv_undo(&mut self) -> Result<InvoiceView, String> {
        self.sess.undo(&mut self.db)?;
        self.persist()?;
        Ok(self.sess.view(&self.db))
    }

    pub fn inv_save(&mut self) -> Result<InvoiceView, String> {
        self.sess.save(&mut self.db)?;
        self.persist()?;
        Ok(self.sess.view(&self.db))
    }

    pub fn inv_delete(&mut self) -> Result<InvoiceView, String> {
        self.sess.delete_invoice(&mut self.db)?;
        self.persist()?;
        Ok(self.sess.view(&self.db))
    }

    pub fn inv_go(&mut self, dir: i32) -> Result<InvoiceView, String> {
        self.sess.go(&self.db, dir);
        Ok(self.sess.view(&self.db))
    }

    // فتح فاتورة محددة بالموقع (من كشف الخزينة)
    pub fn inv_seek(&mut self, pos: i32) -> Result<InvoiceView, String> {
        if pos < 0 {
            return Err("الفاتورة غير موجودة".to_string());
        }
        let pos = pos as usize;
        let kind = self
            .db
            .invoices
            .get(pos)
            .map(|i| i.kind)
            .ok_or_else(|| "الفاتورة غير موجودة".to_string())?;
        self.sess.kind = kind;
        self.sess.cur = pos;
        Ok(self.sess.view(&self.db))
    }

    pub fn inv_switch_kind(&mut self, kind: u8) -> Result<InvoiceView, String> {
        self.sess.switch_kind(&mut self.db, kind);
        self.persist()?;
        Ok(self.sess.view(&self.db))
    }
}

// ====================== كشف الخزينة ======================

#[derive(Serialize, Clone)]
pub struct StatementDto {
    pub rows: Vec<StmtRow>,
    pub summary: String,
    pub tid: u32,
    pub from: String,
    pub to: String,
    pub all_tr: u32,
    pub other_tr: u32,
}

impl Store {
    // حركات الفواتير اللي كوّنت رقم صنف في تقرير المخزن (بيع أو شراء) — من كل الخزائن
    pub fn item_statement(
        &self,
        item: u32,
        dir: u8,
        from: &str,
        to: &str,
    ) -> Result<StatementDto, String> {
        let base = self.statement(ALL_TR, from, to)?;
        let want_kind: u8 = if dir == 1 { 1 } else { 0 };
        let name = self
            .db
            .items
            .iter()
            .find(|i| i.id == item)
            .map(|i| i.name.clone())
            .unwrap_or_default();
        let mut rows: Vec<StmtRow> = Vec::new();
        for r in base.rows {
            if r.inv < 0 {
                continue;
            }
            let Some(inv) = self.db.invoices.get(r.inv as usize) else { continue };
            if inv.kind != want_kind || !inv.lines.iter().any(|l| l.item == item) {
                continue;
            }
            let mut row = r;
            row.serial = rows.len();
            row.balance = String::new();
            rows.push(row);
        }
        let label = if want_kind == 1 { "بيع" } else { "شراء" };
        let summary = format!(
            "حركات {} — {} من {} إلى {} ({} حركة)",
            name,
            label,
            base.from,
            base.to,
            rows.len()
        );
        Ok(StatementDto {
            rows,
            summary,
            tid: ALL_TR,
            from: base.from,
            to: base.to,
            all_tr: ALL_TR,
            other_tr: OTHER_TR,
        })
    }

    pub fn statement(&self, tid: u32, from: &str, to: &str) -> Result<StatementDto, String> {
        let f = crate::text::parse_date(from).ok_or("تاريخ البداية لازم يكون بالشكل 2026-11-11")?;
        let t = crate::text::parse_date(to).ok_or("تاريخ النهاية لازم يكون بالشكل 2026-11-11")?;
        if t < f {
            return Err("تاريخ النهاية قبل البداية".into());
        }
        let (rows, summary) = statement(&self.db, tid, f, t);
        Ok(StatementDto {
            rows,
            summary,
            tid,
            from: f.format("%Y-%m-%d").to_string(),
            to: t.format("%Y-%m-%d").to_string(),
            all_tr: ALL_TR,
            other_tr: OTHER_TR,
        })
    }
}

// ====================== حركات الخزينة: إضافة / تحويل / حذف ======================

#[derive(Serialize, Clone)]
pub struct TxDefaults {
    pub date: String,
    pub bank: String,
}

impl Store {
    pub fn tx_options(&self) -> Vec<EpOption> {
        ep_options(&self.db)
    }

    pub fn tx_detail(&self, no: u32) -> Option<TxDto> {
        tx_detail(&self.db, no)
    }

    pub fn tx_defaults(&self) -> TxDefaults {
        TxDefaults {
            date: self.sess.session_date.clone(),
            bank: crate::invoice::default_treasury(&self.db)
                .map(|id| crate::lists::name_of(&self.db.treasuries, Some(id)))
                .unwrap_or_default(),
        }
    }

    pub fn tx_save_add(
        &mut self,
        cur: Option<u32>,
        date: &str,
        amount: &str,
        notes: &str,
    ) -> Result<String, String> {
        let msg = save_add(&mut self.db, cur, date, amount, notes)?;
        self.persist()?;
        Ok(msg)
    }

    pub fn tx_save_transfer(
        &mut self,
        cur: Option<u32>,
        from: &str,
        to: &str,
        date: &str,
        amount: &str,
        notes: &str,
    ) -> Result<String, String> {
        let f = ep_parse(from).ok_or("اختر الجهة المحوَّل منها (خزينة أو حساب فرعي)")?;
        let t = ep_parse(to).ok_or("اختر الجهة المحوَّل إليها (خزينة أو حساب فرعي)")?;
        let msg = save_transfer(&mut self.db, cur, f, t, date, amount, notes)?;
        self.persist()?;
        Ok(msg)
    }

    pub fn tx_delete(&mut self, no: u32) -> Result<String, String> {
        delete_tx(&mut self.db, no)?;
        self.persist()?;
        Ok("تم حذف الحركة".to_string())
    }

    // ---------- دفتر المورد ----------

    pub fn trader_ledger(&self, acc: u32, sub: u32, month: &str) -> LedgerView {
        ledger::ledger(&self.db, acc, sub, month)
    }

    // ---------- الذبح اليومي والسنوي ----------

    pub fn slaughter_daily(&self, month: &str) -> SlaughterDailyView {
        slaughter::daily_view(&self.db, month)
    }

    pub fn slaughter_annual(&self, year: i32) -> SlaughterAnnualView {
        slaughter::annual_view(&self.db, year)
    }

    // حفظ يوم: لو الأعداد كلها صفر بيتشال السطر
    pub fn slaughter_save_day(&mut self, date: &str, cows: f64, goats: f64, sheep: f64) -> Result<SlaughterDailyView, String> {
        let date = crate::text::norm_digits(date.trim());
        let month = date.get(0..7).unwrap_or("").to_string();
        if month.len() != 7 {
            return Err("التاريخ مش مظبوط".into());
        }
        let empty = cows.abs() < 0.0005 && goats.abs() < 0.0005 && sheep.abs() < 0.0005;
        if empty {
            self.db.slaughter_daily.retain(|d| d.date != date);
        } else if let Some(d) = self.db.slaughter_daily.iter_mut().find(|d| d.date == date) {
            d.cows = cows;
            d.goats = goats;
            d.sheep = sheep;
        } else {
            self.db.slaughter_daily.push(SlaughterDay { date: date.clone(), cows, goats, sheep });
            self.db.slaughter_daily.sort_by(|a, b| a.date.cmp(&b.date));
        }
        self.persist()?;
        Ok(slaughter::daily_view(&self.db, &month))
    }

    pub fn slaughter_delete_day(&mut self, date: &str) -> Result<SlaughterDailyView, String> {
        let date = crate::text::norm_digits(date.trim());
        let month = date.get(0..7).unwrap_or("").to_string();
        self.db.slaughter_daily.retain(|d| d.date != date);
        self.persist()?;
        Ok(slaughter::daily_view(&self.db, &month))
    }

    pub fn slaughter_set_opening(&mut self, cows: f64, goats: f64, sheep: f64) -> Result<SlaughterAnnualView, String> {
        self.db.slaughter_opening = SlaughterCount { cows, goats, sheep };
        self.persist()?;
        Ok(slaughter::annual_view(&self.db, chrono::Datelike::year(&chrono::Local::now())))
    }

    // ---------- سندات القبض والصرف ----------

    pub fn voucher_options(&self) -> VoucherOptions {
        voucher_options(&self.db)
    }

    pub fn voucher_detail(&self, no: u32) -> Option<VoucherDto> {
        voucher_detail(&self.db, no)
    }

    pub fn voucher_save(
        &mut self,
        cur: Option<u32>,
        vkind: u8,
        date: &str,
        account: &str,
        treasury: &str,
        amount: &str,
        notes: &str,
    ) -> Result<String, String> {
        let Ep::Per(acc, sub) = ep_parse(account).ok_or("اختر الحساب")? else {
            return Err("اختر الحساب من القائمة".into());
        };
        let Ep::Tr(tr) = ep_parse(treasury).ok_or("اختر الخزينة")? else {
            return Err("اختر الخزينة من القائمة".into());
        };
        let msg = save_voucher(&mut self.db, cur, vkind, date, acc, sub, tr, amount, notes)?;
        self.persist()?;
        Ok(msg)
    }
}

// ====================== تقرير حركة المخزن ======================

#[derive(Serialize, Clone)]
pub struct StockViewDto {
    pub rows: Vec<crate::stock::StockRowDto>,
    pub summary: String,
    pub from: String,
    pub to: String,
}

impl Store {
    pub fn stock_view(&self, from: &str, to: &str) -> Result<StockViewDto, String> {
        let f = crate::text::parse_date(from).ok_or("تاريخ البداية غير صحيح")?;
        let t = crate::text::parse_date(to).ok_or("تاريخ النهاية غير صحيح")?;
        if f > t {
            return Err("تاريخ البداية بعد تاريخ النهاية".into());
        }
        let (rows, summary) = crate::stock::stock_view(&self.db, f, t);
        Ok(StockViewDto {
            rows,
            summary,
            from: f.format("%Y-%m-%d").to_string(),
            to: t.format("%Y-%m-%d").to_string(),
        })
    }
}

// ====================== المركز المالي (المطابقة) ======================

impl Store {
    // ---------- تاب الحسابات ----------

    pub fn accounts_view(&self) -> crate::accounts::AccountView {
        crate::accounts::view(&self.db)
    }

    pub fn account_statement(
        &self,
        acc: u32,
        sub: u32,
        from: &str,
        to: &str,
    ) -> Result<crate::accounts::AccountStmt, String> {
        crate::accounts::account_statement(&self.db, acc, sub, from, to)
    }

    pub fn recon_view(&self) -> crate::recon::ReconView {
        crate::recon::recon_view(&self.db)
    }

    pub fn recon_toggle(&mut self, index: usize) -> Result<crate::recon::ReconView, String> {
        crate::recon::toggle(&mut self.db, index)?;
        self.persist()?;
        Ok(crate::recon::recon_view(&self.db))
    }

    pub fn recon_set_name(&mut self, grp: u8, index: usize, name: &str) -> Result<crate::recon::ReconView, String> {
        crate::recon::set_name(&mut self.db, grp, index, name)?;
        self.persist()?;
        Ok(crate::recon::recon_view(&self.db))
    }

    pub fn recon_set_amount(&mut self, grp: u8, index: usize, amount: &str) -> Result<crate::recon::ReconView, String> {
        crate::recon::set_amount(&mut self.db, grp, index, amount)?;
        self.persist()?;
        Ok(crate::recon::recon_view(&self.db))
    }

    pub fn recon_set_field(&mut self, which: u8, value: &str) -> Result<crate::recon::ReconView, String> {
        crate::recon::set_field(&mut self.db, which, value)?;
        self.persist()?;
        Ok(crate::recon::recon_view(&self.db))
    }

    pub fn recon_add(&mut self, grp: u8) -> Result<crate::recon::ReconView, String> {
        crate::recon::add_item(&mut self.db, grp)?;
        self.persist()?;
        Ok(crate::recon::recon_view(&self.db))
    }

    pub fn recon_remove(&mut self, grp: u8, index: usize) -> Result<crate::recon::ReconView, String> {
        crate::recon::remove_item(&mut self.db, grp, index);
        self.persist()?;
        Ok(crate::recon::recon_view(&self.db))
    }
}
