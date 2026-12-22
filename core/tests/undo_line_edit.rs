// اختبار: حذف صنف من فاتورة محفوظة في وضع التعديل لازم يدخل في سجل التراجع العام،
// وزر التراجع فوق يرجّع السطر. (الباج: السطور بتتعدل في جلسة الفاتورة مش في قاعدة
// البيانات، فكانت مش بتتسجل في سجل التراجع خالص وزر التراجع ما كانش شايفها.)

use std::fs;

use baseet_core::invoice::{InvoiceSave, InvoiceSaveLine};
use baseet_core::paths;
use baseet_core::store::Store;

#[test]
fn deleting_a_line_in_edit_mode_can_be_undone() {
    // قاعدة بيانات نضيفة جنب ملف الاختبار
    let dbp = paths::db_path();
    let dir = dbp.parent().expect("مجلد قاعدة البيانات").to_path_buf();
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let mut s = Store::open().unwrap();

    // صنف وحساب وخزينة
    let lists = s.add("items", "صنف أ").unwrap();
    let item = lists.items.last().unwrap().id;
    let la = s.add("accounts", "الحساب").unwrap();
    let acc = la.accounts.last().unwrap().id;
    let lt = s.add("treasuries", "درج النقدية").unwrap();
    let tre = lt.treasuries.last().unwrap().id;

    // فاتورة شراء بسطرين — بنفس مسار الشاشة: إضافة سطور ثم «حفظ الفاتورة»
    s.inv_add_line(item, "2".to_string(), "10".to_string()).unwrap();
    let v0 = s.inv_add_line(item, "1".to_string(), "5".to_string()).unwrap();
    let no = v0.no;
    let draft = s
        .inv_save(InvoiceSave {
            no,
            kind: 0,
            date: "2026-12-20".to_string(),
            account: acc,
            sub: 0,
            treasury: tre,
            notes: String::new(),
            credit: true,
            lines: vec![
                InvoiceSaveLine { item, qty: 2.0, price: 10.0 },
                InvoiceSaveLine { item, qty: 1.0, price: 5.0 },
            ],
        })
        .unwrap();
    // بعد الحفظ الشاشة بتفتح مسودة جديدة، فالفاتورة المحفوظة اللي قبلها
    // الفاتورة المحفوظة في مكانها في القائمة (المسودات بتتفتح معاها)
    let mut pos = None;
    for i in 0..(draft.pos as i32 + 2) {
        if let Ok(x) = s.inv_seek(i) {
            if x.saved && x.kind == 0 && x.no == no {
                pos = Some(i);
                break;
            }
        }
    }
    let pos = pos.expect("الفاتورة المحفوظة موجودة");
    let saved = s.inv_seek(pos).unwrap();
    assert!(saved.saved, "الفاتورة اتحفظت");
    assert_eq!(saved.lines.len(), 2, "الفاتورة المحفوظة فيها سطرين");

    // وضع التعديل: نحذف صنف
    let v = s.inv_delete_line(0).unwrap();
    assert_eq!(v.lines.len(), 1, "اتشال سطر واحد");

    // زر التراجع لازم يبقى شايف الحركة
    let st = s.undo_state();
    assert!(st.can, "زر التراجع لازم يتفعّل بعد حذف صنف");
    assert!(
        st.label.contains("حذف صنف"),
        "اسم الحركة لازم يقول حذف صنف، طلع: {}",
        st.label
    );

    // والتراجع يرجّع السطر
    let r = s.undo_run().unwrap();
    assert!(r.undone.contains("حذف صنف"), "التراجع رجّع: {}", r.undone);
    let after = s.inv_seek(pos).unwrap();
    assert_eq!(after.lines.len(), 2, "السطر رجع بعد التراجع");
}
