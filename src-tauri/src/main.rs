#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// واجهة سطح المكتب الجديدة (Tauri): أوامر رقيقة فوق طبقة baseet_core.
// مفيش أي منطق بيانات هنا — كل حاجة في baseet_core.

use std::sync::Mutex;

use baseet_core::auth::Role;
use baseet_core::invoice::InvoiceView;
use baseet_core::recon::ReconView;
use baseet_core::accounts::{AccountStmt, AccountView};
use baseet_core::store::{ItemInfoDto, ListsDto, StatementDto, StockViewDto, Store, TxDefaults};
use baseet_core::treasury::{EpOption, TxDto, VoucherDto, VoucherOptions};
use tauri::{Emitter, Manager, State};

struct AppState(Mutex<Store>, Mutex<Option<Role>>);

fn lock<'a>(state: &'a State<'_, AppState>) -> Result<std::sync::MutexGuard<'a, Store>, String> {
    state.0.lock().map_err(|_| "تعذّر الوصول للبيانات (قفل داخلي)".to_string())
}

// الدور اللي دخل بيه المستخدم من شاشة الدخول (مفيش = لسه محدش دخل)
fn current_role(state: &State<AppState>) -> Option<Role> {
    state.1.lock().ok().and_then(|r| *r)
}

// بوابة الأوامر اللي بتغيّر بيانات: حساب «عرض» بيترفض هنا، مش في الشاشة بس.
fn require_admin(state: &State<AppState>) -> Result<(), String> {
    baseet_core::auth::require_admin(current_role(state))
}

#[tauri::command]
fn lists(state: State<AppState>) -> Result<ListsDto, String> {
    Ok(lock(&state)?.lists())
}

// تعليم حساب كـ«الحساب الرئيسي» (0 = إلغاء التعليم)
#[tauri::command]
fn set_main_account(state: State<AppState>, account: u32) -> Result<ListsDto, String> {
    require_admin(&state)?;
    lock(&state)?.set_main_account(account)
}

#[tauri::command]
fn add_entry(state: State<AppState>, kind: String, name: String) -> Result<ListsDto, String> {
    require_admin(&state)?;
    lock(&state)?.add(&kind, &name)
}

#[tauri::command]
fn rename_entry(
    state: State<AppState>,
    kind: String,
    index: i32,
    name: String,
) -> Result<ListsDto, String> {
    require_admin(&state)?;
    lock(&state)?.rename(&kind, index, &name)
}

#[tauri::command]
fn reorder_entry(
    state: State<AppState>,
    kind: String,
    from: i32,
    to: i32,
) -> Result<ListsDto, String> {
    require_admin(&state)?;
    lock(&state)?.reorder(&kind, from, to)
}

#[tauri::command]
fn delete_entry(state: State<AppState>, kind: String, index: i32) -> Result<ListsDto, String> {
    require_admin(&state)?;
    lock(&state)?.delete(&kind, index)
}

#[tauri::command]
fn save_item(
    state: State<AppState>,
    id: u32,
    name: String,
    service: bool,
) -> Result<ListsDto, String> {
    require_admin(&state)?;
    lock(&state)?.set_item(id, &name, service)
}

#[tauri::command]
fn save_person(
    state: State<AppState>,
    id: u32,
    name: String,
    supplier: bool,
    customer: bool,
    employee: bool,
) -> Result<ListsDto, String> {
    require_admin(&state)?;
    lock(&state)?.set_person(id, &name, supplier, customer, employee)
}

#[tauri::command]
fn add_sub(
    state: State<AppState>,
    account: usize,
    name: String,
    person: Option<u32>,
) -> Result<ListsDto, String> {
    require_admin(&state)?;
    lock(&state)?.add_sub(account, &name, person)
}

#[tauri::command]
fn set_sub_person(
    state: State<AppState>,
    account: usize,
    sub: i32,
    person: Option<u32>,
) -> Result<ListsDto, String> {
    require_admin(&state)?;
    lock(&state)?.set_sub_person(account, sub, person)
}

#[tauri::command]
fn rename_sub(
    state: State<AppState>,
    account: usize,
    sub: i32,
    name: String,
) -> Result<ListsDto, String> {
    require_admin(&state)?;
    lock(&state)?.rename_sub(account, sub, &name)
}

#[tauri::command]
fn reorder_sub(
    state: State<AppState>,
    account: usize,
    from: i32,
    to: i32,
) -> Result<ListsDto, String> {
    require_admin(&state)?;
    lock(&state)?.reorder_sub(account, from, to)
}

#[tauri::command]
fn delete_sub(state: State<AppState>, account: usize, sub: i32) -> Result<ListsDto, String> {
    require_admin(&state)?;
    lock(&state)?.delete_sub(account, sub)
}

// ---------- الفواتير ----------

#[tauri::command]
fn inv_view(state: State<AppState>) -> Result<InvoiceView, String> {
    Ok(lock(&state)?.inv_view())
}

// تلميح الملاحظات: نص جاهز من بنود الفاتورة الحالية (بيتعرض باهت، وبيتثبت بـ Tab)
#[tauri::command]
fn inv_note_hint(state: State<AppState>) -> Result<String, String> {
    let st = lock(&state)?;
    Ok(baseet_core::matching::note_hint(&st.db, st.sess.cur))
}

#[tauri::command]
fn item_info(state: State<AppState>, item: u32, kind: u8) -> Result<Option<ItemInfoDto>, String> {
    Ok(lock(&state)?.item_info(item, kind))
}

// ---------- تاب الحسابات ----------

