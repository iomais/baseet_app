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

// تصدير الحصحصة: ورقة واحدة فيها التلات أقسام بترتيبها، وكل جدول بيكتب كل الأعمدة
// الثمانية (حتى لو ملهوش بيانات في عمود)، وعرض كل عمود = أوسع قيمة بيحملها العمود
// ده في أي قسم على الورقة + مسافتين.
#[test]
fn account_sheet_keeps_all_eight_columns_and_fits_each_one() {
    use std::io::Read;
    let dir = std::env::temp_dir().join("sahl_xlsx_out");
    let _ = std::fs::create_dir_all(&dir);
    let p = dir.join("account_one_sheet.xlsx");
    let mut d = db();
    d.treasuries.push(named(2, "خزينة البنك"));
    // صنف اسمه طويل (30 حرف) عشان نتأكد إن عمود «اسم الصنف» بيتوسّع على قد أطول قيمة
    // في الورقة كلها، مش على قد أطول قيمة في قسم الخزينة بس
    let long_name = "خ".repeat(30);
    d.items.push(named(3, &long_name));
    d.invoices.push(Invoice {
        kind: 0, no: 3, date: "2026-12-16".into(), account: None, sub: None, treasury: Some(1),
        notes: "شراء".into(), credit: false,
        lines: vec![Line { item: 3, qty: 4.0, price: 100.0 }], saved: true, draft: false,
    });
    xlsx::export_account(&d, "2026-12-01", "2026-12-31", &p).expect("account");

    let f = std::fs::File::open(&p).unwrap();
    let mut zip = zip::ZipArchive::new(f).unwrap();

    // ورقة واحدة بس
    let mut wb = String::new();
    zip.by_name("xl/workbook.xml").unwrap().read_to_string(&mut wb).unwrap();
    assert_eq!(wb.matches("<sheet ").count(), 1, "الملف ورقة واحدة");
    assert!(wb.contains("تصدير الحساب"));

    // نلاقي صف عنوان جدول المخزن من نص «اسم الصنف» جوه sharedStrings
    let mut ss = String::new();
    zip.by_name("xl/sharedStrings.xml").unwrap().read_to_string(&mut ss).unwrap();
    let strings: Vec<&str> = ss.split("<si>").skip(1).collect();
    let head_idx = strings
        .iter()
        .position(|s| s.contains("اسم الصنف"))
        .expect("عنوان جدول المخزن");
    let needle = format!("<v>{}</v>", head_idx);

    let mut sheet = String::new();
    zip.by_name("xl/worksheets/sheet1.xml").unwrap().read_to_string(&mut sheet).unwrap();
    let rows: Vec<&str> = sheet.split("<row ").skip(1).collect();
    let hdr = rows
        .iter()
        .position(|r| r.contains("t=\"s\"") && r.contains(&needle))
        .expect("صف عنوان المخزن");

    // صفوف المخزن (العنوان + البيانات): كلها 8 أعمدة A..H زي جدول الخزينة،
    // والأعمدة اللي ملهاش بيانات (الحساب والملاحظات) بتتكتب فاضية مش بتتشال
    let mut seen = 0;
    let mut prev: Option<u32> = None;
    for r in rows.iter().skip(hdr) {
        let n: u32 = r
            .split("r=\"")
            .nth(1)
            .and_then(|s| s.split('"').next())
            .and_then(|s| s.parse().ok())
            .expect("رقم الصف");
        if let Some(pv) = prev {
            if n != pv + 1 {
                break; // خلص جدول المخزن (بعد سطر فاضي بيبدأ قسم الخزينة البنك)
            }
        }
        prev = Some(n);
        let cells: Vec<&str> = r.split("<c ").skip(1).collect();
        if cells.is_empty() {
            break;
        }
        let cols: Vec<char> = cells
            .iter()
            .filter_map(|c| c.split("r=\"").nth(1).and_then(|s| s.chars().next()))
            .collect();
        assert_eq!(cols, vec!['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H'], "صف {} مش 8 أعمدة", n);
        seen += 1;
    }
    assert!(seen >= 4, "صف العنوان + صفوف المخزن: {}", seen);

    // شريط عنوان جدول المخزن بيمتد على عرض الجدول كله زي الأول
    assert!(sheet.contains("<mergeCell ref=\"A10:H10\""), "شريط عنوان المخزن بعرض الجدول");

    // عروض الأعمدة: 8 أعمدة، وكل عرض = أوسع قيمة + 2
    // rust_xlsxwriter بيلم الأعمدة اللي بنفس العرض في <col min max>، فنفردها عمود عمود
    let mut widths: Vec<f64> = Vec::new();
    let mut by_col: std::collections::BTreeMap<u32, f64> = std::collections::BTreeMap::new();
    for part in sheet.split("<col ").skip(1) {
        let tag = part.split('>').next().unwrap_or("");
        let attr = |k: &str| -> Option<f64> {
            tag.split(&format!("{}=\"", k)).nth(1)?.split('"').next()?.parse::<f64>().ok()
        };
        if let (Some(min), Some(max), Some(w)) = (attr("min"), attr("max"), attr("width")) {
            for c in (min as u32)..=(max as u32) {
                by_col.insert(c, w);
            }
        }
    }
    widths.extend(by_col.values().cloned());
    assert_eq!(widths.len(), 8, "عروض الأعمدة: {:?}", widths);
    // عرض العمود بالبكسل = العرض*7 + 5 (زي إكسل)، ولازم يكون على قد النص الحقيقي
    // بخط الخلية + هامش صغير متساوي على الجهتين (3 بكسل لكل جهة)
    let px = |i: usize| widths[i] * 7.0 + 5.0;
    let name_px = sahl_core::fontmetrics::width_px(&long_name, 12.0, false);
    assert!(
        px(1) >= name_px + 4.0,
        "عمود اسم الصنف أضيق من الاسم الطويل: {} مقابل {}",
        px(1),
        name_px
    );
    assert!(
        px(1) <= name_px + 9.0,
        "عمود اسم الصنف أوسع من الاسم الطويل + الهامش: {} مقابل {}",
        px(1),
        name_px
    );
}
