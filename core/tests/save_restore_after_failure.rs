// اختبار: لو الحفظ فشل بعد ما الفاتورة اتحفظت في الذاكرة (الكتابة على القرص فشلت)،
// الفاتورة ترجع مكانها الأصلي غير محفوظة، والمسودة اللي الحفظ ضافها بتتشال،
// والمؤشر يرجع للفاتورة — مش لمسودة جديدة بنفس الرقم.
// (ملف اختبار لوحده: مسار البرنامج بيتحدد مرة واحدة في العملية.)

use std::fs;
use std::path::PathBuf;

use baseet_core::invoice::{InvoiceSave, InvoiceSaveLine};
use baseet_core::model::Named;
use baseet_core::store::Store;

fn tmp_app_dir(tag: &str) -> PathBuf {
    let mut d = std::env::temp_dir();
    d.push(format!("baseet-restore-{}-{}", tag, std::process::id()));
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
fn failed_save_puts_the_invoice_back_in_its_own_place() {
    let dir = tmp_app_dir("main");
    std::env::set_var("BASEET_APP_DIR", &dir);
    let mut st = Store::open().expect("فتح البرنامج على مجلد مؤقت");
    st.db.items.push(named(1, "صنف"));
    st.db.accounts.push(named(1, "الحساب"));
    st.db.treasuries.push(named(1, "درج النقدية"));
    st.db.main_account = Some(1);

    // المسودة اللي البرنامج بيعملها لوحده هي اللي بتتحفظ
    let idx = st
        .db
        .invoices
        .iter()
        .position(|i| i.kind == 0 && !i.saved)
        .expect("مسودة شراء");
    st.sess.kind = 0;
    st.sess.cur = idx;
    let cur_before = idx;
    let len_before = st.db.invoices.len();
    let before = st.db.invoices.get(cur_before).cloned();
    let no_before = st.db.invoices[cur_before].no;

    // الحفظ بيمشي في الذاكرة: الفاتورة بتتحفظ والمؤشر بيروح لمسودة جديدة
    let p = InvoiceSave {
        no: no_before,
        kind: 0,
        date: st.db.invoices[idx].date.clone(),
        account: 1,
        sub: 0,
        treasury: 1,
        notes: String::new(),
        credit: false,
        lines: vec![InvoiceSaveLine { item: 1, qty: 1.0, price: 100.0 }],
    };
    st.sess.apply_save_payload(&mut st.db, &p).expect("تطبيق الحفظ");
    st.sess.save(&mut st.db).expect("الحفظ");
    assert_ne!(st.sess.cur, cur_before, "الحفظ المفروض ينقل المؤشر لمسودة جديدة");
    assert!(st.db.invoices.len() > len_before, "مفيش مسودة اتضافت");

    // بعدها الكتابة على القرص فشلت: البرنامج بيرجّع الحالة
    st.restore_after_failed_save(cur_before, len_before, before);

    assert_eq!(st.db.invoices.len(), len_before, "المسودة الزيادة لسه موجودة");
    assert_eq!(st.sess.cur, cur_before, "المؤشر فضل على مسودة تانية");
    let inv = &st.db.invoices[cur_before];
    assert!(!inv.saved, "الفاتورة فضلت «محفوظة» في الذاكرة");
    assert_eq!(inv.no, no_before, "رقم الفاتورة اتغيّر");
    assert!(inv.lines.is_empty(), "السطور فضلت في الذاكرة");
    // أرقام الشراء والبيع مستقلة، فبنعدّ في نفس النوع بس
    let same_no = st.db.invoices.iter().filter(|i| i.no == no_before && i.kind == 0).count();
    assert_eq!(same_no, 1, "بقى فيه فاتورتين بنفس الرقم");
}