#[tauri::command]
fn accounts_view(state: State<AppState>) -> Result<AccountView, String> {
    Ok(lock(&state)?.accounts_view())
}

#[tauri::command]
fn account_statement(
    state: State<AppState>,
    acc: u32,
    sub: u32,
    from: String,
    to: String,
) -> Result<AccountStmt, String> {
    lock(&state)?.account_statement(acc, sub, &from, &to)
}

#[tauri::command]
fn set_sub_opening(
    state: State<AppState>,
    account: usize,
    sub: i32,
    amount: String,
) -> Result<ListsDto, String> {
    require_admin(&state)?;
    lock(&state)?.set_sub_opening(account, sub, amount)
}

#[tauri::command]
fn inv_add_line(
    state: State<AppState>,
    item: u32,
    qty: String,
    price: String,
) -> Result<InvoiceView, String> {
    require_admin(&state)?;
    lock(&state)?.inv_add_line(item, qty, price)
}

#[tauri::command]
fn inv_edit_line(
    state: State<AppState>,
    row: usize,
    qty: String,
    price: String,
) -> Result<InvoiceView, String> {
    require_admin(&state)?;
    lock(&state)?.inv_edit_line(row, qty, price)
}

#[tauri::command]
fn inv_delete_line(state: State<AppState>, row: usize) -> Result<InvoiceView, String> {
    require_admin(&state)?;
    lock(&state)?.inv_delete_line(row)
}

#[tauri::command]
fn inv_undo(state: State<AppState>) -> Result<InvoiceView, String> {
    require_admin(&state)?;
    lock(&state)?.inv_undo()
}

#[tauri::command]
fn inv_save(
    state: State<AppState>,
    invoice: baseet_core::invoice::InvoiceSave,
) -> Result<InvoiceView, String> {
    require_admin(&state)?;
    lock(&state)?.inv_save(invoice)
}

#[tauri::command]
fn inv_clear(state: State<AppState>) -> Result<InvoiceView, String> {
    require_admin(&state)?;
    lock(&state)?.inv_clear()
}

#[tauri::command]
fn inv_delete(state: State<AppState>) -> Result<InvoiceView, String> {
    require_admin(&state)?;
    lock(&state)?.inv_delete()
}

#[tauri::command]
fn inv_go(state: State<AppState>, dir: i32) -> Result<InvoiceView, String> {
    lock(&state)?.inv_go(dir)
}

#[tauri::command]
fn inv_seek(state: State<AppState>, pos: i32) -> Result<InvoiceView, String> {
    lock(&state)?.inv_seek(pos)
}

#[tauri::command]
fn inv_seek_no(state: State<AppState>, no: u32) -> Result<InvoiceView, String> {
    lock(&state)?.inv_seek_no(no)
}

#[tauri::command]
fn inv_switch_kind(state: State<AppState>, kind: u8) -> Result<InvoiceView, String> {
    lock(&state)?.inv_switch_kind(kind)
}

// ---------- كشف الخزينة ----------

#[tauri::command]
fn statement(
    state: State<AppState>,
    tid: u32,
    from: String,
    to: String,
) -> Result<StatementDto, String> {
    lock(&state)?.statement(tid, &from, &to)
}

#[tauri::command]
fn item_statement(
    state: State<AppState>,
    item: u32,
    dir: u8,
    from: String,
    to: String,
) -> Result<StatementDto, String> {
    lock(&state)?.item_statement(item, dir, &from, &to)
}

// ---------- حركات الخزينة ----------

#[tauri::command]
fn tx_options(state: State<AppState>) -> Result<Vec<EpOption>, String> {
    Ok(lock(&state)?.tx_options())
}

#[tauri::command]
fn tx_detail(state: State<AppState>, no: u32) -> Result<Option<TxDto>, String> {
    Ok(lock(&state)?.tx_detail(no))
}

#[tauri::command]
fn tx_defaults(state: State<AppState>) -> Result<TxDefaults, String> {
    Ok(lock(&state)?.tx_defaults())
}

#[tauri::command]
fn tx_save_add(
    state: State<AppState>,
    cur: Option<u32>,
    treasury: String,
    date: String,
    amount: String,
    notes: String,
) -> Result<String, String> {
    require_admin(&state)?;
    lock(&state)?.tx_save_add(cur, &treasury, &date, &amount, &notes)
}

#[tauri::command]
fn tx_save_transfer(
    state: State<AppState>,
    cur: Option<u32>,
    from: String,
    to: String,
    date: String,
    amount: String,
    notes: String,
) -> Result<String, String> {
    require_admin(&state)?;
    lock(&state)?.tx_save_transfer(cur, &from, &to, &date, &amount, &notes)
}

#[tauri::command]
fn tx_delete(state: State<AppState>, no: u32) -> Result<String, String> {
    require_admin(&state)?;
    lock(&state)?.tx_delete(no)
}

// ---------- سندات القبض والصرف ----------

#[tauri::command]
fn voucher_options(state: State<AppState>) -> Result<VoucherOptions, String> {
    Ok(lock(&state)?.voucher_options())
}

#[tauri::command]
fn voucher_detail(state: State<AppState>, no: u32) -> Result<Option<VoucherDto>, String> {
    Ok(lock(&state)?.voucher_detail(no))
}

// تخصيص السند على فاتورة: رقم الفاتورة والمبلغ المخصص
#[derive(serde::Deserialize)]
struct AllocInput {
    no: u32,
    amount: String,
}

