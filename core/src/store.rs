// طبقة البيانات المشتركة بين واجهة سطح المكتب القديمة (Slint) والجديدة (Tauri).
// مفيش أي حاجة للواجهة هنا: لا Slint ولا Tauri، بس قاعدة البيانات والقواعد.

use std::fs;

use serde::Serialize;

use crate::db::{db_has_data, load_auth, load_db, open_db, save_auth, save_db, save_db_pending};
use crate::invoice::{available_for_sale, item_code, last_price_for, stock, InvSession, InvoiceView};
use crate::treasury::{
    delete_tx, ep_options, ep_parse, save_add, save_transfer, save_voucher, statement, tx_detail,
    voucher_detail, voucher_options, EpOption, StmtRow, TxDto, VoucherDto, VoucherOptions,
};
use crate::lists::{self, kind_from_str};
use crate::model::*;
use crate::paths::db_path;

// ملف نسخة بداية الجلسة جوه مجلد قاعدة البيانات (بيتشال مع نهاية الجلسة)
const SESSION_SNAPSHOT: &str = "session-start.db";
// نسخة ذاكرة الاستيراد وقت الدخول: الترجيع لازم يرجّعها كمان،
// وإلا الأيام اللي اتستوردت في الجلسة تفضل متعلّمة «مستوردة».
const SESSION_MATCHING: &str = "session-start-matching.db";
use crate::settings::{load_settings, NameAccount, NameItem, NamePerson, NamesFile, Settings};

pub struct Store {
    pub db: Db,
    pub settings: Settings,
    // آخر استيراد من matching: بيتقري من قاعدة ذاكرته (baseet_matching.db) جوه مجلد database
    pub matching: Option<crate::settings::MatchingImport>,
    pub sess: InvSession,
    // ستاك التراجع العام (في الذاكرة، ٢٠ خطوة)
    pub undo: crate::undo::UndoStack,
    // التهيئة مسموحة بس بعد تصدير الأسماء وقاعدة البيانات (زي الواجهة القديمة)
    pub reset_names_done: bool,
    pub reset_db_done: bool,
    conn: rusqlite::Connection,
    // آخر يوم اتعملت فيه النسخة اليومية (عشان مايتعملش أكتر من نسخة في اليوم)
    backup_day: std::cell::RefCell<Option<String>>,
    // آخر خطأ في النسخة التلقائية — بيتعرض للمستخدم بدل ما يفشل في السكوت
    backup_error: std::cell::RefCell<Option<String>>,
    // اليوم اللي فشلت فيه النسخة: مش بنحاول تاني نفس اليوم (محاولة واحدة في اليوم)
    backup_failed_day: std::cell::RefCell<Option<String>>,
    // نسخة قاعدة البيانات وقت تسجيل الدخول (بداية الجلسة) — «لا» في نافذة الإغلاق بترجّعها
    session_snapshot: Option<std::path::PathBuf>,
    session_matching: Option<std::path::PathBuf>,
    // حصل أي حفظ في الجلسة دي؟ (حتى لو الفواتير اتحفظت)
    session_work: std::cell::Cell<bool>,
}

// حالة كلمات المرور عند فتح البرنامج
#[derive(Serialize, Clone)]
pub struct AuthStateDto {
    // اتعيّنت علامة كلمة المرور
    pub admin_set: bool,
    pub viewer_set: bool,
    // البصمة موجودة وسليمة الشكل
    pub admin_ready: bool,
    pub viewer_ready: bool,
    // كلمة مرور المدير اتشالت بقرار منه (البرنامج يفتح على طول)
    pub admin_off: bool,
    // فيه بيانات محفوظة (عشان «مفيش كلمة مرور + فيه بيانات» = البرنامج يقفل)
    pub has_data: bool,
}

// حالة النسخ الاحتياطي للعرض في الإعدادات
#[derive(Serialize, Clone)]
pub struct BackupStatus {
    pub dir: String,
    pub last: String,
    pub today_done: bool,
    pub count: usize,
    pub error: String,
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
    // الحساب اللي المستخدم علّم عليه (فاضي = مفيش تعليم)
    pub main_account: Option<u32>,
    // الحساب الرئيسي اللي البرنامج بيستخدمه فعلًا (المعلّم عليه أو fallback بالاسم)
    pub main_account_effective: Option<u32>,
    // رسالة تظهر للمستخدم بعد العملية (فاضية = مفيش حاجة تقال)
    pub notice: String,
}

// رسالة نقل الحركات للفرع الجديد (فصحى، زي باقي رسايل البرنامج)
pub fn moved_notice(m: &crate::lists::SubMove, sub_name: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    if m.entries > 0 {
        let what = match m.entries {
            1 => "حركة واحدة".to_string(),
            2 => "حركتين".to_string(),
            3..=10 => format!("{} حركات", m.entries),
            _ => format!("{} حركة", m.entries),
        };
        parts.push(format!(
            "تم نقل {} من الحساب الرئيسي إلى الحساب الفرعي «{}»",
            what, sub_name
        ));
    }
    if m.opening {
        parts.push(format!(
            "ونُقل الرصيد الافتتاحي إلى الحساب الفرعي «{}»",
            sub_name
        ));
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!("{}.", parts.join("، "))
    }
}

// اسم الحركة بالعربي حسب نوع القائمة
fn kind_ar(kind: &str) -> &'static str {
    match kind {
        "items" => "صنف",
        "accounts" => "حساب",
        "treasuries" => "خزينة",
        _ => "شخص",
    }
}

// اسم العنصر في القائمة بالموقع (بنستخدمه في اسم حركة التراجع قبل الحذف)
fn name_at(db: &Db, kind: &str, index: i32) -> String {
    if index < 0 {
        return String::new();
    }
    let i = index as usize;
    match kind {
        "items" => db.items.get(i).map(|x| x.name.clone()),
        "accounts" => db.accounts.get(i).map(|x| x.name.clone()),
        "treasuries" => db.treasuries.get(i).map(|x| x.name.clone()),
        _ => db.persons.get(i).map(|x| x.name.clone()),
    }
    .unwrap_or_default()
}

fn inv_kind_ar(kind: u8) -> &'static str {
    if kind == 1 {
        "فاتورة بيع"
    } else {
        "فاتورة شراء"
    }
}

impl Store {
    // بناخد صورة من البيانات قبل الحركة، وبنسمّيها باسمها لما تنجح.
    // لو الحركة فشلت بنشيل الصورة عشان ما يبقاش فيه تراجع لحركة ما حصلتش.
    fn undoable<T>(
        &mut self,
        label: String,
        f: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        self.undo.push(&self.db, &self.matching);
        match f(self) {
            Ok(v) => {
                self.undo.name_last(label);
                Ok(v)
            }
            Err(e) => {
                self.undo.drop_last();
                Err(e)
            }
        }
    }

    // حالة زر التراجع: ينفع ولا لأ، واسم الحركة اللي هترجع
    pub fn undo_state(&self) -> crate::undo::UndoState {
        self.undo.state()
    }

    // التراجع عن آخر حركة محفوظة
    pub fn undo_run(&mut self) -> Result<crate::undo::UndoDone, String> {
        let Some((label, db, mi)) = self.undo.pop() else {
            let st = self.undo.state();
            return Ok(crate::undo::UndoDone {
                undone: String::new(),
                can: st.can,
                label: st.label,
            });
        };
        // الفاتورة اللي على الشاشة قبل التراجع — بنرجّع المستخدم عليها بعدين
        let cur = self.sess.view(&self.db);
        let cur_no = cur.no;
        self.db = db;
        // تتبّع استيراد matching بيرجع مع البيانات: من غيره الأيام تفضل معلّمة «مستوردة»
        // فإعادة فتح نفس الملف بعد التراجع مش هتلاقي صفوف جديدة.
        self.matching = mi;
        // الجلسة بتبدأ من جديد لأن أماكن الفواتير اتغيّرت
        let date = self.sess.session_date.clone();
        self.sess = InvSession::open(&mut self.db, &date);
        // التراجع ما يزوّدش المستخدم لمكان تاني: نرجّعه لنفس الفاتورة اللي كان عليها
        if cur_no > 0 {
            let _ = self.sess.seek_no(&mut self.db, cur_no);
        }
        self.persist()?;
        // ذاكرة الاستيراد على القرص لازم ترجع كمان، عشان لو البرنامج اتقفل وفتح بعد التراجع
        self.save_matching()?;
        let st = self.undo.state();
        Ok(crate::undo::UndoDone {
            undone: label,
            can: st.can,
            label: st.label,
        })
    }

    /// يفتح قاعدة البيانات في مجلد البرنامج. لو مش قادرة تفتح أو تتكتب، بيرجع رسالة واضحة.
    // قفل نضيف عند الخروج (زرار X أو قفل النافذة أو أي خروج): تفريغ الـWAL
    // ومسح ملفات -wal و -shm. مش بيرجع خطأ ومبيوقفش الخروج لو حصلت مشكلة.
    pub fn close_db(&mut self) {
        crate::db::close_clean(&self.conn);
    }

