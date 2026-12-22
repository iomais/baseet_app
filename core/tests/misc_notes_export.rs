// تصدير الحصصة: حساب «نثريات» (أو فرع تحته) ملاحظاته ما تطلعش — الخانة تفضل فاضية
use baseet_core::model::{Db, Invoice, Line, Named};
use baseet_core::{render, xlsx};
use std::io::Read;

fn named(id: u32, name: &str) -> Named {
    Named { id, name: name.to_string(), service: false, last_price: None, subs: vec![], person: None, opening: 0.0 }
}

fn db() -> Db {
    let mut db = Db::default();
    db.treasuries.push(named(1, "درج النقدية"));
    db.treasuries.push(named(2, "خزينة البنك"));
    db.accounts.push(named(1, "الرئيس"));
    let mut misc = named(2, "نثريات");
    misc.subs.push(named(3, "مواصلات"));
    db.accounts.push(misc);
    db.accounts.push(named(4, "موردين"));
    db.main_account = Some(1);
    db.items.push(named(1, "أرز"));
    let inv = |no: u32, day: &str, acc: u32, sub: Option<u32>, notes: &str| Invoice {
        kind: 0,
        no,
        date: day.into(),
        account: Some(acc),
        sub,
        treasury: Some(1),
        notes: notes.into(),
        credit: false,
        lines: vec![Line { item: 1, qty: 1.0, price: 100.0 }],
        saved: true,
        draft: false,
    };
    db.invoices.push(inv(1, "2026-12-13", 2, None, "ملاحظة نثريات"));
    db.invoices.push(inv(2, "2026-12-14", 2, Some(3), "ملاحظة فرع نثريات"));
    db.invoices.push(inv(3, "2026-12-15", 4, None, "ملاحظة موردين"));
    db
}

fn shared_strings(p: &std::path::Path) -> String {
    let f = std::fs::File::open(p).unwrap();
    let mut zip = zip::ZipArchive::new(f).unwrap();
    let mut xml = String::new();
    zip.by_name("xl/sharedStrings.xml")
        .map(|mut s| {
            s.read_to_string(&mut xml).unwrap();
        })
        .ok();
    xml
}

#[test]
fn misc_account_notes_are_empty_in_export() {
    let dir = std::env::temp_dir().join("sahl_misc_notes");
    let _ = std::fs::create_dir_all(&dir);
    let p = dir.join("account.xlsx");
    let _ = std::fs::remove_file(&p);
    xlsx::export_account(&db(), "2026-12-01", "2026-12-31", &p).expect("account");
    let xml = shared_strings(&p);

    assert!(xml.contains("ملاحظة موردين"), "ملاحظات حساب عادي لازم تفضل موجودة");
    assert!(!xml.contains("ملاحظة نثريات"), "ملاحظات نثريات لازم تتفضّى");
    assert!(!xml.contains("ملاحظة فرع نثريات"), "فروع نثريات كمان بتتفضّى");

    // ونفس الصفوف بتغذي PDF والصورة، فنتأكد إن التلاتة اتولّدوا
    let (pdf, png) = render::export_pdf_png(&db(), "2026-12-01", "2026-12-31", &p).expect("pdf/png");
    assert!(pdf.exists() && png.exists());
    println!("OUT {} {} {}", p.display(), pdf.display(), png.display());
}