#[tauri::command]
fn voucher_save(
    state: State<AppState>,
    cur: Option<u32>,
    vkind: u8,
    date: String,
    account: String,
    treasury: String,
    amount: String,
    notes: String,
    allocs: Option<Vec<AllocInput>>,
) -> Result<String, String> {
    require_admin(&state)?;
    let list: Vec<(u32, String)> = allocs
        .unwrap_or_default()
        .into_iter()
        .map(|a| (a.no, a.amount))
        .collect();
    lock(&state)?.voucher_save(cur, vkind, &date, &account, &treasury, &amount, &notes, &list)
}

// الفواتير المفتوحة على الحساب لعرضها في قسم التخصيص
// cur: السند اللي بيتعدّل (اختياري) — بيتحسب من غير تخصيصه هو
#[tauri::command]
fn voucher_open_invoices(
    state: State<AppState>,
    account: String,
    vkind: u8,
    cur: Option<u32>,
) -> Result<Vec<baseet_core::treasury::OpenInvoice>, String> {
    lock(&state)?.voucher_open_invoices(&account, vkind, cur)
}

// ---------- حركة المخزن ----------

#[tauri::command]
fn stock_view(state: State<AppState>, from: String, to: String) -> Result<StockViewDto, String> {
    lock(&state)?.stock_view(&from, &to)
}


// ---------- التراجع العام ----------

#[tauri::command]
fn undo_state(state: State<AppState>) -> Result<baseet_core::undo::UndoState, String> {
    Ok(lock(&state)?.undo_state())
}

#[tauri::command]
fn undo_run(state: State<AppState>) -> Result<baseet_core::undo::UndoDone, String> {
    require_admin(&state)?;
    lock(&state)?.undo_run()
}

// ---------- المركز المالي ----------

#[tauri::command]
fn recon_view(state: State<AppState>) -> Result<ReconView, String> {
    Ok(lock(&state)?.recon_view())
}

#[tauri::command]
fn recon_toggle(state: State<AppState>, index: usize) -> Result<ReconView, String> {
    require_admin(&state)?;
    lock(&state)?.recon_toggle(index)
}

#[tauri::command]
fn recon_set_name(state: State<AppState>, grp: u8, index: usize, name: String) -> Result<ReconView, String> {
    require_admin(&state)?;
    lock(&state)?.recon_set_name(grp, index, &name)
}

#[tauri::command]
fn recon_set_amount(state: State<AppState>, grp: u8, index: usize, amount: String) -> Result<ReconView, String> {
    require_admin(&state)?;
    lock(&state)?.recon_set_amount(grp, index, &amount)
}

#[tauri::command]
fn recon_set_field(state: State<AppState>, which: u8, value: String) -> Result<ReconView, String> {
    require_admin(&state)?;
    lock(&state)?.recon_set_field(which, &value)
}

#[tauri::command]
fn recon_add(state: State<AppState>, grp: u8) -> Result<ReconView, String> {
    require_admin(&state)?;
    lock(&state)?.recon_add(grp)
}

#[tauri::command]
fn recon_remove(state: State<AppState>, grp: u8, index: usize) -> Result<ReconView, String> {
    require_admin(&state)?;
    lock(&state)?.recon_remove(grp, index)
}

// ---------- الاستيراد من matching ----------

// اختيار ملف hesabat_data.json وعرض السطور الجديدة (بدون أي تعديل على البيانات)
#[tauri::command]
fn matching_open(state: State<AppState>) -> Result<Option<baseet_core::matching::ImportPreview>, String> {
    let Some(path) = with_dir(
        rfd::FileDialog::new()
            .set_title("استيراد من ملف الحسابات الخارجي")
            .add_filter("ملف الحسابات الخارجي", &["json"]),
        false,
    )
    .pick_file()
    else {
        return Ok(None); // المستخدم ألغى
    };
    remember_dir(false, &path);
    let s = lock(&state)?;
    Ok(Some(s.matching_preview(&path)?))
}

// تأكيد الاستيراد: فاتورة شراء واحدة من السطور المعدّلة
#[tauri::command]
fn matching_commit(
    state: State<AppState>,
    path: String,
    date: String,
    file: String,
    lines: Vec<baseet_core::matching::ImportLine>,
    slaughter: Vec<baseet_core::matching::SlaughterLine>,
    opening: Vec<baseet_core::matching::OpeningLine>,
    // صنف الخدمات اللي المستخدم اختاره (لو مفيش صنف «خدمات»)
    service_item: Option<u32>,
    // الخزينة اللي المستخدم اختارها في الشاشة
    treasury: Option<u32>,
    // مفاتيح أيام قديمة اتغيّرت والمستخدم علّم عليها (يتضاف الفرق بس)
    changed: Vec<String>,
) -> Result<baseet_core::matching::ImportOutcome, String> {
    require_admin(&state)?;
    lock(&state)?.matching_commit(
        &date,
        &lines,
        &slaughter,
        &opening,
        &file,
        service_item,
        treasury,
        &changed,
        std::path::Path::new(&path),
    )
}

// صنف «خدمات» الموجود في البرنامج (لو موجود) — الواجهة بتسأل عليه قبل الاستيراد
#[tauri::command]
fn matching_service_item(state: State<AppState>) -> Result<Option<u32>, String> {
    let s = lock(&state)?;
    Ok(baseet_core::matching::service_item(&s.db))
}

// أول استيراد: رصيد افتتاحي للمخزون من الملف كله، من غير أي فواتير
#[tauri::command]
fn matching_commit_opening(
    state: State<AppState>,
    path: String,
    opening: Vec<baseet_core::matching::OpeningLine>,
    treasury: Vec<baseet_core::matching::OpeningTreasuryLine>,
) -> Result<baseet_core::matching::OpeningOutcome, String> {
    require_admin(&state)?;
    lock(&state)?.matching_commit_opening(std::path::Path::new(&path), &opening, &treasury)
}

