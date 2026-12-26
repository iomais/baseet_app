// استيراد matching لازم يكون «كل حاجة أو مفيش حاجة»:
// لو أي خطوة فشلت، الدفتر بيرجع زي ما كان بالظبط ومفيش فاتورة نصّية بتفضل.

use std::fs;
use std::path::PathBuf;

use baseet_core::matching::{ImportLine, SlaughterLine};
use baseet_core::model::{Db, Named};
use baseet_core::store::Store;

// متغير مجلد البرنامج على مستوى العملية كلها، فالاختبارين لازم يمشوا واحد ورا التاني
// (وإلا الاتنين بيفتحوا نفس قاعدة البيانات وواحد يقول «database is locked»)
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn tmp_app_dir(tag: &str) -> PathBuf {
    let mut d = std::env::temp_dir();
    d.push(format!("baseet-atomic-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn named(id: u32, name: &str, service: bool) -> Named {
    Named {
        id,
        name: name.to_string(),
        service,
        last_price: None,
        subs: vec![],
        person: None,
        opening: 0.0,
    }
}

fn seeded_store(tag: &str) -> Store {
    let dir = tmp_app_dir(tag);
    std::env::set_var("BASEET_APP_DIR", &dir);
    let mut st = Store::open().expect("فتح البرنامج على مجلد مؤقت");
    let db: &mut Db = &mut st.db;
    db.accounts.push(named(1, "الرئيس", false));
    db.main_account = Some(1);
    db.treasuries.push(named(1, "الخزينة", false));
    db.items.push(named(1, "خراف", false));
    db.items.push(named(2, "معز", false));
    db.items.push(named(3, "أبقار", false));
    db.items.push(named(4, "خدمات", true));
    db.next_item_id = 5;
    st
}

fn buy_line(qty: &str, price: &str) -> ImportLine {
    ImportLine {
        key: "buy|2026-12-20|1".to_string(),
        treasury: 0,
        no: 0,
        date: "2026-12-20".to_string(),
        orig_date: String::new(),
        kind: baseet_core::matching::KIND_SHEEP.to_string(),
        qty: qty.to_string(),
        price: price.to_string(),
        total: String::new(),
        note: String::new(),
        account: 1,
        sub: 0,
    }
}

fn bad_day() -> SlaughterLine {
    SlaughterLine {
        key: "sale|2026-12-21".to_string(),
        no: 0,
        date: "32/13/2026".to_string(), // تاريخ مستحيل
        sheep: "2".to_string(),
        goats: "0".to_string(),
        cows: "0".to_string(),
        rice: String::new(),
        orig_date: String::new(),
    }
}

#[test]
fn failed_import_restores_the_book() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut st = seeded_store("restore");
    let before = st.db.invoices.len();
    let undo_before = st.undo.len();

    let res = st
        .matching_commit(
            "2026-12-20",
            &[buy_line("5", "1000")],
            &[bad_day()],
            &[],
            "hesabat_backup_2026-12-20.json",
            None,
            Some(1),
            &[],
            std::path::Path::new("hesabat_backup_2026-12-20.json"),
        )
        ;
    let err = match res {
        Ok(_) => panic!("الاستيراد لازم يفشل"),
        Err(e) => e,
    };
    assert!(err.contains("تاريخ الذبح"), "{}", err);

    assert_eq!(st.db.invoices.len(), before, "فاتورة شراء اتضافت رغم فشل الاستيراد");
    assert_eq!(st.undo.len(), undo_before, "قايمة التراجع اتغيّرت");
}

#[test]
fn good_import_still_works() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let mut st = seeded_store("ok");
    let out = st
        .matching_commit(
            "2026-12-20",
            &[buy_line("5", "1000")],
            &[],
            &[],
            "hesabat_backup_2026-12-20.json",
            None,
            Some(1),
            &[],
            std::path::Path::new("hesabat_backup_2026-12-20.json"),
        )
        .expect("الاستيراد السليم لازم يعدّي");
    assert!(!out.invoices.is_empty(), "مفيش فواتير في النتيجة");
    assert!(st.db.invoices.iter().any(|i| i.kind == 0), "فاتورة الشراء مش موجودة");
}
