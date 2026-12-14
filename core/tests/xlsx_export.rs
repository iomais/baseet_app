// اختبار تصدير Excel: حركة الخزينة وحركة المخزن
use sahl_core::model::{Db, Invoice, Line, Named, TreasuryTx};
use sahl_core::xlsx;

fn named(id: u32, name: &str) -> Named {
    Named { id, name: name.to_string(), service: false, last_price: None, subs: vec![], person: None, opening: 0.0 }
}

fn db() -> Db {
    let mut db = Db::default();
    db.treasuries.push(named(1, "درج النقدية"));
    db.items.push(named(1, "خراف"));
    db.items.push(named(2, "أرز"));
    db.invoices.push(Invoice {
        kind: 0, no: 1, date: "2026-12-13".into(), account: None, sub: None, treasury: Some(1),
        notes: "شراء خراف".into(), credit: false,
        lines: vec![Line { item: 1, qty: 2.0, price: 1200.0 }], saved: true,
    });
    db.invoices.push(Invoice {
        kind: 1, no: 2, date: "2026-12-14".into(), account: None, sub: None, treasury: Some(1),
        notes: "بيع أرز".into(), credit: false,
        lines: vec![Line { item: 2, qty: 3.0, price: 150.0 }], saved: true,
    });
    db.transactions.push(TreasuryTx { no: 1, date: "2026-12-15".into(), from: None, to: 1, amount: 5000.0, notes: "إيداع".into() });
    db
}

#[test]
fn export_treasury_and_stock() {
    let dir = std::env::temp_dir().join("sahl_xlsx_out");
    let _ = std::fs::create_dir_all(&dir);
    let p1 = dir.join("treasury.xlsx");
    let p2 = dir.join("stock.xlsx");
    xlsx::export_statement(&db(), 1, "2026-12-01", "2026-12-31", &p1).expect("treasury");
    xlsx::export_stock(&db(), "2026-12-01", "2026-12-31", &p2).expect("stock");
    assert!(p1.exists() && p2.exists());
    println!("OUT {} {}", p1.display(), p2.display());
}
