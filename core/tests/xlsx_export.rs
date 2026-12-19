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
        lines: vec![Line { item: 1, qty: 2.0, price: 1200.0 }], saved: true, draft: false,
    });
    db.invoices.push(Invoice {
        kind: 1, no: 2, date: "2026-12-14".into(), account: None, sub: None, treasury: Some(1),
        notes: "بيع أرز".into(), credit: false,
        lines: vec![Line { item: 2, qty: 3.0, price: 150.0 }], saved: true, draft: false,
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

// تصدير الحصحصة: ملف واحد فيه التلات أقسام بالترتيب والشكل المطلوب
#[test]
fn export_account_has_three_sections() {
    use std::io::Read;
    let dir = std::env::temp_dir().join("sahl_xlsx_out");
    let _ = std::fs::create_dir_all(&dir);
    let p = dir.join("account.xlsx");
    let mut d = db();
    d.treasuries.push(named(2, "خزينة البنك"));
    xlsx::export_account(&d, "2026-12-01", "2026-12-31", &p).expect("account");
    assert!(p.exists());

    // نقرا محتوى الملف ونشوف العناوين والتواريخ بصيغة يوم/شهر/سنة من الشمال لليمين
    let f = std::fs::File::open(&p).unwrap();
    let mut zip = zip::ZipArchive::new(f).unwrap();
    let mut xml = String::new();
    zip.by_name("xl/sharedStrings.xml")
        .map(|mut s| { s.read_to_string(&mut xml).unwrap(); })
        .or_else(|_| {
            let mut s = String::new();
            zip.by_name("xl/worksheets/sheet1.xml").unwrap().read_to_string(&mut s).unwrap();
            xml = s;
            Ok::<(), zip::result::ZipError>(())
        })
        .ok();
    for want in ["حركة الخزينة", "تقرير حركة مخزن", "الخزينة: البنك"] {
        assert!(xml.contains(want), "ناقص: {} — {}", want, &xml.chars().take(300).collect::<String>());
    }
    assert!(xml.contains("\u{200E}01/12/2026"), "سطر التاريخ لازم يوم/شهر/سنة بعلامة LTR");
    let mut st = String::new();
    zip.by_name("xl/styles.xml").unwrap().read_to_string(&mut st).unwrap();
    assert!(
        st.contains("dd/mm/yyyy"),
        "تواريخ الجداول لازم بصيغة يوم/شهر/سنة (تنسيق تاريخ مخصص)"
    );
    println!("OUT {}", p.display());
}

// خطوط التصدير: عنوان الخزينة «justagain DIN» 26 عريض، وعناوين أقسام الحصحصة «justagain DIN» 19 عريض
#[test]
fn every_export_title_uses_din() {
    use std::io::Read;
    let dir = std::env::temp_dir().join("sahl_xlsx_out");
    let _ = std::fs::create_dir_all(&dir);
    let p1 = dir.join("t_din.xlsx");
    let p2 = dir.join("a_din.xlsx");
    let mut d = db();
    d.treasuries.push(named(2, "خزينة البنك"));
    xlsx::export_statement(&d, 1, "2026-12-01", "2026-12-31", &p1).expect("treasury");
    xlsx::export_account(&d, "2026-12-01", "2026-12-31", &p2).expect("account");

    let fonts = |path: &std::path::Path| -> Vec<(String, String, bool)> {
        let f = std::fs::File::open(path).unwrap();
        let mut zip = zip::ZipArchive::new(f).unwrap();
        let mut xml = String::new();
        zip.by_name("xl/styles.xml").unwrap().read_to_string(&mut xml).unwrap();
        let mut out = Vec::new();
        for chunk in xml.split("<font>").skip(1) {
            let name = chunk
                .split("<name val=\"")
                .nth(1)
                .and_then(|s| s.split('"').next())
                .unwrap_or("")
                .to_string();
            let size = chunk
                .split("<sz val=\"")
                .nth(1)
                .and_then(|s| s.split('"').next())
                .unwrap_or("")
                .to_string();
            out.push((name, size, chunk.contains("<b/>")));
        }
        out
    };

    let t_fonts = fonts(&p1);
    assert!(
        t_fonts.iter().any(|(n, sz, b)| n == "justagain DIN" && sz.starts_with("26") && *b),
        "عنوان تصدير الخزينة لازم «justagain DIN» 26 عريض: {:?}",
        t_fonts
    );
    let a_fonts = fonts(&p2);
    assert!(
        a_fonts.iter().any(|(n, sz, b)| n == "justagain DIN" && sz.starts_with("19") && *b),
        "عناوين أقسام الحصحصة لازم «justagain DIN» 19 عريض زي الملف المرجعي: {:?}",
        a_fonts
    );
    assert!(
        !a_fonts.iter().any(|(n, _, _)| n == "Arial"),
        "مفيش أي خلية في الحصحصة بخط Arial بعد التعديل: {:?}",
        a_fonts
    );
    assert!(
        a_fonts.iter().any(|(n, sz, _)| n == "justagain Segoe UI" && sz.starts_with("9")),
        "بيانات الحصحصة لازم «justagain Segoe UI» 9 زي الملف المرجعي: {:?}",
        a_fonts
    );
}

// ألوان الثيم (نفس قواعد سكربت الأتمتة): شريط تاريخ، عناوين أقسام، رؤوس أعمدة،
// تظليل صفوف متبادل، عمود رصيد كريمي، إجمالي أخضر، حدود، ولون السالب.
#[test]
fn report_theme_colors_are_applied() {
    use std::io::Read;
    let dir = std::env::temp_dir().join("sahl_xlsx_out");
    let _ = std::fs::create_dir_all(&dir);
    let p = dir.join("a_theme.xlsx");
    let mut d = db();
    d.treasuries.push(named(2, "خزينة البنك"));
    xlsx::export_account(&d, "2026-12-01", "2026-12-31", &p).expect("account");

    let f = std::fs::File::open(&p).unwrap();
    let mut zip = zip::ZipArchive::new(f).unwrap();
    let mut st = String::new();
    zip.by_name("xl/styles.xml").unwrap().read_to_string(&mut st).unwrap();

    for (hex, label) in [
        ("FFE8EEF4", "تعبئة شريط التاريخ"),
        ("FF4A6B82", "تعبئة عناوين الأقسام"),
        ("FFDCE6EE", "تعبئة رؤوس الأعمدة"),
        ("FFF4F7FA", "تظليل الصفوف الزوجية"),
        ("FFFFF8E1", "تعبئة عمود الرصيد"),
        ("FFE4EEE7", "تعبئة صف الإجمالي"),
        ("FFCBD5DE", "لون الحدود"),
        ("FF2D3748", "لون النص"),
        ("FFB03A2E", "لون الأرقام السالبة"),
    ] {
        assert!(st.contains(hex), "ناقص {} ({})", label, hex);
    }
}

// خيار «إظهار صفوف بيع»: لما يتشال، صفوف البيع بتختفي من قسم حركة الخزينة بس.
#[test]
fn hide_buy_rows_in_account_export() {
    use std::io::Read;
    let dir = std::env::temp_dir().join("sahl_xlsx_out");
    let _ = std::fs::create_dir_all(&dir);
    let p1 = dir.join("a_buy_on.xlsx");
    let p2 = dir.join("a_buy_off.xlsx");
    let mut d = db();
    d.treasuries.push(named(2, "خزينة البنك"));
    xlsx::export_account_opts(&d, "2026-12-01", "2026-12-31", &p1, false).expect("on");
    xlsx::export_account_opts(&d, "2026-12-01", "2026-12-31", &p2, true).expect("off");

    let text = |path: &std::path::Path| -> String {
        let f = std::fs::File::open(path).unwrap();
        let mut zip = zip::ZipArchive::new(f).unwrap();
        let mut s = String::new();
        zip.by_name("xl/sharedStrings.xml").unwrap().read_to_string(&mut s).unwrap();
        s
    };
    assert!(text(&p1).contains("بيع"), "من غير الخيار صف البيع لازم يظهر");
    assert!(!text(&p2).contains("بيع"), "مع إخفاء البيع مفيش صف بيع في الملف");
}

// عروض الأعمدة: كل عمود على قد أطول نص جواه في الورقة اللي هو فيها.
// تقرير المخزن أرقامه صغيرة (كميات ورصيد)، فبقى في ورقة لوحده بعروض على قد محتواه،
// مش وارث عروض أعمدة الخزينة (مبالغ وتواريخ وملاحظات طويلة).
#[test]
fn stock_section_has_its_own_fitted_widths() {
    use std::io::Read;
    let dir = std::env::temp_dir().join("sahl_xlsx_out");
    let _ = std::fs::create_dir_all(&dir);
    let p = dir.join("account_widths.xlsx");
    let mut d = db();
    d.treasuries.push(named(2, "خزينة البنك"));
    xlsx::export_account(&d, "2026-12-01", "2026-12-31", &p).expect("account");

    let f = std::fs::File::open(&p).unwrap();
    let mut zip = zip::ZipArchive::new(f).unwrap();
    let mut wb = String::new();
    zip.by_name("xl/workbook.xml").unwrap().read_to_string(&mut wb).unwrap();
    assert!(wb.contains("حركة الخزينة"), "ورقة حركة الخزينة");
    assert!(wb.contains("حركة المخزن"), "ورقة حركة المخزن لوحدها");

    // عروض الأعمدة من ورقة المخزن
    let mut s2 = String::new();
    zip.by_name("xl/worksheets/sheet2.xml").unwrap().read_to_string(&mut s2).unwrap();
    let mut widths: Vec<f64> = Vec::new();
    for part in s2.split("<col ").skip(1) {
        let tag = part.split('>').next().unwrap_or("");
        if let Some(w) = tag.split("width=\"").nth(1) {
            if let Ok(v) = w.split('"').next().unwrap_or("").parse::<f64>() {
                widths.push(v);
            }
        }
    }
    assert!(!widths.is_empty(), "لازم يكون فيه عروض أعمدة محددة");
    let widest = widths.iter().cloned().fold(0.0f64, f64::max);
    assert!(widest <= 13.0, "أعرض عمود في ورقة المخزن لازم يكون صغير: {:?}", widths);

    // وورقة الخزينة فيها عمود الملاحظات الطويل (محتواه أطول من أي حاجة في المخزن)
    let mut s1 = String::new();
    zip.by_name("xl/worksheets/sheet1.xml").unwrap().read_to_string(&mut s1).unwrap();
    assert!(s1.contains("<col "), "عروض أعمدة الخزينة موجودة");
}
