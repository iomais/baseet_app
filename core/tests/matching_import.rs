// اختبارات الاستيراد من matching: الملاحظات، التجميع، عدم التكرار، ومطابقة الإجمالي.

use sahl_core::matching::*;
use sahl_core::model::{Db, Invoice, Line, Named};

fn item(id: u32, name: &str, service: bool) -> Named {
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

fn db() -> Db {
    let mut db = Db::default();
    db.items.push(item(1, "خراف", false));
    db.items.push(item(2, "معز", false));
    db.items.push(item(3, "أبقار", false));
    db.items.push(item(4, "خدمات", true));
    db.next_item_id = 5;
    db
}

fn line(kind: &str, qty: &str, price: &str, total: &str, note: &str, account: u32, sub: u32) -> ImportLine {
    ImportLine {
        key: String::new(),
        date: String::new(),
        kind: kind.to_string(),
        qty: qty.to_string(),
        price: price.to_string(),
        total: total.to_string(),
        note: note.to_string(),
        account,
        sub,
    }
}

const FILE: &str = r#"{
 "version": 1,
 "customers": [
  {"id": "c1", "name": "التاجر الأول", "rows": [
    {"date": "2026-09-22", "note": "ترحيل", "qty": 1, "cows": 0, "goats": 4, "sheep": 10,
     "price": 0, "total_override": 1000000, "paid": 1000000},
    {"date": "2026-09-22", "note": "", "qty": 0, "cows": 0, "goats": 0, "sheep": 5, "price": 60000,
     "total_override": null, "paid": 0},
    {"date": "2026-09-23", "note": "", "qty": 0, "cows": 0, "goats": 0, "sheep": 3, "price": 60000,
     "total_override": null, "paid": 0},
    {"date": "2026-09-11", "note": "خدمة أسبوعية", "qty": 1, "cows": 0, "goats": 0, "sheep": 0,
     "price": 5000, "total_override": null, "paid": 0},
    {"date": "2026-09-12", "note": "", "qty": 0, "cows": 0, "goats": 0, "sheep": 0, "price": 0,
     "total_override": null, "paid": 0}
  ]},
  {"id": "c2", "name": "التاجر الثاني", "rows": [
    {"date": "2026-10-01", "note": "", "qty": 0, "cows": 1, "goats": 0, "sheep": 0, "price": 300000,
     "total_override": null, "paid": 0},
    {"date": null, "note": "دواء", "qty": 2, "cows": 0, "goats": 0, "sheep": 0, "price": 7000,
     "total_override": null, "paid": 0}
  ]}
 ]
}"#;

#[test]
fn preview_takes_new_rows_and_skips_carry_and_empty() {
    let file = parse_file(FILE).unwrap();
    let db = db();
    let p = build_preview(&db, "hesabat_data.json", &file, &[], "");

    // الترحيل (بيتعرض ومش بيتستورد) + 9 خراف + 17 خروف + خدمة + بقرة + دواء
    assert_eq!(p.rows.len(), 6);
    assert_eq!(p.rows.iter().filter(|r| !r.carry).count(), 5);
    assert_eq!(p.skipped_rows, 1);
    assert!(p.rows.iter().any(|r| r.carry));
    assert_eq!(p.total, 5.0 * 60000.0 + 3.0 * 60000.0 + 5000.0 + 300000.0 + 2.0 * 7000.0);
    // السطر اللي من غير تاريخ بياخد أول تاريخ معروف للتاجر
    let med = p.rows.iter().find(|r| r.note == "دواء").unwrap();
    assert_eq!(med.date, "2026-10-01");
}

#[test]
fn carry_rows_become_opening_stock() {
    let file = parse_file(FILE).unwrap();
    let p = build_preview(&db(), "f", &file, &[], "");
    // سطر الترحيل في الملف: 10 خراف و4 معز
    let sheep = p.opening.iter().find(|o| o.kind == "sheep").unwrap();
    let goats = p.opening.iter().find(|o| o.kind == "goats").unwrap();
    assert_eq!(sheep.qty, 10.0);
    assert_eq!(goats.qty, 4.0);
    assert!(p.opening.iter().all(|o| o.kind != "cows"));
}

#[test]
fn stock_counts_opening_balance() {
    let mut db = db();
    db.items[0].opening = 10.0; // خراف
    db.invoices.push(Invoice {
        kind: 0,
        no: 1,
        date: "2026-01-01".into(),
        account: None,
        sub: None,
        treasury: None,
        notes: String::new(),
        credit: false,
        lines: vec![Line { item: 1, qty: 5.0, price: 1000.0 }],
        saved: true,
    });
    db.invoices.push(Invoice {
        kind: 1,
        no: 1,
        date: "2026-01-02".into(),
        account: None,
        sub: None,
        treasury: None,
        notes: String::new(),
        credit: false,
        lines: vec![Line { item: 1, qty: 8.0, price: 0.0 }],
        saved: true,
    });
    // 10 افتتاحي + 5 شراء - 8 بيع = 7
    assert_eq!(sahl_core::invoice::stock(&db, 1), 7.0);
}

