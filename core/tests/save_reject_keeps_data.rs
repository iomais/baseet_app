// اختبار: الحفظ المرفوض ما بيسيبش الفاتورة معدّلة في الذاكرة، وأول حركة بعده
// ما بتكتبهاش على القرص ناقصة الحساب.

use std::fs;
use std::path::PathBuf;

use baseet_core::db::{load_db, open_db};
use baseet_core::invoice::{InvoiceSave, InvoiceSaveLine};
use baseet_core::model::{Db, Invoice, Line, Named};
use baseet_core::store::Store;

fn tmp_app_dir(tag: &str) -> PathBuf {
    let mut d = std::env::temp_dir();
    d.push(format!("baseet-reject-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn named(id: u32, name: &str) -> Named {
    Named {
        id,
        name: name.to_string(),
        service: false,
        last_price: None,
        subs: vec![],
        person: None,
        opening: 0.0,
    }
}

#[test]
fn rejected_save_is_not_written_by_the_next_action() {
    let dir = tmp_app_dir("main");
    std::env::set_var("BASEET_APP_DIR", &dir);
    let mut st = Store::open().expect("فتح البرنامج على مجلد مؤقت");
    st.db.items.push(named(1, "صنف"));
    st.db.accounts.push(named(1, "الحساب"));
    st.db.treasuries.push(named(1, "درج النقدية"));
    st.db.main_account = Some(1);
    st.db.invoices.push(Invoice {
        kind: 0,
        no: 5,
        date: "2026-12-10".to_string(),
        account: Some(1),
        sub: None,
        treasury: Some(1),
        notes: String::new(),
        credit: false,
        lines: vec![Line { item: 1, qty: 1.0, price: 100.0 }],
        saved: true,
        draft: false,
    });
    st.inv_seek_no(5).expect("فتح الفاتورة");

    // حفظ من غير حساب: بيترفض برسالة «اختر الحساب»
    let p = InvoiceSave {
        no: 5,
        kind: 0,
        date: "2026-12-10".to_string(),
        account: 0,
        sub: 0,
        treasury: 1,
        notes: "ملاحظة جديدة".to_string(),
        credit: false,
        lines: vec![InvoiceSaveLine { item: 1, qty: 2.0, price: 100.0 }],
    };
    let err = match st.inv_save(p) {
        Ok(_) => panic!("الحفظ من غير حساب لازم يترفض"),
        Err(e) => e,
    };
    assert!(err.contains("اختر الحساب"), "{}", err);

    // الذاكرة رجعت زي ما كانت بالظبط
    let inv = st.db.invoices.iter().find(|i| i.no == 5).expect("الفاتورة");
    assert_eq!(inv.account, Some(1), "الحساب اتمسح من الذاكرة");
    assert_eq!(inv.lines[0].qty, 1.0, "الكمية اتغيّرت رغم رفض الحفظ");
    assert_eq!(inv.notes, "", "الملاحظات اتغيّرت رغم رفض الحفظ");

    // أي حركة تانية بعد كده: مش بتكتب الفاتورة المرفوضة على القرص
    st.inv_add_line(1, "1".to_string(), "50".to_string())
        .expect("إضافة صنف بعد الحفظ المرفوض");

    let export = dir.join("check.db");
    st.db_export(&export).expect("تصدير للفحص");
    let conn = open_db(export.to_str().unwrap()).expect("فتح نسخة الفحص");
    let disk: Db = load_db(&conn).expect("قراءة نسخة الفحص");
    let on_disk = disk.invoices.iter().find(|i| i.no == 5).expect("الفاتورة على القرص");
    assert_eq!(on_disk.account, Some(1), "الفاتورة اتكتبت على القرص من غير حساب");
    assert_eq!(on_disk.notes, "", "ملاحظات الحفظ المرفوض اتكتبت على القرص");
}