    pub fn open() -> Result<Self, String> {
        let path = db_path();
        // المجلد لازم يكون موجود (لو اتمسح والبرنامج مقفول، أو أول تشغيل)
        if let Some(d) = path.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let db_str = path.to_string_lossy().to_string();
        let conn = open_db(&db_str).map_err(|e| {
            format!(
                "تعذّر فتح قاعدة البيانات:\n{}\n\n{}\n\nتأكد من وجود المجلد ومن أن الملف غير مفتوح في برنامج آخر، ومن أن لك صلاحية كتابة فيه.",
                path.display(),
                e
            )
        })?;
        // قاعدة بيانات جديدة ومعزولة: مش بنقرا ولا بنستورد أي ملف من نسخة قديمة.
        // لو الملف الجديد مش موجود، بنبدأ بقاعدة فاضية (الحسابات الافتراضية بس).
        // قراءة فاشلة هنا معناها دفتر فاضي في الذاكرة، وأول حفظ بيمسح اللي على القرص.
        // عشان كده الفشل بيوقف الفتح برسالة، مش بيعدّي بصمت.
        let has_data = db_has_data(&conn).map_err(|e| {
            format!("تعذّر قراءة قاعدة البيانات في:\n{}\n\n{}", path.display(), e)
        })?;
        let mut db: Db = if has_data {
            load_db(&conn).map_err(|e| {
                format!(
                    "تعذّرت قراءة بيانات قاعدة البيانات في:\n{}\n\n{}\n\nالملف لم يتغيّر. خُذ نسخة منه قبل أي محاولة إصلاح.",
                    path.display(),
                    e
                )
            })?
        } else {
            Db::default()
        };
        db.migrate();
        let matching = crate::matching_db::load_file(&crate::paths::matching_db_path())?;
        let settings = load_settings();
        // أول تشغيل: نكتب الملف بالقيم الافتراضية عشان يبقى موجود
        if !crate::paths::settings_path().exists() {
            let _ = crate::settings::save_settings_file(&settings);
        }
        // فتح جلسة الفواتير: بتضمن وجود مسودة شراء ومسودة بيع وظبط الافتراضيات
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        let sess = InvSession::open(&mut db, &today);
        save_db(&conn, &db)
            .map_err(|e| format!("تعذّر حفظ قاعدة البيانات في:\n{}\n\n{}", path.display(), e))?;
        let store = Store {
            db,
            settings,
            matching,
            sess,
            undo: crate::undo::UndoStack::new(),
            reset_names_done: false,
            reset_db_done: false,
            conn,
            backup_day: std::cell::RefCell::new(None),
            backup_error: std::cell::RefCell::new(None),
            backup_failed_day: std::cell::RefCell::new(None),
            session_snapshot: None,
            session_matching: None,
            session_work: std::cell::Cell::new(false),
        };
        // أول ما البرنامج يفتح: نسخة اليوم (لو لسه مفيش نسخة النهارده)
        store.auto_backup();
        Ok(store)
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
        Ok(())
    }

    // تصدير من زرار الإعدادات بس: هو اللي بيعتبر «تم التصدير» قبل التهيئة.
    // نسخة الجلسة ونسخة الأمان قبل الاستيراد بيستخدموا db_export العادي،
    // عشان ما يفتحوش شرط «صدّر قبل التهيئة» من غير ما المستخدم يصدّر حاجة.
    pub fn db_export_for_reset(&mut self, path: &std::path::Path) -> Result<(), String> {
        self.db_export(path)?;
        self.reset_db_done = true;
        Ok(())
    }

    // استبدال كل البيانات ببيانات ملف تاني (استيراد من قاعدة بيانات).
    // الترتيب: فحص الملف ← نسخة أمان من الحالية ← الاستبدال ← ذاكرة استيراد matching.
    pub fn db_import(&mut self, path: &std::path::Path) -> Result<String, String> {
        let src = rusqlite::Connection::open_with_flags(
            path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .map_err(|e| format!("تعذّر فتح الملف: {}", e))?;
        if !db_has_data(&src).unwrap_or(false) {
            return Err("الملف ليس قاعدة بيانات المحاسبة (أو فارغ)".into());
        }
        let mut db = load_db(&src).map_err(|e| format!("تعذّر قراءة الملف: {}", e))?;
        db.migrate();
        drop(src);

        // نسخة أمان من القاعدة الحالية قبل ما نستبدلها. لو فشلت، الاستيراد بيقف:
        // استبدال الدفتر من غير نسخة رجوع خطر أكبر من إن العملية تتأجل.
        let safety = self.safety_copy_before_import()?;

        self.db = db;
        // قايمة التراجع بتاعة البيانات القديمة: لو فضلت، أول «تراجع» بعد الاستيراد
        // بيرجّع القاعدة اللي كانت قبل الاستيراد ويمسح اللي اتنقل.
        self.undo.clear();
        // جلسة الفواتير من الأول: مسودة شراء ومسودة بيع وظبط الافتراضيات
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        self.sess = InvSession::open(&mut self.db, &today);
        self.persist()?;

        // ذاكرة استيراد matching بتاعة الملف اللي اتاختار: بتتنسخ جنب القاعدة الجديدة
        let memory = self.adopt_matching_memory(path);

        let mut msg = String::from("تم الاستيراد");
        if memory.is_some() {
            msg.push_str("، وذاكرة الاستيراد من ملف الحسابات الخارجي اتنسخت معاه");
        }
        msg.push_str(&format!("، ونسخة أمان قبل الاستيراد: {}", safety));
        Ok(msg)
    }

    // نسخة من القاعدة الحالية جوه مجلد النسخ باسم before-import-<التاريخ>_<الوقت>.
    // بترجع اسم الملف بس (سطر الحالة قصير)، وأي فشل مش بيمنع الاستيراد.
    fn safety_copy_before_import(&mut self) -> Result<String, String> {
        let dir = crate::paths::backup_dir();
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("تعذّر تجهيز مجلد النسخ الاحتياطية:\n{}\n\n{}", dir.display(), e))?;
        // الاسم فريد بالثانية، ولو حصل استيرادين في نفس الثانية بنزيد رقم
        // عشان نسخة أمان ما تتكتبش فوق اللي قبلها
        let stamp = chrono::Local::now().format("%Y-%m-%d_%H%M%S").to_string();
        let path = crate::backup::unique_safety_path(&dir, "before-import", &stamp);
        self.db_export(&path)
            .map_err(|e| format!("تعذّر عمل نسخة أمان قبل الاستيراد:\n\n{}", e))?;
        Ok(path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())
    }

    // ذاكرة matching اللي جنب الملف المختار: بالاسم الحالي، أو أي ملف آخره _matching.db.
    // بعد النسخ بنعيد تحميلها، وإلا شاشة الاستيراد هتفضل شايفة كل الأيام جديدة لحد ما البرنامج يتقفل ويفتح.
    fn adopt_matching_memory(&mut self, picked: &std::path::Path) -> Option<std::path::PathBuf> {
        let dir = picked.parent()?;
        let target = crate::paths::matching_db_path();
        let mut found = Some(dir.join(crate::paths::MATCHING_DB_FILE)).filter(|p| p.is_file());
        if found.is_none() {
            found = std::fs::read_dir(dir).ok().and_then(|it| {
                it.flatten().map(|e| e.path()).find(|p| {
                    p.is_file()
                        && p.file_name()
                            .map(|n| n.to_string_lossy().ends_with("_matching.db"))
                            .unwrap_or(false)
                })
            });
        }
        let src = found?;
        if std::fs::canonicalize(&src).ok() == std::fs::canonicalize(&target).ok() {
            return None;
        }
        if std::fs::copy(&src, &target).is_err() {
            return None;
        }
        if let Ok(mi) = crate::matching_db::load_file(&target) {
            self.matching = mi;
            return Some(src);
        }
        None
    }

    // ====================== جلسة العمل (من الدخول للإغلاق) ======================
    // بناخد نسخة من القاعدة أول ما يدخل، عشان «لا» في نافذة الإغلاق ترجّع كل اللي اتعمل في الجلسة.
    pub fn begin_session(&mut self) -> Result<(), String> {
        self.end_session();
        let dir = crate::paths::db_paths().dir.clone();
        let path = dir.join(SESSION_SNAPSHOT);
        let _ = std::fs::remove_file(&path);
        self.db_export(&path)?;
        self.session_snapshot = Some(path);
        // ذاكرة الاستيراد كمان: ملفها جنب القاعدة، وبناخد منها نسخة وقت الدخول
        let mpath = dir.join(SESSION_MATCHING);
        let _ = std::fs::remove_file(&mpath);
        let live = crate::paths::matching_db_path();
        self.session_matching = if live.is_file() {
            std::fs::copy(&live, &mpath).ok().map(|_| mpath)
        } else {
            None
        };
        self.session_work.set(false);
        Ok(())
    }

    // (فيه شغل في الجلسة؟، فيه تعديلات معلقة على القرص؟)
    pub fn session_state(&self) -> (bool, bool) {
        (self.session_work.get(), !self.sess.pending_write().is_empty())
    }