#[test]
fn second_import_has_nothing_new() {
    let file = parse_file(FILE).unwrap();
    let db = db();
    let p = build_preview(&db, "f", &file, &[], "");
    let seen: Vec<String> = p.rows.iter().map(|r| r.row_key.clone()).collect();
    let again = build_preview(&db, "f", &file, &seen, "2026-12-14 22:40");
    assert!(again.rows.is_empty());
    assert_eq!(again.last_import, "2026-12-14 22:40");
}

#[test]
fn notes_follow_agreed_format() {
    let lines = vec![
        line("sheep", "4", "78000", "312000", "", 0, 0),
        line("goats", "2", "40000", "80000", "", 0, 0),
        line("cows", "1", "430000", "430000", "", 0, 0),
    ];
    let groups = group_lines(&lines, 1, "").unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(group_notes(&groups[0]), "شراء 4 خـ * 78 + 2 مـ * 40 + 1 بـ * 430");
}

#[test]
fn each_day_gets_its_own_invoice() {
    let lines = vec![
        ImportLine { key: String::new(), date: "2026-11-01".into(), kind: "sheep".into(), qty: "4".into(), price: "78000".into(), total: "312000".into(), note: String::new(), account: 0, sub: 0 },
        ImportLine { key: String::new(), date: "2026-11-02".into(), kind: "sheep".into(), qty: "2".into(), price: "80000".into(), total: "160000".into(), note: String::new(), account: 0, sub: 0 },
        ImportLine { key: String::new(), date: "2026-11-01".into(), kind: "goats".into(), qty: "1".into(), price: "70000".into(), total: "70000".into(), note: String::new(), account: 0, sub: 0 },
    ];
    let groups = group_lines(&lines, 1, "").unwrap();
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].date, "2026-11-01");
    assert_eq!(group_plan(&groups[0]).len(), 2);
    assert_eq!(groups[1].date, "2026-11-02");
    assert_eq!(group_notes(&groups[0]), "شراء 4 خـ * 78 + 1 مـ * 70");
}

#[test]
fn slaughter_makes_a_zero_price_sale() {
    let day = SlaughterLine {
        key: "daily|2026-11-01".into(),
        date: "2026-11-01".into(),
        sheep: "20".into(),
        goats: "6".into(),
        cows: "0".into(),
        rice: "4".into(),
    };
    assert_eq!(slaughter_notes(&day).unwrap(), "بيع 20 خـ * 0 + 6 مـ * 0 + 4 رز * 0");
    assert_eq!(slaughter_plan(&day).unwrap().len(), 3);
    let empty = SlaughterLine { sheep: "0".into(), goats: "0".into(), cows: "0".into(), rice: "".into(), ..day };
    assert!(slaughter_plan(&empty).unwrap().is_empty());
}

#[test]
fn services_keep_their_name_and_price() {
    let lines = vec![
        line("sheep", "4", "78000", "312000", "", 0, 0),
        line("service", "1", "10000", "10000", "دواء", 0, 0),
        line("service", "2", "50500", "101000", "تذكرة", 0, 0),
    ];
    let groups = group_lines(&lines, 1, "").unwrap();
    assert_eq!(group_notes(&groups[0]), "شراء 4 خـ * 78 + دواء * 10 + 2 تذكرة * 50.5");
    let plan = group_plan(&groups[0]);
    // خراف + دواء + تذكرة القطار
    assert_eq!(plan.len(), 3);
    assert_eq!(plan[1].0, "دواء");
    assert!(plan[1].3);
}

#[test]
fn service_on_another_account_makes_its_own_group() {
    let lines = vec![
        line("sheep", "4", "78000", "312000", "", 0, 0),
        line("service", "1", "30000", "30000", "وقود", 7, 0),
        line("service", "1", "5000", "5000", "مستلزمات", 7, 0),
    ];
    let groups = group_lines(&lines, 1, "").unwrap();
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].account, 1); // الحساب الرئيسي الأول
    assert_eq!(groups[1].account, 7);
    assert_eq!(groups[1].services.len(), 2);
    // مجموع الفواتير = مجموع السطور
    let total: f64 = groups.iter().map(|g| group_plan(g).iter().map(|(_, q, p, _)| q * p).sum::<f64>()).sum();
    assert!((total - (312000.0 + 30000.0 + 5000.0)).abs() < 0.005);
}