// ---------- تصدير Excel ----------

// بنختار مكان الحفظ الأول (بدون ما نمسك البيانات)، وبعدين نصدّر
fn ask_save(name: &str) -> Option<std::path::PathBuf> {
    let path = with_dir(
        rfd::FileDialog::new()
            .set_title("تصدير إلى Excel")
            .set_file_name(name)
            .add_filter("Excel", &["xlsx"]),
        true,
    )
    .save_file();
    if let Some(p) = &path {
        remember_dir(true, p);
    }
    path
}

#[tauri::command]
fn export_stock_xlsx(state: State<AppState>, from: String, to: String) -> Result<String, String> {
    require_admin(&state)?;
    let name = baseet_core::xlsx::stock_file_name(&from, &to)?;
    let Some(path) = ask_save(&name) else {
        return Ok(String::new()); // المستخدم ألغى
    };
    let s = lock(&state)?;
    baseet_core::xlsx::export_stock(&s.db, &from, &to, &path)?;
    Ok("تم التصدير".to_string())
}

#[tauri::command]
fn export_statement_xlsx(
    state: State<AppState>,
    tid: u32,
    from: String,
    to: String,
) -> Result<String, String> {
    require_admin(&state)?;
    let name = {
        let s = lock(&state)?;
        baseet_core::xlsx::statement_file_name(&s.db, tid, &from, &to)?
    };
    let Some(path) = ask_save(&name) else {
        return Ok(String::new());
    };
    let s = lock(&state)?;
    baseet_core::xlsx::export_statement(&s.db, tid, &from, &to, &path)?;
    Ok("تم التصدير".to_string())
}

// ---------- نسخة احتياطية من قاعدة البيانات ----------

// ====================== النسخة اليومية التلقائية ======================

#[tauri::command]
fn backup_status(state: State<AppState>) -> Result<baseet_core::store::BackupStatus, String> {
    Ok(lock(&state)?.backup_status())
}

// إصدار البرنامج اللي اتبنى بيه فعلًا (من tauri.conf.json وقت البناء) —
// بيتعرض في الشريط اللي تحت وفي نافذة الإعدادات، فما يحتاجش حد يكتبه بإيده
#[tauri::command]
fn app_version(app: tauri::AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
fn export_account_xlsx(
    state: State<AppState>,
    from: String,
    to: String,
) -> Result<String, String> {
    require_admin(&state)?;
    let name = baseet_core::xlsx::account_file_name(&from, &to)?;
    let Some(path) = with_dir(
        rfd::FileDialog::new()
            .set_title("تصدير الحصحصة")
            .set_file_name(&name)
            .add_filter("Excel", &["xlsx"]),
        true,
    )
    .save_file()
    else {
        return Ok(String::new()); // المستخدم ألغى
    };
    remember_dir(true, &path);
    let s = lock(&state)?;
    // صفوف «بيع» مابتطلعش في التصدير خالص
    baseet_core::xlsx::export_account(&s.db, &from, &to, &path)?;
    // ونفس المحتوى كمان PDF على A4 وصورة PNG على قد الجدول، جنب ملف Excel.
    // سطر الحالة قصير وبلا مسارات: المستخدم اختار المجلد بنفسه في نافذة الحفظ،
    // والمسارات الطويلة كانت بتتلخبط مع العربي في سطر واحد.
    match baseet_core::render::export_pdf_png(&s.db, &from, &to, &path) {
        Ok(_) => Ok("تم التصدير".to_string()),
        Err(e) => Err(format!("فشل التصدير: تعذّر إنشاء PDF أو الصورة: {}", e)),
    }
}

#[tauri::command]
fn db_export(state: State<AppState>) -> Result<String, String> {
    require_admin(&state)?;
    // التصدير من الإعدادات هو اللي بيفتح شرط «صدّر قبل التهيئة»
    let _ = &state;
    let Some(path) = with_dir(
        rfd::FileDialog::new()
            .set_title("تصدير قاعدة البيانات")
            .set_file_name(baseet_core::paths::db_backup_name())
            .add_filter("SQLite", &["db", "sqlite", "sqlite3"]),
        true,
    )
    .save_file()
    else {
        return Ok(String::new()); // المستخدم ألغى
    };
    remember_dir(true, &path);
    let mut s = lock(&state)?;
    s.db_export_for_reset(&path)?;
    Ok("تم التصدير".to_string())
}

#[tauri::command]
fn db_import(state: State<AppState>) -> Result<String, String> {
    require_admin(&state)?;
    let Some(path) = with_dir(
        rfd::FileDialog::new()
            .set_title("استيراد قاعدة بيانات")
            .add_filter("SQLite", &["db", "sqlite", "sqlite3"]),
        false,
    )
    .pick_file()
    else {
        return Ok(String::new());
    };
    remember_dir(false, &path);
    let sure = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title("استيراد قاعدة بيانات")
        .set_description("سيتم استبدال كل البيانات الحالية ببيانات الملف المختار. هل تريد المتابعة؟")
        .set_buttons(rfd::MessageButtons::YesNo)
        .show();
    if sure != rfd::MessageDialogResult::Yes {
        return Ok(String::new());
    }
    let mut s = lock(&state)?;
    s.db_import(&path)
}

// ---------- الإعدادات: ملف الأسماء والتهيئة ----------

#[tauri::command]
fn names_export(state: State<AppState>) -> Result<String, String> {
    require_admin(&state)?;
    let Some(path) = with_dir(
        rfd::FileDialog::new()
            .set_title("تصدير الأسماء")
            .set_file_name("أسماء الأصناف والحسابات والخزائن.json")
            .add_filter("JSON", &["json"]),
        true,
    )
    .save_file()
    else {
        return Ok(String::new());
    };
    remember_dir(true, &path);
    let file = {
        let mut s = lock(&state)?;
        let f = s.export_names()?;
        s.names_exported();
        f
    };
    let text =
        serde_json::to_string_pretty(&file).map_err(|e| format!("تعذّر تجهيز الملف: {}", e))?;
    std::fs::write(&path, text).map_err(|e| format!("تعذّر حفظ الملف: {}", e))?;
    Ok("تم التصدير".to_string())
}

#[tauri::command]
fn names_import(state: State<AppState>) -> Result<String, String> {
    require_admin(&state)?;
    let Some(path) = with_dir(
        rfd::FileDialog::new()
            .set_title("استيراد الأسماء")
            .add_filter("JSON", &["json"]),
        false,
    )
    .pick_file()
    else {
        return Ok(String::new());
    };
    remember_dir(false, &path);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("تعذّر قراءة الملف: {}", e))?;
    let file: baseet_core::settings::NamesFile = serde_json::from_str(&text)
        .map_err(|_| "الملف ليس بصيغة الأسماء المتوقعة (JSON)".to_string())?;
    let mut s = lock(&state)?;
    s.import_names(&file)
}