    // ترجيع القاعدة لحالتها وقت الدخول (db_import بيعمل نسخة أمان قبل الاستبدال)
    pub fn rollback_session(&mut self) -> Result<(), String> {
        let Some(snap) = self.session_snapshot.clone() else {
            return Err("مفيش نسخة بداية جلسة".into());
        };
        if !snap.is_file() {
            return Err("نسخة بداية الجلسة مش موجودة".into());
        }
        self.db_import(&snap)?;
        // ذاكرة الاستيراد ترجع زي ما كانت وقت الدخول (وإلا أيام الجلسة تفضل «مستوردة»)
        let target = crate::paths::matching_db_path();
        match self.session_matching.clone() {
            Some(m) if m.is_file() => {
                std::fs::copy(&m, &target)
                    .map_err(|e| format!("تعذّر إرجاع ذاكرة الاستيراد: {}", e))?;
                self.matching = crate::matching_db::load_file(&target)?;
            }
            _ => {
                // مكانت في ذاكرة استيراد وقت الدخول: بنشيل اللي اتعمل في الجلسة
                let _ = crate::matching_db::clear_file(&target);
                self.matching = Default::default();
            }
        }
        self.session_work.set(false);
        Ok(())
    }

    pub fn end_session(&mut self) {
        if let Some(p) = self.session_snapshot.take() {
            let _ = std::fs::remove_file(p);
        }
        if let Some(p) = self.session_matching.take() {
            let _ = std::fs::remove_file(p);
        }
        self.session_work.set(false);
    }

    pub fn persist(&self) -> Result<(), String> {
        // أي حفظ بعد بداية الجلسة = فيه شغل في الجلسة (حتى لو الفواتير اتحفظت)
        if self.session_snapshot.is_some() {
            self.session_work.set(true);
        }
        // تعديلات شاشة الفاتورة بتفضل معلقة: بنكتب نسخة القرص لحد ما المستخدم يدوس «حفظ الفاتورة»
        let pending = self.sess.pending_write();
        save_db_pending(&self.conn, &self.db, &pending)
            .map_err(|e| format!("تعذّر حفظ البيانات: {} — آخر تعديل لم يُحفظ على القرص بعد", e))?;
        // لو البرنامج فاضل مفتوح بعد نص الليل: أول حفظ بعد كده بيعمل نسخة اليوم الجديد
        self.auto_backup();
        Ok(())
    }

    // ====================== النسخ الاحتياطي اليومي ======================

    // نسخة يومية واحدة في اليوم، من غير ما توقف الحفظ لو فشلت
    fn auto_backup(&self) {
        let day = crate::backup::today();
        if self.backup_day.borrow().as_deref() == Some(day.as_str()) {
            return;
        }
        // محاولة واحدة في اليوم: لو فشلت قبل كده النهارده، منعيدهاش مع كل حفظ
        if self.backup_failed_day.borrow().as_deref() == Some(day.as_str()) {
            return;
        }
        match crate::backup::daily(&self.conn, &crate::backup::dir(), &day) {
            Ok(_) => {
                *self.backup_day.borrow_mut() = Some(day);
                *self.backup_error.borrow_mut() = None;
            }
            Err(e) => {
                *self.backup_failed_day.borrow_mut() = Some(day);
                *self.backup_error.borrow_mut() = Some(e);
            }
        }
    }

    pub fn backup_status(&self) -> BackupStatus {
        let dir = crate::backup::dir();
        let files = crate::backup::list(&dir);
        let today = crate::backup::today();
        // «آخر نسخة» = آخر نسخة يومية، ولو مفيش نعرض أحدث ملف في المجلد
        let last = crate::backup::last_daily(&dir)
            .map(|b| b.label)
            .or_else(|| files.first().map(|b| b.label.clone()))
            .unwrap_or_default();
        BackupStatus {
            dir: dir.to_string_lossy().to_string(),
            last,
            today_done: self.backup_day.borrow().as_deref() == Some(today.as_str())
                || crate::backup::last_daily(&dir).map(|b| b.day == today).unwrap_or(false),
            count: files.len(),
            error: self.backup_error.borrow().clone().unwrap_or_default(),
        }
    }

    pub fn save_settings(&self) -> Result<(), String> {
        crate::settings::save_settings_file(&self.settings)
    }

    // ذاكرة الاستيراد: ملفها المستقل جنب قاعدة البيانات (مش ملف الإعدادات).
    // فاضي = مفيش استيراد مسجّل، وبنشيل الصف عشان القراءة الجاية ترجّع فاضي كمان.
    fn save_matching(&self) -> Result<(), String> {
        let path = crate::paths::matching_db_path();
        match &self.matching {
            Some(mi) => crate::matching_db::save_file(&path, mi),
            None => crate::matching_db::clear_file(&path),
        }
    }

    // ====================== كلمات مرور الحسابين ======================

    // فيه بيانات محفوظة في قاعدة البيانات؟ (بتفرق في حالة «مفيش كلمة مرور»)
    // مش بنسأل جدول meta: البرنامج بيكتبه أول ما يفتح حتى لو فاضي، فمش دليل على بيانات.
    pub fn has_data(&self) -> bool {
        !self.db.items.is_empty()
            || !self.db.accounts.is_empty()
            || !self.db.treasuries.is_empty()
            || !self.db.persons.is_empty()
            || !self.db.invoices.is_empty()
            || !self.db.transactions.is_empty()
            || !self.db.person_tx.is_empty()
    }

    // الحالة بتتقرا من قاعدة البيانات كل مرة (مش من الذاكرة): أداة ريسيت خارجية
    // بتكتب في نفس الجدول، فأول ما تكتب كلمة مرور جديدة الدخول بيها يشتغل.
    pub fn auth_state(&self) -> AuthStateDto {
        let a = match load_auth(&self.conn) {
            Ok(a) => a,
            // مقدرناش نقرا الجدول: بنقول للواجهة «فيه كلمة مرور بس مش جاهزة»،
            // فيقفل البرنامج بدل ما يفتح مكشوف
            Err(_) => crate::settings::Auth {
                admin_set: true,
                ..Default::default()
            },
        };
        AuthStateDto {
            admin_set: a.admin_set,
            viewer_set: a.viewer_set,
            admin_ready: !a.admin_hash.is_empty(),
            viewer_ready: !a.viewer_hash.is_empty(),
            admin_off: a.admin_off,
            has_data: self.has_data(),
        }
    }

    // أول تشغيل: تعيين كلمة مرور المدير (مرة واحدة بس)
    pub fn auth_setup(&mut self, password: &str) -> Result<(), String> {
        let mut a = self.auth_now()?;
        if a.admin_set {
            return Err("كلمة مرور المدير متعيّنة بالفعل".to_string());
        }
        if password.trim().is_empty() {
            return Err("اكتب كلمة المرور".to_string());
        }
        crate::auth::check_password(password)?;
        a.admin_hash = crate::auth::hash_password(password);
        a.admin_set = true;
        a.admin_off = false;
        self.write_auth(&a)
    }

    // الدخول: "admin" أو "viewer"
    pub fn auth_login(&self, account: &str, password: &str) -> Result<(), String> {
        let a = self.auth_now()?;
        // حساب العرض من غير كلمة مرور: بيدخل على طول، للقراءة بس. أول ما تتعيّن
        // له كلمة مرور من الإعدادات، بيرجع يطلبها زي المدير.
        if account == "viewer" && !a.viewer_set {
            return Ok(());
        }
        // المدير اللي كلمة مروره اتشالت من الإعدادات: بيدخل من غير كلمة مرور
        if account != "viewer" && a.admin_off && a.admin_hash.is_empty() {
            return Ok(());
        }
        let (set, hash) = if account == "viewer" {
            (a.viewer_set, &a.viewer_hash)
        } else {
            (a.admin_set, &a.admin_hash)
        };
        if !set || hash.is_empty() {
            return Err("الحساب ده لسه مفيش له كلمة مرور".to_string());
        }
        if !crate::auth::verify_password(hash, password) {
            return Err("كلمة المرور غير صحيحة".to_string());
        }
        Ok(())
    }

    // تغيير كلمة المرور من الإعدادات. المدير هو اللي بيدخل الإعدادات وهو اللي
    // بيعيّن كلمة مرور العرض كمان، فـ«كلمة المرور الحالية» معناها كلمة مرور المدير.
    //
    // «كلمة المرور الحالية» مطلوبة بس لو الحساب اللي بنغيّره عليه كلمة مرور بالفعل.
    // وكلمة مرور جديدة فاضية معناها: الحساب من غير كلمة مرور (بيدخل على طول).
    pub fn auth_set_password(
        &mut self,
        account: &str,
        current: &str,
        password: &str,
        is_admin: bool,
    ) -> Result<(), String> {
        let mut a = self.auth_now()?;
        let is_viewer = account == "viewer";
        let has_pw = if is_viewer {
            a.viewer_set && !a.viewer_hash.is_empty()
        } else {
            a.admin_set && !a.admin_hash.is_empty()
        };
        if has_pw && (a.admin_hash.is_empty() || !crate::auth::verify_password(&a.admin_hash, current))
        {
            return Err("كلمة المرور الحالية غير صحيحة".to_string());
        }
        // مفيش كلمة مرور للمدير أصلًا: مفيش حاجة نتحقق بيها، فالتغيير لازم يكون
        // من جوه جلسة المدير. من غير الشرط ده أي حد على شاشة الدخول يقدر يعيّن كلمة مرور.
        if a.admin_hash.is_empty() && !is_admin {
            return Err(crate::auth::DENIED_NO_LOGIN.to_string());
        }
        if password.is_empty() {
            if is_viewer {
                a.viewer_hash.clear();
                a.viewer_set = false;
            } else {
                a.admin_hash.clear();
                a.admin_set = true;
                a.admin_off = true;
            }
            return self.write_auth(&a);
        }
        crate::auth::check_password(password)?;
        let h = crate::auth::hash_password(password);
        if is_viewer {
            a.viewer_hash = h;
            a.viewer_set = true;
        } else {
            a.admin_hash = h;
            a.admin_set = true;
            a.admin_off = false;
        }
        self.write_auth(&a)
    }

