use std::fs;
use std::path::Path;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::model::*;
use crate::paths::settings_path;

// ====================== ملف الإعدادات ======================
//
// ملف صغير جنب ملف التشغيل (sahl_settings.json) فيه تلات حاجات بس:
//   - آخر مجلد تصدير
//   - آخر مجلد استيراد
// اللي كان في الملف القديم غير كده اتنقل خلاص:
//   - كلمات المرور: جدول auth في قاعدة البيانات (db::load_auth/save_auth)
//   - تتبّع استيراد matching: قاعدة بيانات لوحدها جوه مجلد database (crate::matching_db)
// الملف القديم (sahl_v2_settings.json) بيتقرا مرة واحدة عند الفتح ويتنقل اللي فيه، وبعدها بيتشال.

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub export_dir: Option<String>,
    #[serde(default)]
    pub import_dir: Option<String>,
    // الوضع الليلي/الفاتح: "dark" أو "light" — فاضي = فاتح
    #[serde(default)]
    pub theme: Option<String>,
}

// ترحيل الملف القديم للملف الجديد: بيتنقل المسارين، وبعدها الملف القديم بيتشال.
// (كلمة المرور وتتبّع matching بيهمّهم migrate_settings_into_db، وبيتنفذوا قبله.)
pub fn migrate_legacy_settings_file() -> Option<String> {
    let new = settings_path();
    if new.exists() {
        return None;
    }
    // أي ملف إعدادات قديم (sahl_settings.json أو sahl_v2_settings.json): بيتنقل للجديد مرة واحدة
    for old in crate::paths::legacy_settings_files() {
        let legacy: LegacySettings = fs::read_to_string(&old)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let s = Settings {
            export_dir: legacy.export_dir,
            import_dir: legacy.import_dir,
            theme: None,
        };
        return match save_settings_file_at(&new, &s) {
            Ok(()) => {
                let _ = fs::remove_file(&old);
                None
            }
            Err(e) => Some(format!("تعذّر إنشاء ملف الإعدادات الجديد: {}", e)),
        };
    }
    None
}

// كلمة مرور كل حساب: بصمة + علامة إنها اتعيّنت.
// علامة «اتعيّنت» منفصلة عن البصمة عن قصد: لو البصمة ضاعت والعلامة موجودة،
// البرنامج يقفل وميعملش كلمة مرور جديدة من نفسه.
// (مكانها في القاعدة: جدول auth — عمودا is_set وis_off)
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Auth {
    #[serde(default)]
    pub admin_hash: String,
    #[serde(default)]
    pub admin_set: bool,
    // كلمة مرور المدير اتشالت بقرار منه من الإعدادات (مش بصمة ضايعة)
    #[serde(default)]
    pub admin_off: bool,
    #[serde(default)]
    pub viewer_hash: String,
    #[serde(default)]
    pub viewer_set: bool,
}

// آخر استيراد من matching: وقته، والملف، وبصمات الأيام اللي اتستوردت.
// بصمة اليوم = اليوم + نوع الفاتورة (شراء/بيع)، مش تفاصيل السطور: أي يوم اتستورد
// بيتجاهل بالكامل بعد كده حتى لو اتغيرت فيه كمية أو سعر أو تاريخ سطر.
// (مكانه: قاعدة بيانات ذاكرة الاستيراد sahl_matching.db جوه مجلد database — شوف crate::matching_db)
#[derive(Default, Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct MatchingImport {
    #[serde(default)]
    pub at: String,
    #[serde(default)]
    pub file: String,
    #[serde(default)]
    pub seen: Vec<String>,
    // اتسجل رصيد افتتاحي من أول استيراد؟ (بعد كده الاستيراد بقى فواتير أيام جديدة بس)
    #[serde(default)]
    pub opened: bool,
    // أرقام كل يوم وقت ما اتستيرد: بيها بنعرف اليوم القديم اللي اتغيّر في matching
    #[serde(default)]
    pub days: Vec<SeenDay>,
}

