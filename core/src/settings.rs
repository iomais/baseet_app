use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::model::*;
use crate::paths::settings_path;

// ====================== ملف الإعدادات ======================
//
// ملف صغير جنب ملف التشغيل (baseet_settings.json) فيه:
//   - آخر مجلد تصدير
//   - آخر مجلد استيراد
//   - الوضع الليلي/الفاتح
// كلمات المرور في جدول auth جوه قاعدة البيانات (db::load_auth/save_auth)،
// وتتبّع استيراد matching في قاعدة بيانات لوحدها جوه مجلد database (crate::matching_db).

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
