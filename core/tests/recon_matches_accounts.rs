// اختبار: المركز المالي لازم يشوف الفواتير الآجلة والأرصدة الافتتاحية زي تبويب الحسابات.
// قبل كده كان بيجمع التحويلات بس، فالعميل اللي دفع كل حاجة كان يطلع ‎-٥٠٠ في المركز و٠ في التبويب.

use baseet_core::accounts::view;
use baseet_core::model::{Db, Invoice, Line, Named, PersonTx};
use baseet_core::recon::{sub_balance, totals};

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

fn db_with_credit_sale(opening: f64, paid: f64) -> Db {
    let mut db = Db::default();
    db.items.push(named(1, "صنف"));
    let mut acc = named(1, "العملاء");
    let mut sub = named(11, "عيسى");
    sub.opening = opening;
    acc.subs.push(sub);
    db.accounts.push(acc);
    db.treasuries.push(named(1, "درج النقدية"));
    db.invoices.push(Invoice {
        kind: 1,
        no: 1,
        date: "2026-12-01".to_string(),
        account: Some(1),
        sub: Some(11),
        treasury: None,
        notes: String::new(),
        credit: true,
        lines: vec![Line { item: 1, qty: 1.0, price: 500.0 }],
        saved: true,
        draft: false,
    });
    if paid > 0.0 {
        db.person_tx.push(PersonTx {
            no: 1,
            date: "2026-12-05".to_string(),
            from_acc: 1,
            from_sub: 11,
            to_acc: 0,
            to_sub: 0,
            from_tr: None,
            to_tr: Some(1),
            amount: paid,
            notes: String::new(),
            vkind: 1,
            vno: 1,
            allocs: Vec::new(),
        });
    }
    db
}

// آجل ٥٠٠ متسدد بالكامل: صفر في الاتنين
#[test]
fn fully_paid_credit_sale_is_zero_in_both() {
    let db = db_with_credit_sale(0.0, 500.0);
    assert_eq!(view(&db).net, 0.0, "تبويب الحسابات");
    assert_eq!(sub_balance(&db, 1, 11), 0.0, "المركز المالي");
}

// آجل ٥٠٠ لسه متسددش: ٥٠٠ في الاتنين
#[test]
fn unpaid_credit_sale_shows_in_both() {
    let db = db_with_credit_sale(0.0, 0.0);
    assert_eq!(view(&db).net, 500.0, "تبويب الحسابات");
    assert_eq!(sub_balance(&db, 1, 11), 500.0, "المركز المالي");
    assert_eq!(totals(&db).dues, 500.0, "المستحقات في المركز المالي");
}

// رصيد افتتاحي ‎-٣٠٠ (له) وفاتورة آجلة ٥٠٠: الصافي ٢٠٠ في الاتنين
#[test]
fn opening_balance_counts_in_both() {
    let db = db_with_credit_sale(-300.0, 0.0);
    assert_eq!(view(&db).net, 200.0, "تبويب الحسابات");
    assert_eq!(sub_balance(&db, 1, 11), 200.0, "المركز المالي");
}