// صورة يوم وقت الاستيراد (كميات وإجماليات لكل نوع + إجمالي اليوم)
#[derive(Default, Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct SeenDay {
    // "buy|2026-12-10" أو "sale|2026-12-10"
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub sheep: f64,
    #[serde(default)]
    pub goats: f64,
    #[serde(default)]
    pub cows: f64,
    #[serde(default)]
    pub sheep_total: f64,
    #[serde(default)]
    pub goats_total: f64,
    #[serde(default)]
    pub cows_total: f64,
    // إجمالي اليوم كله (حيوانات + خدمات) — لليوم اللي مش شراء بيفضل صفر
    #[serde(default)]
    pub total: f64,
}

pub fn load_settings() -> Settings {
    load_settings_file_at(&settings_path())
}

pub fn load_settings_file_at(path: &Path) -> Settings {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

// ملف أسماء الأصناف والحسابات والخزائن (JSON)
#[derive(Default, Serialize, Deserialize)]
pub struct NamesFile {
    #[serde(default)]
    pub items: Vec<NameItem>,
    #[serde(default)]
    pub accounts: Vec<NameAccount>,
    #[serde(default)]
    pub treasuries: Vec<String>,
    #[serde(default)]
    pub persons: Vec<NamePerson>,
}

#[derive(Serialize, Deserialize)]
pub struct NamePerson {
    pub name: String,
    #[serde(default)]
    pub employee: bool,
    #[serde(default)]
    pub supplier: bool,
    #[serde(default)]
    pub customer: bool,
}

// صيغة قديمة (قبل إلغاء ربط الأشخاص): بتتقري وبتتحول لحسابات فرعية عادية
#[derive(Serialize, Deserialize)]
pub struct NamePersonSub {
    pub name: String,
}

#[derive(Serialize, Deserialize)]
pub struct NameItem {
    pub name: String,
    #[serde(default)]
    pub service: bool,
}

#[derive(Serialize, Deserialize)]
pub struct NameAccount {
    pub name: String,
    #[serde(default)]
    pub subs: Vec<String>,
    #[serde(default, skip_serializing)]
    pub person_subs: Vec<NamePersonSub>,
}

impl Db {
    // الملفات القديمة كانت بتخزّن موضع العنصر، دلوقتي بنخزّن معرّفه الثابت
    pub fn migrate(&mut self) {
        if self.version < 2 {
            let items: Vec<u32> = self.items.iter().map(|n| n.id).collect();
            let accs: Vec<u32> = self.accounts.iter().map(|n| n.id).collect();
            let trs: Vec<u32> = self.treasuries.iter().map(|n| n.id).collect();
            for inv in &mut self.invoices {
                inv.lines.retain_mut(|l| match items.get(l.item as usize) {
                    Some(&id) => {
                        l.item = id;
                        true
                    }
                    None => false,
                });
                inv.account = inv.account.and_then(|i| accs.get(i as usize).copied());
                inv.treasury = inv.treasury.and_then(|i| trs.get(i as usize).copied());
            }
        }
        if self.version < 3 {
            for it in &mut self.items {
                if SERVICE_NAMES.iter().any(|n| *n == it.name.trim()) {
                    it.service = true;
                }
            }
        }
        // مفيش أي بيانات افتراضية: قاعدة البيانات الجديدة بتبدأ فاضية تمامًا،
        // والمستخدم هو اللي بيعمل حساباته وخزائنه من التبويب الأول.
        if self.version < 5 && self.main_account.is_none() {
            self.main_account = self
                .accounts
                .iter()
                .find(|a| a.name.trim() == "الرئيس")
                .map(|a| a.id);
        }
        if self.version < 7 {
            // أرقام الحركات صارت فريدة بين حركات الخزينة والتحويلات مع الأشخاص
            let mut next = self.transactions.iter().map(|t| t.no).max().unwrap_or(0);
            self.person_tx.sort_by_key(|t| t.no);
            for t in &mut self.person_tx {
                next += 1;
                t.no = next;
            }
        }
        // قواعد البيانات القديمة لا تحتوي على عدادات؛ ابدأ بعد أكبر معرّف موجود.
        // بعد ذلك تظل العدادات محفوظة حتى لو حُذف آخر عنصر من القائمة.
        if self.next_item_id == 0 {
            self.next_item_id = self.items.iter().map(|n| n.id).max().unwrap_or(0).saturating_add(1).max(1);
        }
        if self.next_account_id == 0 {
            self.next_account_id = self.accounts.iter().map(|n| n.id).max().unwrap_or(0).saturating_add(1).max(1);
        }
        if self.next_treasury_id == 0 {
            self.next_treasury_id = self.treasuries.iter().map(|n| n.id).max().unwrap_or(0).saturating_add(1).max(1);
        }
        self.version = 8;
    }
}

// حفظ ملف الإعدادات — بيرجّع الخطأ بدل ما يضيع في صمت
pub fn save_settings_file(s: &Settings) -> Result<(), String> {
    save_settings_file_at(&settings_path(), s)
}

pub fn save_settings_file_at(path: &Path, s: &Settings) -> Result<(), String> {
    let text = serde_json::to_string_pretty(s)
        .map_err(|e| format!("تعذّر تجهيز الإعدادات: {}", e))?;
    fs::write(path, text).map_err(|e| format!("تعذّر حفظ الإعدادات: {}", e))
}

// ====================== ترحيل الإعدادات القديمة ======================

// شكل الملف القديم: كان فيه كلمة المرور وتتبّع matching مع المسارات.
// بيتقري عند الفتح مرة واحدة، ويتنقل اللي فيه للقاعدة، وبعدين يتشال من الملف.
#[derive(Default, Deserialize)]
struct LegacySettings {
    #[serde(default)]
    export_dir: Option<String>,
    #[serde(default)]
    import_dir: Option<String>,
    #[serde(default)]
    matching_import: Option<MatchingImport>,
    #[serde(default)]
    auth: Auth,
}

// نتيجة الترحيل: إيه اللي اتنقل، وهل الملف اتنضف
#[derive(Default, Debug)]
pub struct MigrationReport {
    pub auth_moved: bool,
    pub matching_moved: bool,
    // الملف بقى فيه المسارات بس (مفيش كلمة مرور ولا تتبّع استيراد)
    pub json_cleaned: bool,
    // مشكلة مش قاتلة (مثلًا: اتنقلت القاعدة بس تعذّر تنضيف الملف)
    pub warning: String,
}

impl MigrationReport {
    pub fn moved_anything(&self) -> bool {
        self.auth_moved || self.matching_moved
    }
}

// ترحيل ملف الإعدادات الجانبي لقاعدة البيانات.
// الترتيب مقصود: كتابة في القاعدة ← قراءة تحقق من القاعدة ← بعد كده بس مسح الملف.
// لو الكتابة فشلت بيرجع خطأ والملف بيفضل زي ما هو (الكلمة لسه فيه ومش بتضيع).
pub fn migrate_settings_into_db(conn: &Connection) -> Result<MigrationReport, String> {
    migrate_settings_into_db_at(
        conn,
        &crate::paths::legacy_settings_path(),
        &crate::paths::matching_db_path(),
    )
}

// `conn` = قاعدة بيانات المحاسبة (كلمات المرور)، `matching` = ملف ذاكرة الاستيراد
pub fn migrate_settings_into_db_at(
    conn: &Connection,
    path: &Path,
    matching: &Path,
) -> Result<MigrationReport, String> {
    let mut report = MigrationReport::default();
    // مفيش ملف = مفيش حاجة تتنقل (تثبيت جديد)
    let Ok(text) = fs::read_to_string(path) else {
        return Ok(report);
    };
    if text.trim().is_empty() {
        return Ok(report);
    }

    let db_auth = crate::db::load_auth(conn)
        .map_err(|e| format!("تعذّر قراءة كلمات المرور من قاعدة البيانات: {}", e))?;

    let legacy: LegacySettings = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => {
            // الملف مش مقروء: لو القاعدة أصلًا فيها كلمة مرور، الملف ده زيادة مش مهمة
            // وبنسيبه زي ما هو. لو القاعدة فاضية، كلمة المرور ضاعت ومش هنفتح البرنامج
            // مقفول في سكوت — بنرجع خطأ واضح.
            let db_has_auth = db_auth.admin_set
                || db_auth.admin_off
                || !db_auth.admin_hash.is_empty()
                || db_auth.viewer_set
                || !db_auth.viewer_hash.is_empty();
            if db_has_auth {
                report.warning = format!(
                    "ملف الإعدادات {} مش مقروء ({}). قاعدة البيانات فيها كلمات المرور، فالملف سيبه زي ما هو.",
                    path.display(),
                    e
                );
                return Ok(report);
            }
            return Err(format!(
                "ملف الإعدادات {} مش مقروء، ومقدرناش نلاقي كلمة المرور في قاعدة البيانات:\n{}",
                path.display(),
                e
            ));
        }
    };

    // ---------- كلمات المرور ----------
    let legacy_has_admin = legacy.auth.admin_set
        || legacy.auth.admin_off
        || !legacy.auth.admin_hash.is_empty();
    let legacy_has_viewer = legacy.auth.viewer_set || !legacy.auth.viewer_hash.is_empty();

    if legacy_has_admin || legacy_has_viewer {
        let mut want = db_auth.clone();
        // القاعدة هي الأصل: بنرحّل الدور بس لو صفه لسه ما اتلمسش. كده لو الترحيل
        // اتعمل قبل كده والملف ما اتنضفش (قفل مفاجئ)، أو كلمة المرور اتغيرت في
        // البرنامج بعد الترحيل، مفيش حاجة ترجع لورا.
        if legacy_has_admin && !db_auth.admin_set && !db_auth.admin_off && db_auth.admin_hash.is_empty()
        {
            want.admin_hash = legacy.auth.admin_hash.clone();
            want.admin_set = legacy.auth.admin_set || !legacy.auth.admin_hash.is_empty();
            want.admin_off = legacy.auth.admin_off;
        }
        if legacy_has_viewer && !db_auth.viewer_set && db_auth.viewer_hash.is_empty() {
            want.viewer_hash = legacy.auth.viewer_hash.clone();
            want.viewer_set = legacy.auth.viewer_set || !legacy.auth.viewer_hash.is_empty();
        }
        if want.admin_hash != db_auth.admin_hash
            || want.admin_set != db_auth.admin_set
            || want.admin_off != db_auth.admin_off
            || want.viewer_hash != db_auth.viewer_hash
            || want.viewer_set != db_auth.viewer_set
        {
            crate::db::save_auth(conn, &want)
                .map_err(|e| format!("تعذّر كتابة كلمة المرور في قاعدة البيانات: {}", e))?;
            // تحقق: نقرا اللي اتكتب فعلًا. المسح بعد كده بس.
            let back = crate::db::load_auth(conn)
                .map_err(|e| format!("تعذّر التأكد من كلمة المرور في قاعدة البيانات: {}", e))?;
            if back.admin_hash != want.admin_hash
                || back.viewer_hash != want.viewer_hash
                || back.admin_off != want.admin_off
            {
                return Err(
                    "كلمة المرور اتكتبت في قاعدة البيانات بس القراءة رجّعت حاجة تانية، فملف الإعدادات سيبه زي ما هو".to_string(),
                );
            }
            report.auth_moved = true;
        }
    }

    // ---------- تتبّع استيراد matching ----------
    if let Some(mi) = &legacy.matching_import {
        let in_db = crate::matching_db::load_file(matching)?;
        // الملف هو الأصل هنا كمان: بنرحّل بس لو مفيش تتبّع فيه
        if in_db.is_none() {
            crate::matching_db::save_file(matching, mi)?;
            // تحقق: نقرا اللي اتكتب فعلًا من الملف
            let back = crate::matching_db::load_file(matching)?;
            if back.as_ref() != Some(mi) {
                return Err(
                    "تتبّع الاستيراد اتكتب في ملف ذاكرته بس القراءة رجّعت حاجة تانية، فملف الإعدادات سيبه زي ما هو".to_string(),
                );
            }
            report.matching_moved = true;
        }
    }

    // ---------- تنضيف الملف: بعد ما النسخة في القاعدة اتأكدت ----------
    let had_legacy = legacy_has_admin || legacy_has_viewer || legacy.matching_import.is_some();
    if had_legacy {
        let clean = Settings {
            export_dir: legacy.export_dir,
            import_dir: legacy.import_dir,
            theme: None,
            };
        match save_settings_file_at(path, &clean) {
            Ok(()) => report.json_cleaned = true,
            Err(e) => {
                // مش قاتل: القاعدة فيها النسخة الصح، والملف هيتنضف في الفتحة الجاية
                report.warning = format!(
                    "اتنقلت البيانات لقاعدة البيانات، بس تعذّر تنضيف ملف الإعدادات: {}",
                    e
                );
            }
        }
    }
    Ok(report)
}