#[test]
fn mixed_row_is_split_per_type() {
    let file = parse_file(
        r#"{"customers":[{"id":"c","name":"تاجر","rows":[
        {"date":"2026-12-01","note":"","qty":0,"cows":2,"goats":3,"sheep":5,"price":10000,
         "total_override":null,"paid":0}]}]}"#,
    )
    .unwrap();
    let p = build_preview(&db(), "f", &file, &[], "");
    assert_eq!(p.rows.len(), 3);
    assert_eq!(p.total, 10.0 * 10000.0);
}

// اختبار الملف الحقيقي: بيتشغّل بس لو حددنا مساره
//   SAHL_MATCHING_FILE=/path/hesabat_data.json cargo test --test matching_import -- --nocapture
#[test]
fn real_file_total_matches_matching() {
    let Ok(path) = std::env::var("SAHL_MATCHING_FILE") else {
        return;
    };
    let text = std::fs::read_to_string(&path).unwrap();
    let file = parse_file(&text).unwrap();
    let db = db();
    let p = build_preview(&db, &path, &file, &[], "");
    let lines: Vec<ImportLine> = p
        .rows
        .iter()
        .filter(|r| !r.carry)
        .map(|r| ImportLine {
            key: r.key.clone(),
            date: r.date.clone(),
            kind: r.kind.clone(),
            qty: r.qty.to_string(),
            price: r.price.to_string(),
            total: r.total.to_string(),
            note: r.note.clone(),
            account: 0,
            sub: 0,
        })
        .collect();
    let groups = group_lines(&lines, 1, "").unwrap();
    let mut total = 0.0;
    let mut count = 0;
    for g in &groups {
        for (_, qty, price, _) in group_plan(g) {
            total += qty * price;
            count += 1;
        }
        println!("فاتورة: حساب {} / فرعي {} | {}", g.account, g.sub, group_notes(g));
    }
    println!(
        "سطور جديدة: {} | سطور فاضية: {} | بنود: {} | مجموع matching: {} | إجمالي الفواتير: {}",
        p.rows.len(),
        p.skipped_rows,
        count,
        p.total_text,
        sahl_core::text::fmt_money(total)
    );
    assert!((total - p.total).abs() < 0.005, "الإجمالي مش مطابق: {} ≠ {}", total, p.total);
    assert!(p.total > 0.0);

    // الرصيد الافتتاحي من سطور الترحيل + كل حركة (شراء/بيع) بالترتيب: لازم ما يبقاش سالب
    let mut opening = std::collections::HashMap::new();
    for o in &p.opening {
        opening.insert(o.kind.clone(), o.qty);
    }
    let mut events: Vec<(String, String, f64)> = Vec::new();
    for r in p.rows.iter().filter(|r| !r.carry) {
        events.push((r.date.clone(), r.kind.clone(), r.qty));
    }
    let mut sales = std::collections::HashMap::new();
    for d in &p.slaughter {
        for (kind, qty) in [("sheep", d.sheep), ("goats", d.goats), ("cows", d.cows)] {
            if qty > 0.0 {
                events.push((d.date.clone(), kind.to_string(), -qty));
                *sales.entry(kind.to_string()).or_insert(0.0) += qty;
            }
        }
    }
    // نفس اليوم: الشراء الأول وبعده البيع
    events.sort_by(|a, b| a.0.cmp(&b.0).then(b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal)));
    let mut balance = opening.clone();
    let mut worst: std::collections::HashMap<String, f64> = std::collections::HashMap::new();
    for (date, kind, delta) in events {
        let e = balance.entry(kind.clone()).or_insert(0.0);
        *e += delta;
        let w = worst.entry(kind.clone()).or_insert(f64::MAX);
        if *e < *w {
            *w = *e;
        }
        if *e < -0.0001 {
            println!("رصيد سالب: {} بتاريخ {} = {}", kind, date, e);
        }
    }
    for kind in ["sheep", "goats", "cows"] {
        println!(
            "{}: افتتاحي {} + شراء {} - بيع {} = {} (أقل رصيد وصل له: {})",
            kind,
            opening.get(kind).copied().unwrap_or(0.0),
            p.rows.iter().filter(|r| !r.carry && r.kind == kind).map(|r| r.qty).sum::<f64>(),
            sales.get(kind).copied().unwrap_or(0.0),
            balance.get(kind).copied().unwrap_or(0.0),
            worst.get(kind).copied().unwrap_or(0.0)
        );
        assert!(
            worst.get(kind).copied().unwrap_or(f64::MAX) >= -0.0001,
            "الرصيد وصل لتحت الصفر في {}",
            kind
        );
    }
}
