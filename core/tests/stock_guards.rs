// اختبار: منع المخزون السالب (الخزينة مش داخلة هنا — مسموح لها بالسالب).
use baseet_core::invoice::{check_sale_stock, save_checks};
use baseet_core::lists::save_item;
use baseet_core::model::{Db, Invoice, Line, Named};

fn named(id: u32, name: &str, service: bool, opening: f64) -> Named {
    Named {
        id,
        name: name.to_string(),
        service,
        last_price: None,
        subs: vec![],
        person: None,
        opening,
    }
}

fn invoice(kind: u8, saved: bool, item: u32, qty: f64) -> Invoice {
    Invoice {
        kind,
        no: 1,
        date: "2026-12-15".to_string(),
        account: Some(1),
        sub: None,
        treasury: Some(1),
        notes: String::new(),
        credit: false,
        lines: vec![Line { item, qty, price: 10.0 }],
        saved,
        draft: false,
    }
}

fn db_with_item(service: bool, opening: f64) -> Db {
    let mut db = Db::default();
    db.items.push(named(1, "تاجر أ", service, opening));
    db
}

// بيع أكبر من المتاح مرفوض وبيقول المتاح
#[test]
fn selling_more_than_available_is_refused() {
    let db = db_with_item(false, 3.0);
    let e = check_sale_stock(&db, 1, 5.0, 0.0).unwrap_err();
    assert!(e.contains("المتاح"), "{}", e);
    assert!(check_sale_stock(&db, 1, 3.0, 0.0).is_ok());
}

// الصنف الخدمي ملوش كمية، فبيتباع من غير رصيد
#[test]
fn service_item_has_no_quantity_limit() {
    let db = db_with_item(true, 0.0);
    assert!(check_sale_stock(&db, 1, 100.0, 0.0).is_ok());
}

// حفظ فاتورة بيع بتخلّي رصيد صنف سالب مرفوض
#[test]
fn saving_sale_that_goes_negative_is_refused() {
    let mut db = db_with_item(false, 0.0);
    db.accounts.push(named(1, "الرئيس", false, 0.0));
    db.treasuries.push(named(1, "درج", false, 0.0));
    db.invoices.push(invoice(1, false, 1, 2.0));
    let e = save_checks(&db, 0).unwrap_err();
    assert!(e.contains("سالب"), "{}", e);
}

// صنف خدمي رصيده سالب مينفعش يتحول لصنف بكمية
#[test]
fn service_item_with_negative_stock_cannot_become_stock_item() {
    let mut db = db_with_item(true, 0.0);
    db.invoices.push(invoice(1, true, 1, 4.0)); // رصيد = -4
    let e = save_item(&mut db, 1, "تاجر أ", false).unwrap_err();
    assert!(e.contains("سالب"), "{}", e);
    // ولو رصيده مش سالب يتحول عادي
    let mut db2 = db_with_item(true, 4.0);
    db2.invoices.push(invoice(1, true, 1, 4.0));
    assert!(save_item(&mut db2, 1, "تاجر أ", false).is_ok());
}

// ملخص شاشة المخزون بينبّه على الأصناف اللي رصيدها سالب
#[test]
fn stock_summary_warns_about_negative_balances() {
    use baseet_core::stock::stock_view;
    use baseet_core::text::parse_date;

    let mut db = Db::default();
    db.items.push(named(1, "تاجر أ", false, 0.0));
    db.items.push(named(2, "تاجر ب", false, 5.0));
    db.items.push(named(3, "خدمة", true, 0.0));
    db.invoices.push(invoice(1, true, 1, 3.0)); // رصيد تاجر أ = -3

    let from = parse_date("2026-12-01").unwrap();
    let to = parse_date("2026-12-31").unwrap();
    let (rows, summary) = stock_view(&db, from, to);
    assert_eq!(rows.len(), 2, "الأصناف الخدمية مش داخلة في المخزون");
    assert!(summary.contains("1 صنف رصيده سالب"), "{}", summary);

    // مفيش سالب: مفيش تنبيه
    let mut ok = Db::default();
    ok.items.push(named(1, "تاجر أ", false, 5.0));
    let (_, s2) = stock_view(&ok, from, to);
    assert!(!s2.contains("سالب"), "{}", s2);
}