// حالة التهيئة: هل الأسماء وقاعدة البيانات اتصدّروا؟
#[tauri::command]
fn reset_state(state: State<AppState>) -> Result<Vec<bool>, String> {
    let s = lock(&state)?;
    Ok(vec![s.reset_names_done, s.reset_db_done])
}

#[tauri::command]
fn db_reset(state: State<AppState>) -> Result<String, String> {
    require_admin(&state)?;
    let sure = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title("تهيئة البرنامج")
        .set_description(
            "سيتم مسح كل الأصناف والحسابات والخزائن والفواتير والحركات والبدء من جديد. هل أنت متأكد؟",
        )
        .set_buttons(rfd::MessageButtons::YesNo)
        .show();
    if sure != rfd::MessageDialogResult::Yes {
        return Ok(String::new());
    }
    let mut s = lock(&state)?;
    s.db_reset()?;
    Ok("تمت التهيئة: البرنامج يبدأ الآن من جديد".to_string())
}

// ---------- تحديث البرنامج: حزمة ملفات جاهزة (مفيش Rust ولا build على جهازه) ----------

#[tauri::command]
fn update_run(app: tauri::AppHandle, state: State<AppState>) -> Result<String, String> {
    require_admin(&state)?;
    let Some(picked) = rfd::FileDialog::new()
        .set_title("ملف التحديث")
        .add_filter("حزمة التحديث", &["zip"])
        .add_filter("توقيع الحزمة", &["sig"])
        .pick_file()
    else {
        return Ok(String::new()); // المستخدم ألغى
    };

    // التوقيع بيتأكد الأول، قبل فك الحزمة وقبل أي ملف يتغيّر:
    // حزمة من غير توقيع أو بتوقيع مفتاح تاني بتترفض هنا وخلاص.
    let zip = baseet_core::signing::check_picked(&picked)?;

    let app_dir = baseet_core::update::exe_dir().ok_or("تعذّر تحديد مجلد البرنامج")?;
    let exe_name = std::env::current_exe()
        .ok()
        .and_then(|e| e.file_name().map(|n| n.to_string_lossy().to_string()))
        .ok_or("تعذّر تحديد ملف التشغيل")?;

    let staging = std::env::temp_dir().join("baseet_update_staging");
    let pkg = baseet_core::update::read_package(&zip, &staging)?;
    let files = baseet_core::update::plan_package(&app_dir, &pkg)?;

    let mut list = String::new();
    for (_, rel) in files.iter().take(20) {
        list.push_str("- ");
        list.push_str(rel);
        list.push('\n');
    }
    if files.len() > 20 {
        list.push_str(&format!("... و{} ملف آخر\n", files.len() - 20));
    }
    let ver = if pkg.version.is_empty() {
        String::new()
    } else {
        format!("الإصدار الجديد: {}\n\n", pkg.version)
    };
    let sure = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Info)
        .set_title("تحديث البرنامج")
        .set_description(format!(
            "{}الملفات التي ستتغير ({}):\n\n{}\nسيُغلق البرنامج ويُفتح تلقائيًا. عند حدوث مشكلة يعود كل شيء كما كان.\n\nهل تريد المتابعة؟",
            ver,
            files.len(),
            list
        ))
        .set_buttons(rfd::MessageButtons::YesNo)
        .show();
    if sure != rfd::MessageDialogResult::Yes {
        return Ok(String::new());
    }

    // نسيب البيانات قبل ما نستبدل ملف التشغيل
    drop(lock(&state)?);
    let backup = baseet_core::update::apply_package(&app_dir, &files, &exe_name)?;

    // تشغيل النسخة الجديدة، وبعدين نقفل القديمة.
    // BASEET_UPDATE_START بيقول للنسخة الجديدة تستنى القفل بدل ما تقفل
    // برسالة «البرنامج مفتوح بالفعل» وهي بتستنى القديمة تخرج.
    let start = || {
        std::process::Command::new(app_dir.join(&exe_name))
            .env(baseet_core::single::UPDATE_WAIT_ENV, "1")
            .spawn()
    };
    match start() {
        Ok(mut child) => {
            // لو النسخة الجديدة وقعت في أول لحظتين، نرجّع القديمة بدل ما نسيب
            // المستخدم من غير برنامج شغال
            let mut died = None;
            for _ in 0..20 {
                std::thread::sleep(std::time::Duration::from_millis(100));
                match child.try_wait() {
                    // أي خروج في أول لحظتين معناه إن البرنامج مش شغال: نرجّع القديمة
                    Ok(Some(status)) => {
                        died = Some(format!("{:?}", status));
                        break;
                    }
                    Ok(None) => {}
                    Err(_) => break,
                }
            }
            if let Some(why) = died {
                let _ = backup.rollback();
                let _ = start(); // نرجّع تشغيل النسخة القديمة اللي رجعت مكانها
                app.exit(0);
                return Err(format!(
                    "النسخة الجديدة ما اشتغلتش ({}), والملفات رجعت زي ما كانت والبرنامج فتح تاني.",
                    why
                ));
            }
            baseet_core::update::cleanup(&backup);
            app.exit(0);
            Ok(String::new())
        }
        Err(e) => {
            let _ = backup.rollback();
            Err(format!(
                "تغيّرت الملفات لكن تعذّر تشغيل النسخة الجديدة، فأُعيد كل شيء كما كان: {}",
                e
            ))
        }
    }
}