// استيراد الأسماء: بيضيف الناقص بس (مبيمسحش ولا بيكرر)
pub fn import_names(db: &mut Db, file: &NamesFile) -> Result<String, String> {
        let (mut ni, mut na, mut ns, mut nt, mut np) = (0, 0, 0, 0, 0);
        for pe in &file.persons {
            let n = pe.name.trim();
            if n.is_empty() {
                continue;
            }
            if let Some(x) = db.persons.iter_mut().find(|x| x.name == n) {
                x.employee |= pe.employee;
                x.supplier |= pe.supplier;
                x.customer |= pe.customer;
            } else if crate::lists::add_person(&mut db.persons, n).is_ok() {
                if let Some(x) = db.persons.last_mut() {
                    x.employee = pe.employee;
                    x.supplier = pe.supplier;
                    x.customer = pe.customer;
                }
                np += 1;
            }
        }
        for it in &file.items {
            let n = it.name.trim();
            if n.is_empty() || db.items.iter().any(|x| x.name.trim() == n) {
                continue;
            }
            if crate::lists::add_named(&mut db.items, n, &mut db.next_item_id).is_ok() {
                if let Some(last) = db.items.last_mut() {
                    last.service = it.service;
                }
                ni += 1;
            }
        }
        for acc in &file.accounts {
            let n = acc.name.trim();
            if n.is_empty() {
                continue;
            }
            let pos = match db.accounts.iter().position(|x| x.name.trim() == n) {
                Some(p) => p,
                None => {
                    if crate::lists::add_named(&mut db.accounts, n, &mut db.next_account_id)
                        .is_err()
                    {
                        continue;
                    }
                    na += 1;
                    db.accounts.len() - 1
                }
            };
            for s in acc
                .subs
                .iter()
                .cloned()
                .chain(acc.person_subs.iter().map(|p| p.name.clone()))
            {
                let sn = s.trim();
                if sn.is_empty() || db.accounts[pos].subs.iter().any(|x| x.name.trim() == sn) {
                    continue;
                }
                let mut next_sub_id = db.accounts[pos]
                    .subs
                    .iter()
                    .map(|x| x.id)
                    .max()
                    .unwrap_or(0)
                    .saturating_add(1)
                    .max(1);
                if crate::lists::add_named(&mut db.accounts[pos].subs, sn, &mut next_sub_id).is_ok()
                {
                    ns += 1;
                }
            }
        }
        for t in &file.treasuries {
            let n = t.trim();
            if n.is_empty() || db.treasuries.iter().any(|x| x.name.trim() == n) {
                continue;
            }
            if crate::lists::add_named(&mut db.treasuries, n, &mut db.next_treasury_id).is_ok()
            {
                nt += 1;
            }
        }
        Ok(format!(
            "تمت إضافة {} صنف و{} حساب و{} حساب فرعي و{} خزينة و{} شخص (الموجود مسبقًا لم يتكرر)",
            ni, na, ns, nt, np
        ))
    }