    // الحسابين من قاعدة البيانات (رسالة الخطأ واضحة للمستخدم)
    fn auth_now(&self) -> Result<crate::settings::Auth, String> {
        load_auth(&self.conn)
            .map_err(|e| format!("تعذّر قراءة كلمات المرور من قاعدة البيانات: {}", e))
    }

    // كتابة الحسابين في قاعدة البيانات
    fn write_auth(&self, a: &crate::settings::Auth) -> Result<(), String> {
        save_auth(&self.conn, a)
            .map_err(|e| format!("تعذّر حفظ كلمة المرور في قاعدة البيانات: {}", e))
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
            main_account: self.db.main_account,
            main_account_effective: crate::invoice::default_account(&self.db),
            notice: String::new(),
        }
    }

    // تعليم حساب كـ«الحساب الرئيسي» (0 = إلغاء التعليم).
    // الاستيراد من matching والفواتير الجديدة بتمشي على الحساب المعلّم عليه.
    pub fn set_main_account(&mut self, account: u32) -> Result<ListsDto, String> {
        if account != 0 && !self.db.accounts.iter().any(|a| a.id == account) {
            return Err("الحساب غير موجود".to_string());
        }
        self.undoable("تغيير الحساب الرئيسي".to_string(), |s| {
            s.db.main_account = if account == 0 { None } else { Some(account) };
            s.persist()?;
            Ok(s.lists())
        })
    }

    // ====================== التبويب الأول ======================

    pub fn add(&mut self, kind: &str, name: &str) -> Result<ListsDto, String> {
        let k = kind_from_str(kind)?;
        let label = format!("إضافة {}: {}", kind_ar(kind), name.trim());
        self.undoable(label, |s| {
            match k {
                lists::KIND_ITEMS => {
                    lists::add_named(&mut s.db.items, name, &mut s.db.next_item_id)?
                }
                lists::KIND_ACCOUNTS => {
                    lists::add_named(&mut s.db.accounts, name, &mut s.db.next_account_id)?
                }
                lists::KIND_TREASURIES => {
                    lists::add_named(&mut s.db.treasuries, name, &mut s.db.next_treasury_id)?
                }
                _ => lists::add_person(&mut s.db.persons, name)?,
            }
            s.persist()?;
            Ok(s.lists())
        })
    }

    pub fn rename(&mut self, kind: &str, index: i32, name: &str) -> Result<ListsDto, String> {
        let k = kind_from_str(kind)?;
        let old = name_at(&self.db, kind, index);
        let label = format!("تعديل {}: {} ← {}", kind_ar(kind), old, name.trim());
        self.undoable(label, |s| {
            lists::rename_in_list(&mut s.db, k, index, name)?;
            s.persist()?;
            Ok(s.lists())
        })
    }

    pub fn reorder(&mut self, kind: &str, from: i32, to: i32) -> Result<ListsDto, String> {
        let k = kind_from_str(kind)?;
        let label = format!("ترتيب {}", kind_ar(kind));
        self.undoable(label, |s| {
            lists::reorder_in_list(&mut s.db, k, from, to)?;
            s.persist()?;
            Ok(s.lists())
        })
    }

    pub fn delete(&mut self, kind: &str, index: i32) -> Result<ListsDto, String> {
        let k = kind_from_str(kind)?;
        let old = name_at(&self.db, kind, index);
        let label = format!("حذف {}: {}", kind_ar(kind), old);
        self.undoable(label, |s| {
            lists::delete_from_list(&mut s.db, k, index)?;
            s.persist()?;
            Ok(s.lists())
        })
    }

    pub fn set_item(&mut self, id: u32, name: &str, service: bool) -> Result<ListsDto, String> {
        let label = format!("تعديل صنف: {}", name.trim());
        self.undoable(label, |s| {
            lists::save_item(&mut s.db, id, name, service)?;
            s.persist()?;
            Ok(s.lists())
        })
    }

    pub fn set_person(
        &mut self,
        id: u32,
        name: &str,
        supplier: bool,
        customer: bool,
        employee: bool,
    ) -> Result<ListsDto, String> {
        let label = format!("تعديل شخص: {}", name.trim());
        self.undoable(label, |s| {
            lists::save_person(&mut s.db, id, name, supplier, customer, employee)?;
            s.persist()?;
            Ok(s.lists())
        })
    }

    pub fn add_sub(
        &mut self,
        account_index: usize,
        name: &str,
        person: Option<u32>,
    ) -> Result<ListsDto, String> {
        let label = format!("إضافة حساب فرعي: {}", name.trim());
        let (mut dto, moved) = self.undoable(label, |s| {
            let moved = lists::add_sub(&mut s.db, account_index, name, person)?;
            s.persist()?;
            Ok((s.lists(), moved))
        })?;
        dto.notice = moved_notice(&moved, name.trim());
        Ok(dto)
    }

    pub fn set_sub_person(
        &mut self,
        account_index: usize,
        sub: i32,
        person: Option<u32>,
    ) -> Result<ListsDto, String> {
        self.undoable("ربط حساب فرعي بشخص".to_string(), |s| {
            lists::set_sub_person(&mut s.db, account_index, sub, person)?;
            s.persist()?;
            Ok(s.lists())
        })
    }

    pub fn rename_sub(
        &mut self,
        account_index: usize,
        sub_index: i32,
        name: &str,
    ) -> Result<ListsDto, String> {
        let label = format!("تعديل حساب فرعي: {}", name.trim());
        self.undoable(label, |s| {
            lists::rename_sub(&mut s.db, account_index, sub_index, name)?;
            s.persist()?;
            Ok(s.lists())
        })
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
        let label = format!("رصيد افتتاحي لحساب فرعي: {}", text.trim());
        self.undoable(label, |s| {
            crate::accounts::set_opening(&mut s.db, acc_id, sub_id, &text)?;
            s.persist()?;
            Ok(s.lists())
        })
    }

    pub fn reorder_sub(
        &mut self,
        account_index: usize,
        from: i32,
        to: i32,
    ) -> Result<ListsDto, String> {
        self.undoable("ترتيب الحسابات الفرعية".to_string(), |s| {
            lists::reorder_sub(&mut s.db, account_index, from, to)?;
            s.persist()?;
            Ok(s.lists())
        })
    }

    pub fn delete_sub(&mut self, account_index: usize, sub_index: i32) -> Result<ListsDto, String> {
        let name = if sub_index < 0 {
            String::new()
        } else {
            self.db
                .accounts
                .get(account_index)
                .and_then(|a| a.subs.get(sub_index as usize))
                .map(|x| x.name.clone())
                .unwrap_or_default()
        };
        let label = format!("حذف حساب فرعي: {}", name);
        self.undoable(label, |s| {
            lists::delete_sub(&mut s.db, account_index, sub_index)?;
            s.persist()?;
            Ok(s.lists())
        })
    }


    // استيراد الأسماء (المنطق في crate::settings::import_names)
    pub fn import_names(&mut self, file: &NamesFile) -> Result<String, String> {
        self.undoable("استيراد الأسماء".to_string(), |s| {
            let msg = crate::settings::import_names(&mut s.db, file)?;
            s.persist()?;
            Ok(msg)
        })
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
        self.undo.clear(); // مفيش رجوع لبيانات اتمسحت بالتهيئة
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

    // kind: نوع الفاتورة اللي بتتكتب دلوقتي (0 شراء، 1 بيع) عشان السعر ييجي من نفس النوع
    pub fn item_info(&self, item: u32, kind: u8) -> Option<ItemInfoDto> {
        let it = self.db.items.iter().find(|i| i.id == item)?;
        let last = last_price_for(&self.db, item, kind);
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

    // اسم حركة على سطور الفاتورة: «حذف صنف من فاتورة شراء رقم 12»
    // السطور بتتعدل في الجلسة مش في قاعدة البيانات، فمن غير كده زر التراجع فوق
    // ما كانش شايف أي حركة على السطور (كان بيفضل معطّل أو بيرجّع حركة قديمة).
    fn line_label(&self, what: &str) -> String {
        let v = self.sess.view(&self.db);
        if v.no > 0 {
            format!("{} {} رقم {}", what, inv_kind_ar(v.kind), v.no)
        } else {
            format!("{} {} (مسودة)", what, inv_kind_ar(v.kind))
        }
    }

    pub fn inv_add_line(&mut self, item: u32, qty: String, price: String) -> Result<InvoiceView, String> {
        let label = self.line_label("إضافة صنف إلى");
        self.undoable(label, move |s| {
            s.sess.add_line(&mut s.db, item, &qty, &price)?;
            s.persist()?;
            Ok(s.sess.view(&s.db))
        })
    }

    pub fn inv_edit_line(&mut self, row: usize, qty: String, price: String) -> Result<InvoiceView, String> {
        let label = self.line_label("تعديل صنف في");
        self.undoable(label, move |s| {
            s.sess.apply_edit(&mut s.db, row, &qty, &price)?;
            s.persist()?;
            Ok(s.sess.view(&s.db))
        })
    }

    pub fn inv_delete_line(&mut self, row: usize) -> Result<InvoiceView, String> {
        let label = self.line_label("حذف صنف من");
        self.undoable(label, move |s| {
            s.sess.delete_line(&mut s.db, row)?;
            s.persist()?;
            Ok(s.sess.view(&s.db))
        })
    }

    pub fn inv_undo(&mut self) -> Result<InvoiceView, String> {
        self.sess.undo(&mut self.db)?;
        self.persist()?;
        Ok(self.sess.view(&self.db))
    }

    // حفظ الفاتورة: كل حاجة في طلب واحد (ترويسة + سطور)، وبعدها حفظ واحد على القرص
    pub fn inv_save(&mut self, p: crate::invoice::InvoiceSave) -> Result<InvoiceView, String> {
        // الاسم بيتاخد من الفاتورة اللي بتتحفظ قبل ما الشاشة تفتح المسودة اللي بعدها
        let v0 = self.sess.view(&self.db);
        let label = format!("حفظ {} رقم {}", inv_kind_ar(v0.kind), v0.no);
        self.undo.push(&self.db, &self.matching);
        // الحفظ المرفوض ما بيسيبش الفاتورة معدّلة في الذاكرة: قبل كده أي حفظ بعد
        // كده (إضافة صنف مثلًا) كان بيكتبها على القرص وهي ناقصة الحساب.
        // وبنرجّع مكان الفاتورة الأصلي بالظبط: الحفظ بينقل cur لمسودة جديدة،
        // فلو الكتابة على القرص نفسها فشلت كنا بنكتب الفاتورة فوق المسودة.
        let cur_before = self.sess.cur;
        let len_before = self.db.invoices.len();
        let before = self.db.invoices.get(cur_before).cloned();
        let saved = self
            .sess
            .apply_save_payload(&mut self.db, &p)
            .and_then(|_| self.sess.save(&mut self.db))
            .and_then(|_| self.persist());
        if let Err(e) = saved {
            self.undo.drop_last();
            self.restore_after_failed_save(cur_before, len_before, before);
            return Err(e);
        }
        let v = self.sess.view(&self.db);
        self.undo.name_last(label);
        Ok(v)
    }

    // فشل الحفظ (فحص مرفوض أو كتابة على القرص فشلت): الفاتورة ترجع زي ما كانت في
    // مكانها الأصلي بالظبط، والمسودة اللي الحفظ ضافها بتتشال، والمؤشر يرجع للفاتورة.
    // من غير كده الفاتورة كانت بتفضل «محفوظة» في الذاكرة ومسودة تانية بنفس الرقم.
    pub fn restore_after_failed_save(&mut self, cur: usize, len_before: usize, before: Option<crate::model::Invoice>) {
        if self.db.invoices.len() > len_before {
            self.db.invoices.truncate(len_before);
        }
        if let (Some(b), Some(slot)) = (before, self.db.invoices.get_mut(cur)) {
            *slot = b;
        }
        self.sess.cur = cur;
    }

    pub fn inv_delete(&mut self) -> Result<InvoiceView, String> {
        let v0 = self.sess.view(&self.db);
        let label = format!("حذف {} رقم {}", inv_kind_ar(v0.kind), v0.no);
        self.undoable(label, |s| {
            s.sess.delete_invoice(&mut s.db)?;
            s.persist()?;
            Ok(s.sess.view(&s.db))
        })
    }

    pub fn inv_go(&mut self, dir: i32) -> Result<InvoiceView, String> {
        self.sess.go(&mut self.db, dir);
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
        self.sess.discard(&mut self.db); // تعديلات مش محفوظة بترجع زي ما كانت
        self.sess.kind = kind;
        self.sess.cur = pos;
        Ok(self.sess.view(&self.db))
    }

    // فتح فاتورة برقمها (من زر الانتقال في شريط التنقل)
    pub fn inv_seek_no(&mut self, no: u32) -> Result<InvoiceView, String> {
        self.sess.seek_no(&mut self.db, no)?;
        Ok(self.sess.view(&self.db))
    }

    pub fn inv_clear(&mut self) -> Result<InvoiceView, String> {
        self.sess.clear(&mut self.db);
        self.persist()?;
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
        let f = crate::text::parse_date(from).ok_or("يجب أن يكون تاريخ البداية بالشكل 2026-11-11")?;
        let t = crate::text::parse_date(to).ok_or("يجب أن يكون تاريخ النهاية بالشكل 2026-11-11")?;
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
    // الخزينة الافتراضية في نافذة «إضافة رأس مال»: خزينة البنك
    pub treasury_key: String,
    // افتراضيات نافذة التحويل: «من» خزينة البنك و«إلى» درج النقدية
    pub from_key: String,
    pub to_key: String,
}

impl Store {
    pub fn tx_options(&self) -> Vec<EpOption> {
        // نافذة التحويل بتنقل فلوس بين خزائن البرنامج بس؛ الحركة بين خزينة وحساب
        // مكانها السندات (سند قبض / سند صرف)
        ep_options(&self.db)
            .into_iter()
            .filter(|o| o.key.starts_with("tr:"))
            .collect()
    }

    pub fn tx_detail(&self, no: u32) -> Option<TxDto> {
        tx_detail(&self.db, no)
    }

    pub fn tx_defaults(&self) -> TxDefaults {
        let bank = crate::treasury::bank_like(&self.db);
        let drawer = crate::treasury::drawer_like(&self.db);
        TxDefaults {
            date: self.sess.session_date.clone(),
            treasury_key: bank.map(|id| format!("tr:{}", id)).unwrap_or_default(),
            from_key: bank.map(|id| format!("tr:{}", id)).unwrap_or_default(),
            to_key: drawer.map(|id| format!("tr:{}", id)).unwrap_or_default(),
        }
    }

    pub fn tx_save_add(
        &mut self,
        cur: Option<u32>,
        treasury: &str,
        date: &str,
        amount: &str,
        notes: &str,
    ) -> Result<String, String> {
        let label = if cur.is_some() {
            "تعديل حركة خزينة".to_string()
        } else {
            "إضافة حركة خزينة".to_string()
        };
        let target = ep_parse(treasury).ok_or("اختر الخزينة من القائمة")?;
        self.undoable(label, |s| {
            let msg = save_add(&mut s.db, cur, target, date, amount, notes)?;
            s.persist()?;
            Ok(msg)
        })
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
        self.undoable("تحويل بين خزينتين".to_string(), |s| {
            let msg = save_transfer(&mut s.db, cur, f, t, date, amount, notes)?;
            s.persist()?;
            Ok(msg)
        })
    }

    pub fn tx_delete(&mut self, no: u32) -> Result<String, String> {
        let label = format!("حذف حركة خزينة رقم {}", no);
        self.undoable(label, |s| {
            delete_tx(&mut s.db, no)?;
            s.persist()?;
            Ok("تم حذف الحركة".to_string())
        })
    }

    // ---------- سندات القبض والصرف ----------

    pub fn voucher_options(&self) -> VoucherOptions {
        voucher_options(&self.db)
    }

    pub fn voucher_detail(&self, no: u32) -> Option<VoucherDto> {
        voucher_detail(&self.db, no)
    }

    // الفواتير المفتوحة على الحساب اللي السند يخصص عليها.
    // cur: السند اللي بيتعدّل — بيتحسب من غير تخصيصه هو، وإلا الفاتورة اللي سددها
    // بالكامل مش هتظهر في جدول التخصيص والسداد بيضيع وقت الحفظ.
    pub fn voucher_open_invoices(
        &self,
        account: &str,
        vkind: u8,
        cur: Option<u32>,
    ) -> Result<Vec<crate::treasury::OpenInvoice>, String> {
        let Ep::Per(acc, sub) = ep_parse(account).ok_or("اختر الحساب")? else {
            return Err("اختر الحساب من القائمة".into());
        };
        Ok(crate::treasury::open_invoices(&self.db, acc, sub, vkind, cur))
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
        allocs: &[(u32, String)],
    ) -> Result<String, String> {
        let Ep::Per(acc, sub) = ep_parse(account).ok_or("اختر الحساب")? else {
            return Err("اختر الحساب من القائمة".into());
        };
        let Ep::Tr(tr) = ep_parse(treasury).ok_or("اختر الخزينة")? else {
            return Err("اختر الخزينة من القائمة".into());
        };
        let kind_txt = if vkind == 1 { "سند قبض" } else { "سند صرف" };
        let label = match cur {
            Some(no) => format!("تعديل {} رقم {}", kind_txt, no),
            None => format!("{} جديد", kind_txt),
        };
        self.undoable(label, |s| {
            let msg =
                save_voucher(&mut s.db, cur, vkind, date, acc, sub, tr, amount, notes, allocs)?;
            s.persist()?;
            Ok(msg)
        })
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

}

// ====================== الاستيراد من matching ======================

// الفاتورة المستوردة بتاخد رقمها من الفواتير المحفوظة، وأرقام المسودات بتزحزح لو لازم،
// عشان رقمين ما يتساووش. ولو فيه مسودة فاضية بنستخدمها بدل ما نضيف فاتورة زيادة.
fn place_invoice(db: &mut Db, inv: Invoice) -> usize {
    place_invoice_at(db, inv, None)
}

// نفس اللي فوق، بس برقم متختار من شاشة الاستيراد (wanted)
fn place_invoice_at(db: &mut Db, inv: Invoice, wanted: Option<u32>) -> usize {
    let kind = inv.kind;
    let auto = db
        .invoices
        .iter()
        .filter(|i| i.kind == kind && i.saved)
        .map(|i| i.no)
        .max()
        .unwrap_or(0)
        + 1;
    let no = wanted.unwrap_or(auto);
    if let Some(p) = db.invoices.iter().rposition(|i| i.kind == kind && !i.saved) {
        if db.invoices[p].lines.is_empty() {
            db.invoices[p] = Invoice { no, ..inv };
            return p;
        }
    }
    for i in db.invoices.iter_mut() {
        if i.kind == kind && !i.saved && i.no >= no {
            i.no = no + 1;
        }
    }
    db.invoices.push(Invoice { no, ..inv });
    db.invoices.len() - 1
}

// ترقيم فواتير الاستيراد: متتالي بدون فجوات من أول رقم متاح، بدون تكرار، وبدون رقم مستخدم قبل كده.
// كل الأرقام فاضية (صفر) = ترقيم تلقائي.
fn check_import_numbers(given: &[u32], next: u32, what: &str) -> Result<Vec<u32>, String> {
    let n = given.len();
    if n == 0 {
        return Ok(Vec::new());
    }
    if given.iter().all(|x| *x == 0) {
        return Ok((0..n as u32).map(|i| next + i).collect());
    }
    if given.iter().any(|x| *x == 0) {
        return Err(format!("فيه {} من غير رقم — اكتب رقم لكل واحد أو سيبهم فاضيين كلهم للترقيم التلقائي", what));
    }
    let mut sorted = given.to_vec();
    sorted.sort_unstable();
    if sorted.windows(2).any(|w| w[0] == w[1]) {
        return Err(format!("رقم {} مكرر — كل واحد له رقم مختلف", what));
    }
    for (i, v) in sorted.iter().enumerate() {
        let want = next + i as u32;
        if *v != want {
            return Err(format!(
                "ترقيم {} لازم يكون متتالي بدون فجوات ويبدأ من {} — الرقم {} مش في مكانه (المطلوب {})",
                what, next, v, want
            ));
        }
    }
    Ok(given.to_vec())
}

impl Store {
    // قراءة ملف matching وعرض السطور الجديدة (من غير أي تعديل على البيانات)
    pub fn matching_preview(&self, path: &std::path::Path) -> Result<crate::matching::ImportPreview, String> {
        let text = fs::read_to_string(path).map_err(|e| format!("تعذّر قراءة الملف: {}", e))?;
        let file = crate::matching::parse_file(&text)?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let (seen, last, opened, snaps) = self
            .matching
            .as_ref()
            .map(|m| (m.seen.clone(), m.at.clone(), m.opened, m.days.clone()))
            .unwrap_or_default();
        // أول استيراد = مفيش أي فاتورة محفوظة ومفيش رصيد افتتاحي اتسجل قبل كده
        let first_import = !opened && !self.db.invoices.iter().any(|i| i.saved);
        let mut preview =
            crate::matching::build_preview(&self.db, &name, &file, &seen, &last, first_import, &snaps);
        preview.path = path.to_string_lossy().to_string();
        Ok(preview)
    }

    // أول استيراد: رصيد افتتاحي للمخزون من الملف كله (كميات بس)، من غير أي فواتير
    // استيراد الأرصدة الافتتاحية من matching (بتراجع بخطوة واحدة)
    pub fn matching_commit_opening(
        &mut self,
        path: &std::path::Path,
        lines: &[crate::matching::OpeningLine],
        treasury: &[crate::matching::OpeningTreasuryLine],
    ) -> Result<crate::matching::OpeningOutcome, String> {
        self.undo.push(&self.db, &self.matching);
        match self.matching_commit_opening_inner(path, lines, treasury) {
            Ok(v) => {
                self.undo.name_last("استيراد أرصدة افتتاحية من ملف الحسابات الخارجي");
                Ok(v)
            }
            Err(e) => {
                self.undo.drop_last();
                Err(e)
            }
        }
    }

    fn matching_commit_opening_inner(
        &mut self,
        path: &std::path::Path,
        lines: &[crate::matching::OpeningLine],
        treasury: &[crate::matching::OpeningTreasuryLine],
    ) -> Result<crate::matching::OpeningOutcome, String> {
        use crate::matching::{all_day_keys, existing_type_item, parse_file, OPENING_TYPES};

        // الاستيراد بيغيّر ترتيب الفواتير، فتعديلات الشاشة المعلقة بترجع الأول
        self.sess.discard(&mut self.db);
        let text = fs::read_to_string(path).map_err(|e| format!("تعذّر قراءة الملف: {}", e))?;
        let file = parse_file(&text)?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();

        let mut parts: Vec<String> = Vec::new();
        for l in lines {
            let Some(t) = OPENING_TYPES.iter().find(|t| t.kind == l.kind) else {
                continue;
            };
            // الرصيد الافتتاحي ما ينفعش يكون بالسالب
            let qty = crate::text::parse_num(&l.qty).unwrap_or(0.0).max(0.0);
            let item = existing_type_item(&self.db, t.kind)?;
            if let Some(it) = self.db.items.iter_mut().find(|i| i.id == item) {
                it.opening = qty;
            }
            if qty > 0.0 {
                parts.push(format!("{} {}", crate::text::fmt_qty(qty), t.name));
            }
        }

        // أرصدة الخزائن: بنك البرنامج ونقدية البرنامج على الخزينة اللي اختارها
        let mut treasury_parts: Vec<String> = Vec::new();
        for t in treasury {
            let amount = crate::text::parse_num(&t.amount).unwrap_or(0.0);
            if t.treasury == 0 {
                if amount.abs() > 0.005 {
                    return Err("اختر الخزينة التي سيُسجَّل عليها المبلغ".to_string());
                }
                continue;
            }
            let Some(tr_name) = self
                .db
                .treasuries
                .iter()
                .find(|x| x.id == t.treasury)
                .map(|x| x.name.clone())
            else {
                return Err("الخزينة المختارة غير موجودة".to_string());
            };
            if let Some(tr) = self.db.treasuries.iter_mut().find(|x| x.id == t.treasury) {
                tr.opening = amount;
            }
            treasury_parts.push(format!("{} {}", tr_name, crate::text::fmt_money(amount)));
        }
        // كل اللي جاي من الملف بيتسجل بتاريخ يوم الاستيراد نفسه
        self.db.opening_date = Some(chrono::Local::now().format("%Y-%m-%d").to_string());
        self.persist()?;

        // كل أيام الملف بتتسجل مستوردة، عشان الاستيراد اللي بعده ياخد الجديد بس
        let days = all_day_keys(&file);
        let mut all = self
            .matching
            .as_ref()
            .map(|m| m.seen.clone())
            .unwrap_or_default();
        for k in &days {
            if !all.iter().any(|x| x == k) {
                all.push(k.clone());
            }
        }
        // صور الأيام بتتسجل هنا كمان، مش مع أول استيراد بعد كده: عشان لو أرقام يوم
        // اتغيّرت في الملف بين الاستيرادين، الفرق يبان للمستخدم.
        let mut snaps = self
            .matching
            .as_ref()
            .map(|m| m.days.clone())
            .unwrap_or_default();
        for key in &days {
            let Some((day_kind, day)) = key.split_once('|') else { continue };
            let sale = day_kind == "sale";
            let sums = if sale {
                crate::matching::sale_day_sums(&file, day)
            } else {
                crate::matching::buy_day_sums(&file, day)
            };
            let snap = crate::settings::SeenDay {
                key: key.clone(),
                sheep: sums.sheep,
                goats: sums.goats,
                cows: sums.cows,
                sheep_total: sums.sheep_total,
                goats_total: sums.goats_total,
                cows_total: sums.cows_total,
                total: if sale { 0.0 } else { sums.total },
            };
            match snaps.iter_mut().find(|d| &d.key == key) {
                Some(d) => *d = snap,
                None => snaps.push(snap),
            }
        }
        self.matching = Some(crate::settings::MatchingImport {
            at: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
            file: name,
            seen: all,
            opened: true,
            days: snaps,
        });
        self.save_matching()?;

        let opening_note = parts.join(" + ");
        let treasury_note = treasury_parts.join(" | ");
        let mut message = if opening_note.is_empty() {
            "تم تسجيل الرصيد الافتتاحي: لا توجد كميات".to_string()
        } else {
            format!("تم تسجيل الرصيد الافتتاحي: {}", opening_note)
        };
        if !treasury_note.is_empty() {
            message.push_str(" | أرصدة الخزائن: ");
            message.push_str(&treasury_note);
        }
        Ok(crate::matching::OpeningOutcome {
            message,
            opening_note,
            treasury_note,
            days: days.len(),
        })
    }

    // تكوين فاتورة الشراء من السطور اللي المستخدم أكدها بعد التعديل (بتراجع بخطوة واحدة)
    pub fn matching_commit(
        &mut self,
        date: &str,
        lines: &[crate::matching::ImportLine],
        slaughter: &[crate::matching::SlaughterLine],
        opening: &[crate::matching::OpeningLine],
        file: &str,
        picked_service_item: Option<u32>,
        picked_treasury: Option<u32>,
        changed: &[String],
        path: &std::path::Path,
    ) -> Result<crate::matching::ImportOutcome, String> {
        self.undo.push(&self.db, &self.matching);
        let r = self.matching_commit_inner(
            date,
            lines,
            slaughter,
            opening,
            file,
            picked_service_item,
            picked_treasury,
            changed,
            path,
        );
        match r {
            Ok(v) => {
                self.undo.name_last("استيراد ملف حسابات خارجي");
                Ok(v)
            }
            Err(e) => {
                // الحركة فشلت: بنرجّع البيانات زي ما كانت بالظبط من الصورة اللي
                // اتاخدت قبلها، بدل ما نشيل اللقطة ونسيب نص الاستيراد في الدفتر.
                if let Some((_label, db, mi)) = self.undo.pop() {
                    self.db = db;
                    self.matching = mi;
                    self.sess.discard(&mut self.db);
                    let _ = self.save_matching();
                }
                Err(e)
            }
        }
    }

    fn matching_commit_inner(
        &mut self,
        date: &str,
        lines: &[crate::matching::ImportLine],
        slaughter: &[crate::matching::SlaughterLine],
        opening: &[crate::matching::OpeningLine],
        file: &str,
        picked_service_item: Option<u32>,
        picked_treasury: Option<u32>,
        changed: &[String],
        path: &std::path::Path,
    ) -> Result<crate::matching::ImportOutcome, String> {
        use crate::matching::{
            existing_type_item, group_lines, group_notes, group_plan, item_exists, item_name,
            service_item, slaughter_notes, slaughter_plan, ImportInvoice, ImportOutcome, TYPES,
        };

        // الاستيراد بيغيّر ترتيب الفواتير، فتعديلات الشاشة المعلقة بترجع الأول
        self.sess.discard(&mut self.db);
        let inv_date = crate::text::parse_date(date)
            .ok_or("يجب أن يكون تاريخ الفاتورة بالشكل يوم/شهر/سنة")?;
        let main_account = crate::invoice::default_account(&self.db)
            .ok_or("لا يوجد حساب رئيسي — اضبط «الحساب الرئيسي» من تبويب البيانات الأساسية")?;
        // الخزينة الافتراضية بتتحسم قبل التجميع لأن كل سطر بياخد خزينته (والتجميع بيشمل الخزينة)
        let default_treasury = picked_treasury
            .filter(|id| self.db.treasuries.iter().any(|t| t.id == *id))
            .or_else(|| crate::matching::default_treasury_id(&self.db))
            .unwrap_or(0);
        let groups = group_lines(
            lines,
            main_account,
            &inv_date.format("%Y-%m-%d").to_string(),
            default_treasury,
        )?;
        // ترقيم فواتير الشراء: متتالي من آخر فاتورة محفوظة + ١
        let given: Vec<u32> = groups.iter().map(|g| g.no).collect();
        let numbers = check_import_numbers(&given, crate::invoice::next_no(&self.db, 0), "فواتير الشراء")?;
        let sale_given: Vec<u32> = slaughter.iter().map(|d| d.no).collect();
        let sale_numbers =
            check_import_numbers(&sale_given, crate::invoice::next_no(&self.db, 1), "فواتير البيع (الذبح)")?;
        if groups.is_empty() && slaughter.is_empty() {
            return Err("لا توجد سطور مختارة للاستيراد".into());
        }
        // فحص كل حاجة قبل أي كتابة: تواريخ الذبح، خطط الذبح، والأصناف المطلوبة.
        // كده أي خطأ بيظهر قبل ما الدفتر يتلمس أصلًا.
        for day in slaughter.iter() {
            crate::text::parse_date(&day.date)
                .ok_or("يجب أن يكون تاريخ الذبح بالشكل يوم/شهر/سنة")?;
            slaughter_plan(day)?;
            slaughter_notes(day)?;
        }
        for o in opening.iter() {
            let Some(t) = TYPES.iter().find(|t| t.kind == o.kind && !t.service) else {
                continue;
            };
            existing_type_item(&self.db, t.kind)?;
        }
        for g in groups.iter() {
            for (kind, _qty, _price, is_service) in group_plan(g) {
                if !is_service {
                    existing_type_item(&self.db, &kind)?;
                }
            }
        }
        // صنف الخدمات: «خدمات» لو موجود، وإلا اللي المستخدم اختاره. مفيش إنشاء صنف في أي حالة.
        let has_services = groups.iter().any(|g| !g.services.is_empty());
        let svc_item = if has_services {
            match picked_service_item
                .filter(|id| item_exists(&self.db, *id))
                .or_else(|| service_item(&self.db))
            {
                Some(id) => Some(id),
                None => {
                    return Err(
                        "لا يوجد صنف خدمي باسم «خدمات». اختر الصنف الذي تُسجَّل عليه سطور الخدمات، أو أنشئ صنف «خدمات» من تبويب البيانات الأساسية.".to_string(),
                    )
                }
            }
        } else {
            None
        };
        // نقدي = بيحرّك خزينة، فلازم خزينة متختارة. مفيش فواتير مسودة من الاستيراد خالص:
        // من غير خزينة الاستيراد بيقف برسالة، عشان مفيش يوم يتسجل مرتين بعد كده.
        let treasury = picked_treasury
            .filter(|id| self.db.treasuries.iter().any(|t| t.id == *id))
            .or_else(|| crate::matching::default_treasury_id(&self.db));
        let Some(treasury) = treasury else {
            return Err(
                "اختر الخزينة أولًا — الاستيراد لا ينشئ فواتير مسودة. أنشئ خزينة من تبويب البيانات الأساسية."
                    .to_string(),
            );
        };
        let treasury = Some(treasury);
        let saved = true;

        // الرصيد الافتتاحي للمخزون: بيتسجل على الصنف نفسه قبل أي فاتورة،
        // عشان المشتريات تفضل مجموع matching بالظبط والمخزون ما يطلعش سالب
        let mut opening_note = String::new();
        for o in opening {
            let qty = crate::text::parse_num(&o.qty).unwrap_or(0.0);
            let Some(t) = TYPES.iter().find(|t| t.kind == o.kind && !t.service) else {
                continue;
            };
            let item = existing_type_item(&self.db, t.kind)?;
            if let Some(it) = self.db.items.iter_mut().find(|i| i.id == item) {
                it.opening = qty;
            }
            if qty > 0.0 {
                if !opening_note.is_empty() {
                    opening_note.push_str(" + ");
                }
                opening_note.push_str(&format!("{} {}", crate::text::fmt_qty(qty), t.name));
            }
        }
        let mut invoices: Vec<ImportInvoice> = Vec::new();
        let mut total = 0.0f64;
        let mut service_lines = 0usize;

        for (gi, g) in groups.iter().enumerate() {
            let mut inv_lines: Vec<Line> = Vec::new();
            let mut svc_group = false;
            for (kind, qty, price, is_service) in group_plan(g) {
                let item = if is_service {
                    svc_group = true;
                    svc_item.ok_or("لا يوجد صنف خدمي للاستيراد")?
                } else {
                    existing_type_item(&self.db, &kind)?
                };
                inv_lines.push(Line { item, qty, price });
            }
            if svc_group {
                service_lines += g.service_count;
            }
            if inv_lines.is_empty() {
                continue;
            }
            let notes = group_notes(g);
            let count = inv_lines.len();
            let inv = Invoice {
                kind: 0,
                no: 0,
                date: g.date.clone(),
                account: Some(g.account),
                sub: if g.sub == 0 { None } else { Some(g.sub) },
                treasury: Some(if g.treasury == 0 { default_treasury } else { g.treasury }),
                notes: notes.clone(),
                credit: false,
                lines: inv_lines,
                saved,
                draft: false,
            };
            let pos = place_invoice_at(&mut self.db, inv, numbers.get(gi).copied());
            // آخر سعر شراء للأصناف زي أي فاتورة شراء عادية
            let now_lines = self.db.invoices[pos].lines.clone();
            for l in &now_lines {
                crate::invoice::remember_price(&mut self.db, l.item, l.price);
                total += l.qty * l.price;
            }
            self.sess.kind = 0;
            self.sess.cur = pos;
            let view = self.sess.view(&self.db);
            invoices.push(ImportInvoice {
                pos: pos as i32,
                kind: 0,
                no: view.no,
                total_text: view.total_text.clone(),
                notes,
                lines: count,
                view,
            });
        }

        // فواتير البيع: فاتورة لكل يوم فيه ذبح، الحيوانات + الرز، كلها بسعر زيرو
        let mut sales = 0usize;
        for (di, day) in slaughter.iter().enumerate() {
            let day_date = crate::text::parse_date(&day.date)
                .ok_or("يجب أن يكون تاريخ الذبح بالشكل يوم/شهر/سنة")?;
            let plan = slaughter_plan(day)?;
            if plan.is_empty() {
                continue;
            }
            let mut inv_lines: Vec<Line> = Vec::new();
            for (kind, qty) in plan {
                let item = existing_type_item(&self.db, &kind)?;
                // كل حاجة بسعر زيرو: بيع تبرع
                inv_lines.push(Line { item, qty, price: 0.0 });
            }
            let notes = slaughter_notes(day)?;
            let inv = Invoice {
                kind: 1,
                no: 0,
                date: day_date.format("%Y-%m-%d").to_string(),
                account: Some(main_account),
                sub: None,
                treasury,
                notes,
                credit: false,
                lines: inv_lines,
                saved,
                draft: false,
            };
            let pos = place_invoice_at(&mut self.db, inv, sale_numbers.get(di).copied());
            self.sess.kind = 1;
            self.sess.cur = pos;
            let view = self.sess.view(&self.db);
            invoices.push(ImportInvoice {
                pos: pos as i32,
                kind: 1,
                no: view.no,
                total_text: view.total_text.clone(),
                notes: view.notes.clone(),
                lines: view.lines.len(),
                view,
            });
            sales += 1;
        }

        // أيام قديمة اتغيّرت في matching: بنضيف الفرق بس كفاتورة تعديل، مش اليوم كله
        let mut adjusted = 0usize;
        if !changed.is_empty() {
            let text = fs::read_to_string(path).map_err(|e| format!("تعذّر قراءة الملف: {}", e))?;
            let parsed = crate::matching::parse_file(&text)?;
            let snaps = self
                .matching
                .as_ref()
                .map(|m| m.days.clone())
                .unwrap_or_default();
            for key in changed {
                let Some((day_kind, day)) = key.split_once('|') else { continue };
                let Some(snap) = snaps.iter().find(|d| &d.key == key) else { continue };
                let sale = day_kind == "sale";
                let now = if sale {
                    crate::matching::sale_day_sums(&parsed, day)
                } else {
                    crate::matching::buy_day_sums(&parsed, day)
                };
                let mut diff: Vec<crate::matching::ChangedLine> = Vec::new();
                for (kind, oq, nq, ot, nt) in [
                    (crate::matching::KIND_SHEEP, snap.sheep, now.sheep, snap.sheep_total, now.sheep_total),
                    (crate::matching::KIND_GOATS, snap.goats, now.goats, snap.goats_total, now.goats_total),
                    (crate::matching::KIND_COWS, snap.cows, now.cows, snap.cows_total, now.cows_total),
                ] {
                    let dq = nq - oq;
                    if dq <= 0.0005 {
                        continue;
                    }
                    // سعر الزيادة من فرق الإجمالي، مش متوسط سعر اليوم كله
                    let price = if sale { 0.0 } else { ((nt - ot) / dq).max(0.0) };
                    diff.push(crate::matching::ChangedLine {
                        kind: kind.to_string(),
                        qty: dq,
                        price,
                        total: dq * price,
                    });
                }
                if diff.is_empty() {
                    continue;
                }
                let mut inv_lines: Vec<Line> = Vec::new();
                for d in &diff {
                    inv_lines.push(Line {
                        item: existing_type_item(&self.db, &d.kind)?,
                        qty: d.qty,
                        price: d.price,
                    });
                }
                let notes = crate::matching::changed_notes(day, sale, &diff);
                let inv = Invoice {
                    kind: if sale { 1 } else { 0 },
                    no: 0,
                    date: day.to_string(),
                    account: Some(main_account),
                    sub: None,
                    treasury,
                    notes,
                    credit: false,
                    lines: inv_lines,
                    saved: true,
                    draft: false,
                };
                let pos = place_invoice(&mut self.db, inv);
                let now_lines = self.db.invoices[pos].lines.clone();
                for l in &now_lines {
                    if !sale {
                        crate::invoice::remember_price(&mut self.db, l.item, l.price);
                        total += l.qty * l.price;
                    }
                }
                self.sess.kind = if sale { 1 } else { 0 };
                self.sess.cur = pos;
                let view = self.sess.view(&self.db);
                invoices.push(ImportInvoice {
                    pos: pos as i32,
                    kind: if sale { 1 } else { 0 },
                    no: view.no,
                    total_text: view.total_text.clone(),
                    notes: view.notes.clone(),
                    lines: view.lines.len(),
                    view,
                });
                adjusted += 1;
            }
        }

        if invoices.is_empty() {
            return Err("لا توجد سطور مختارة للاستيراد".into());
        }
        // نوقف على أول فاتورة شراء (الحساب الرئيسي)
        let first_purchase = invoices.iter().find(|i| i.kind == 0).or_else(|| invoices.first());
        if let Some(f) = first_purchase {
            self.sess.kind = f.kind;
            self.sess.cur = f.pos as usize;
        }
        self.persist()?;

        // بصمات الأيام بتتحفظ بس لما الفواتير تتحفظ فعلًا، عشان محدش يضيع له يوم.
        // البصمة على مستوى اليوم (اليوم + نوع الفاتورة)، مش تفاصيل السطور
        if saved {
            let mut all = self
                .matching
                .as_ref()
                .map(|m| m.seen.clone())
                .unwrap_or_default();
            for key in crate::matching::seen_keys(lines, slaughter, opening) {
                if !all.iter().any(|k| k == &key) {
                    all.push(key);
                }
            }
            // صور الأيام: بنحدّثها من الملف نفسه بعد ما اليوم اتستورد أو اتعدّل،
            // عشان المرة الجاية نعرف بالظبط إيه اللي زاد. اليوم اللي مش في الملف بيفضل زي ما هو.
            let mut snaps: Vec<crate::settings::SeenDay> = self
                .matching
                .as_ref()
                .map(|m| m.days.clone())
                .unwrap_or_default();
            if let Ok(text) = fs::read_to_string(path) {
                if let Ok(parsed) = crate::matching::parse_file(&text) {
                    // يوم متغيّر سيبه المستخدم من غير استيراد: بصمته تفضل زي ما هي
                    // عشان الفرق يظهر له تاني. اللي بيتحدّث: الأيام اللي اتستوردت
                    // النهارده + الأيام المتغيّرة اللي اختارها.
                    let picked_days = crate::matching::seen_keys(lines, slaughter, opening);
                    // الأيام اللي ليها أرقام محفوظة أصلًا: دي بس اللي ممكن نتخطاها لو
                    // اليوم متغيّر ومااتختارش. اليوم المعروف اللي ملوش أرقام (زي أيام
                    // الرصيد الافتتاحي) بيتحفظ له أرقام أول مرة.
                    let known: Vec<String> = snaps.iter().map(|d| d.key.clone()).collect();
                    for key in &all {
                        let touched = picked_days.iter().any(|k| k == key)
                            || changed.iter().any(|k| k == key);
                        if known.iter().any(|k| k == key) && !touched {
                            continue;
                        }
                        if !crate::matching::has_day(&parsed, key) {
                            continue;
                        }
                        let Some((day_kind, day)) = key.split_once('|') else { continue };
                        let sale = day_kind == "sale";
                        let sums = if sale {
                            crate::matching::sale_day_sums(&parsed, day)
                        } else {
                            crate::matching::buy_day_sums(&parsed, day)
                        };
                        let snap = crate::settings::SeenDay {
                            key: key.clone(),
                            sheep: sums.sheep,
                            goats: sums.goats,
                            cows: sums.cows,
                            sheep_total: sums.sheep_total,
                            goats_total: sums.goats_total,
                            cows_total: sums.cows_total,
                            total: if sale { 0.0 } else { sums.total },
                        };
                        match snaps.iter_mut().find(|d| &d.key == key) {
                            Some(d) => *d = snap,
                            None => snaps.push(snap),
                        }
                    }
                }
            }
            self.matching = Some(crate::settings::MatchingImport {
                at: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
                file: file.to_string(),
                seen: all,
                opened: true,
                days: snaps,
            });
            self.save_matching()?;
        }

        let svc_name = svc_item.map(|id| item_name(&self.db, id)).unwrap_or_default();
        let message = if !saved {
            let mut m = "أُنشئت الفواتير كمسودات — اختر الخزينة واضغط حفظ الفاتورة".to_string();
            if service_lines > 0 {
                m.push_str(&format!(" | {} سطر خدمة على صنف «{}»", service_lines, svc_name));
            }
            m
        } else {
            let buys = invoices.iter().filter(|i| i.kind == 0).count();
            let first = invoices.iter().find(|i| i.kind == 0);
            let mut msg = match first {
                Some(f) if buys == 1 => format!("فاتورة شراء رقم {} بـ {} بند", f.no, f.lines),
                _ => format!("{} فاتورة شراء (حسب الحساب)", buys),
            };
            if sales > 0 {
                msg.push_str(&format!(" + {} فاتورة بيع للذبح بسعر صفر", sales));
            }
            if adjusted > 0 {
                msg.push_str(&format!(" + {} فاتورة تعديل لأيام قديمة تغيّرت", adjusted));
            }
            if service_lines > 0 {
                msg.push_str(&format!(
                    " و{} سطر خدمة على صنف «{}»",
                    service_lines,
                    svc_name
                ));
            }
            format!("تم الاستيراد: {}", msg)
        };

        Ok(ImportOutcome {
            invoices,
            saved,
            total_text: crate::text::fmt_money(total),
            opening_note,
            service_lines,
            service_item_name: svc_name,
            message,
        })
    }
}