// ---------- الحسابان: المدير والعرض ----------

#[tauri::command]
fn auth_state(state: State<AppState>) -> Result<baseet_core::store::AuthStateDto, String> {
    Ok(lock(&state)?.auth_state())
}

#[tauri::command]
fn auth_setup(state: State<AppState>, password: String) -> Result<(), String> {
    lock(&state)?.auth_setup(&password)?;
    // أول تشغيل: اللي عيّن كلمة المرور هو المدير، فالجلسة بتبقى جلسة مدير على طول
    if let Ok(mut slot) = state.1.lock() {
        *slot = Some(Role::Admin);
    }
    Ok(())
}

// بيرجع نوع الحساب اللي دخل: admin أو viewer
#[tauri::command]
fn auth_login(state: State<AppState>, account: String, password: String) -> Result<String, String> {
    let mut s = lock(&state)?;
    s.auth_login(&account, &password)?;
    // بداية جلسة العمل: نسخة من القاعدة عشان «لا» في نافذة الإغلاق ترجّع كل اللي اتعمل
    let _ = s.begin_session();
    // الدور بيتسجل هنا وبس، وكل أمر بيعدّل بيقارن عليه قبل ما ينفّذ
    let role = if account == "viewer" { Role::Viewer } else { Role::Admin };
    if let Ok(mut slot) = state.1.lock() {
        *slot = Some(role);
    }
    Ok(role.as_str().to_string())
}

// الدور اللي دخل بيه المستخدم. نافذة الدخول هي اللي بتسجّله، والنافذة الرئيسية
// بتسأل عليه أول ما تفتح عشان تعرف تبدأ على طول من غير شاشة دخول تانية.
#[tauri::command]
fn auth_role(state: State<AppState>) -> Option<String> {
    current_role(&state).map(|r| r.as_str().to_string())
}

// مقاسات نافذة الدخول: البطاقة 430×444 وحواليها 26 بكسل شفافة زي نافذة التثبيت،
// والكيبورد بيزوّد 160 (150 كيبورد + 10 مسافة). 496 = 444 + 52.
const LOGIN_MIN_H: f64 = 496.0;

// نافذة الدخول خلصت: النافذة الرئيسية تظهر ونافذة الدخول تتقفل.
// destroy مش close: close بيعدي على onCloseRequested اللي في الواجهة، والواجهة
// هناك شايفاها «إغلاق البرنامج» فتقفل البرنامج كله.
#[tauri::command]
fn login_done(app: tauri::AppHandle) {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.show();
        let _ = main.set_focus();
    }
    // النافذة الرئيسية بتقرا الدور بنفسها؛ الرسالة دي بس بتقولها «افتح»
    let _ = app.emit_to("main", "baseet-login", ());
    if let Some(login) = app.get_webview_window("login") {
        let _ = login.destroy();
    }
}

// طول نافذة الدخول. الشاشات التلاتة (الدخول، أول تشغيل، البرنامج مقفول) مش بنفس
// الطول، فالنافذة بتاخد طول المحتوى بالظبط — والدخول نفسه 496 زي الموك أب.
// الكيبورد بيفتح فالنافذة تطول 160 من تحت، والحركة ١٨ خطوة × ١٠ مللي = ١٨٠ مللي.
#[tauri::command]
fn login_height(app: tauri::AppHandle, height: f64, animate: bool) {
    let Some(win) = app.get_webview_window("login") else {
        return;
    };
    let target = height.max(LOGIN_MIN_H);
    std::thread::spawn(move || {
        let scale = win.scale_factor().unwrap_or(1.0);
        let (width, from) = match win.inner_size() {
            Ok(s) => {
                let l = s.to_logical::<f64>(scale);
                (l.width, l.height)
            }
            Err(_) => (482.0, LOGIN_MIN_H),
        };
        // تغيير فوري (شاشة أطول من غير حركة) أو حركة قصيرة
        if !animate || (from - target).abs() < 1.0 {
            let _ = win.set_size(tauri::LogicalSize::new(width, target));
            return;
        }
        let steps = 18;
        for i in 1..=steps {
            let t = i as f64 / steps as f64;
            // نفس إحساس الحركة اللي في الكيبورد: ease، من غير ارتداد
            let e = if t < 0.5 {
                2.0 * t * t
            } else {
                1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
            };
            let h = from + (target - from) * e;
            let _ = win.set_size(tauri::LogicalSize::new(width, h));
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    });
}

#[derive(serde::Serialize)]
struct SessionStateDto {
    work: bool,
    pending: bool,
}

// حالة الجلسة: فيه شغل؟ فيه تعديلات لسه معلقة؟
#[tauri::command]
fn session_state(state: State<AppState>) -> Result<SessionStateDto, String> {
    let (work, pending) = lock(&state)?.session_state();
    Ok(SessionStateDto { work, pending })
}

// ترجيع كل اللي اتعمل في الجلسة (من بعد الدخول)
#[tauri::command]
fn session_rollback(state: State<AppState>) -> Result<String, String> {
    require_admin(&state)?;
    let mut s = lock(&state)?;
    s.rollback_session()?;
    Ok("تم التراجع عن كل ما تم في هذه الجلسة".to_string())
}

#[tauri::command]
fn auth_set_password(
    state: State<AppState>,
    account: String,
    current: String,
    password: String,
) -> Result<(), String> {
    let is_admin = current_role(&state) == Some(Role::Admin);
    lock(&state)?.auth_set_password(&account, &current, &password, is_admin)
}

// زرار «إظهار الكيبورد»: بيفتح كيبورد ويندوز اللي على الشاشة
#[cfg(windows)]
fn windows_keyboard() -> Result<(), String> {
    use std::process::Command;
    if Command::new("osk.exe").spawn().is_ok() {
        return Ok(());
    }
    let tabtip = r"C:\Program Files\Common Files\microsoft shared\ink\TabTip.exe";
    if Command::new(tabtip).spawn().is_ok() {
        return Ok(());
    }
    Err("تعذّر فتح كيبورد ويندوز".to_string())
}

#[cfg(not(windows))]
fn windows_keyboard() -> Result<(), String> {
    Err("كيبورد ويندوز متاح على ويندوز بس".to_string())
}

#[tauri::command]
fn open_keyboard() -> Result<(), String> {
    windows_keyboard()
}

// ====================== مجلدات التصدير/الاستيراد ======================
// آخر مجلد استخدمه المستخدم بيتحفظ في ملف الإعدادات وبيتفتح عليه المرة الجاية.
fn with_dir(dlg: rfd::FileDialog, export: bool) -> rfd::FileDialog {
    let s = baseet_core::settings::load_settings();
    let dir = if export { s.export_dir } else { s.import_dir };
    match dir {
        Some(d) if !d.trim().is_empty() => dlg.set_directory(d),
        _ => dlg,
    }
}

fn remember_dir(export: bool, path: &std::path::Path) {
    if let Some(dir) = path.parent() {
        let mut s = baseet_core::settings::load_settings();
        let dir = dir.to_string_lossy().to_string();
        if export {
            s.export_dir = Some(dir);
        } else {
            s.import_dir = Some(dir);
        }
        let _ = baseet_core::settings::save_settings_file(&s);
    }
}

// إعدادات الواجهة: آخر مجلد تصدير/استيراد + الوضع الليلي
#[derive(serde::Serialize)]
struct SettingsDto {
    export_dir: Option<String>,
    import_dir: Option<String>,
    theme: Option<String>,
}

#[tauri::command]
fn settings_view() -> SettingsDto {
    let s = baseet_core::settings::load_settings();
    SettingsDto {
        export_dir: s.export_dir,
        import_dir: s.import_dir,
        theme: s.theme,
    }
}

// حفظ الوضع الليلي في ملف الإعدادات نفسه، عشان يفضل بعد ما البرنامج يتقفل
#[tauri::command]
fn theme_set(theme: String) -> Result<(), String> {
    let t = if theme == "dark" { "dark" } else { "light" };
    let mut s = baseet_core::settings::load_settings();
    s.theme = Some(t.to_string());
    baseet_core::settings::save_settings_file(&s)
}

// قفل نضيف لقاعدة البيانات قبل أي خروج: بيستنى صفر ثانية لو فيه عملية شغالة،
// ومبيرجعش خطأ أبدًا — الخروج بيتم زي ما هو حتى لو التفريغ فشل.
fn close_db_now(app: &tauri::AppHandle) {
    if let Some(st) = app.try_state::<AppState>() {
        if let Ok(mut guard) = st.0.try_lock() {
            guard.close_db();
        }
    }
}

// ====================== الإزالة ======================
// «بسيط» --uninstall: بيتشال من البرامج والميزات والاختصار وملف التشغيل،
// والبيانات بتفضل إلا لو المستخدم وافق صريح على مسحها.

fn run_uninstall() {
    let exe = std::env::current_exe().unwrap_or_default();
    let Some(dir) = exe.parent().map(|p| p.to_path_buf()) else {
        return;
    };
    if !baseet_core::install::is_installed_in(&exe) {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title("إزالة بسيط")
            .set_description("تتم الإزالة من النسخة المثبتة فقط.")
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
        return;
    }
    let sure = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title("إزالة بسيط")
        .set_description("سيُزال البرنامج والاختصار من سطح المكتب ومن «البرامج والميزات».")
        .set_buttons(rfd::MessageButtons::YesNo)
        .show();
    if sure != rfd::MessageDialogResult::Yes {
        return;
    }
    let keep = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title("بياناتك")
        .set_description(
            "هل تريد الاحتفاظ ببياناتك؟\n\n«نعم» = تبقى قاعدة البيانات والنسخ الاحتياطية والإعدادات في مجلد البرنامج.\n«لا» = تُحذف نهائيًا ولا يمكن استرجاعها.",
        )
        .set_buttons(rfd::MessageButtons::YesNo)
        .show();
    let keep_data = keep == rfd::MessageDialogResult::Yes;
    match baseet_core::install::remove_program(&dir, &exe, keep_data) {
        Ok(()) => {
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Info)
                .set_title("تمت الإزالة")
                .set_description(if keep_data {
                    "أُزيل البرنامج، وبقيت بياناتك في مكانها."
                } else {
                    "أُزيل البرنامج وبياناته."
                })
                .set_buttons(rfd::MessageButtons::Ok)
                .show();
        }
        Err(e) => {
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("تعذّرت الإزالة")
                .set_description(e.as_str())
                .set_buttons(rfd::MessageButtons::Ok)
                .show();
        }
    }
}

// X اللي على ركن بطاقة الدخول: بيقفل البرنامج
#[tauri::command]
fn app_close(app: tauri::AppHandle) {
    close_db_now(&app);
    app.exit(0);
}

fn main() {
    // الإزالة من «البرامج والميزات» بتيجي هنا قبل أي حاجة تانية
    if std::env::args().any(|a| a == "--uninstall") {
        run_uninstall();
        return;
    }
    // نسخة واحدة بس: القفل بيتاخد قبل فتح قاعدة البيانات، فالنسخة التانية
    // بتقفل على طول من غير ما تلمس الدفتر
    // _instance بيتساب حي لحد آخر main: القفل بيتفك لما البرنامج يقفل
    // لو البرنامج اتفتح من التحديث، القديمة لسه بتقفل: نستنى القفل بدل ما نقفل
    let update_start = baseet_core::single::started_by_update();
    let _instance = match if update_start {
        baseet_core::single::acquire_waiting(baseet_core::single::UPDATE_WAIT)
    } else {
        baseet_core::single::acquire()
    } {
        Some(lock) => lock,
        None => {
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Info)
                .set_title("بسيط")
                .set_description(baseet_core::single::BUSY_MESSAGE)
                .set_buttons(rfd::MessageButtons::Ok)
                .show();
            return;
        }
    };
    // الطبقة التانية: قفل حصري على ملف جوه مجلد البيانات نفسه، قبل فتح القاعدة
    let _data_lock = match if update_start {
        baseet_core::single::lock_data_dir_waiting(
            &baseet_core::paths::db_paths().dir,
            baseet_core::single::UPDATE_WAIT,
        )
    } else {
        baseet_core::single::lock_data_dir(&baseet_core::paths::db_paths().dir)
    } {
        Some(lock) => lock,
        None => {
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Info)
                .set_title("بسيط")
                .set_description(baseet_core::single::BUSY_MESSAGE)
                .set_buttons(rfd::MessageButtons::Ok)
                .show();
            return;
        }
    };
    let store = match Store::open() {
        Ok(s) => s,
        Err(e) => {
            // قاعدة البيانات مش قادرة تفتح/تتحفظ: نوقف ونقول السبب، مش نشتغل ونضيّع الشغل
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("تعذّر بدء البرنامج")
                .set_description(e.as_str())
                .set_buttons(rfd::MessageButtons::Ok)
                .show();
            std::process::exit(1);
        }
    };

    let result = tauri::Builder::default()
        .manage(AppState(Mutex::new(store), Mutex::new(None)))
        // قفل النافذة (X فوق أو Alt+F4) قبل ما البرنامج يخرج
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                // نافذة الدخول بتتقفل لوحدها بعد الدخول؛ القاعدة بتتقفل مع الرئيسية بس
                if window.label() == "main" {
                    close_db_now(window.app_handle());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            lists, add_entry, rename_entry, reorder_entry, delete_entry, save_item, save_person, set_main_account,
            add_sub, set_sub_person, rename_sub, reorder_sub, delete_sub,
            inv_view, inv_note_hint, item_info, inv_add_line, inv_edit_line, inv_delete_line,
            inv_undo, inv_save, inv_clear, inv_delete, inv_go, inv_switch_kind, inv_seek, inv_seek_no,
            accounts_view, account_statement, set_sub_opening,
            statement, item_statement, tx_options, tx_detail, tx_defaults, tx_save_add, tx_save_transfer, tx_delete,
            voucher_options, voucher_detail, voucher_save, voucher_open_invoices,
            stock_view, undo_state, undo_run, recon_view, recon_toggle, recon_set_name, recon_set_amount,
            recon_set_field, recon_add, recon_remove,
            export_stock_xlsx, export_statement_xlsx, db_export, db_import,
            matching_open, matching_commit, matching_commit_opening, matching_service_item,
            names_export, names_import, reset_state, db_reset, update_run,
            backup_status, export_account_xlsx, app_version,
            auth_state, auth_setup, auth_login, auth_set_password, auth_role,
            login_done, login_height, open_keyboard, app_close,
            session_state, session_rollback,
            settings_view,
            theme_set
        ])
        .build(tauri::generate_context!());

    // أي خروج تاني (زرار الإغلاق في الكارت، خروج بعد التحديث، أي مسار)
    // بيمر من RunEvent::Exit — بنقفل القاعدة قبل ما العملية تتقفل.
    match result {
        Ok(app) => app.run(|app_handle, event| {
            if let tauri::RunEvent::Exit = event {
                close_db_now(app_handle);
            }
        }),
        Err(e) => {
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("تعذّر تشغيل النافذة")
                .set_description(e.to_string())
                .set_buttons(rfd::MessageButtons::Ok)
                .show();
        }
    }
}
