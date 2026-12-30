// اختبارات الاستيراد من matching: الملاحظات، التجميع، عدم التكرار، ومطابقة الإجمالي.

use baseet_core::matching::*;
use baseet_core::settings::SeenDay;
use baseet_core::model::{Db, Invoice, Line, Named};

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
        treasury: 0,
        no: 0,
        date: String::new(),
        orig_date: String::new(),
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
    let p = build_preview(&db, "hesabat_data.json", &file, &[], "", false, &[]);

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
    let p = build_preview(&db(), "f", &file, &[], "", false, &[]);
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
        draft: false,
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
        draft: false,
    });
    // 10 افتتاحي + 5 شراء - 8 بيع = 7
    assert_eq!(baseet_core::invoice::stock(&db, 1), 7.0);
}

#[test]
fn second_import_has_nothing_new() {
    let file = parse_file(FILE).unwrap();
    let db = db();
    let p = build_preview(&db, "f", &file, &[], "", false, &[]);
    // بصمة كل يوم اتستورد (اليوم + نوع الفاتورة)
    let seen: Vec<String> = p.rows.iter().map(|r| buy_day_key(&r.date)).collect();
    let again = build_preview(&db, "f", &file, &seen, "2026-12-14 22:40", false, &[]);
    assert!(again.rows.is_empty());
    assert_eq!(again.total, 0.0);
    assert!(again.ignored_days > 0);
    assert_eq!(again.last_import, "2026-12-14 22:40");
}

// اليوم اللي اتستورد بيتجاهل بالكامل حتى لو اتغيرت أرقامه
#[test]
fn imported_day_is_ignored_even_if_its_numbers_change() {
    let file = parse_file(FILE).unwrap();
    let db = db();
    let first = build_preview(&db, "f", &file, &[], "", false, &[]);
    let days: Vec<String> = first.rows.iter().map(|r| buy_day_key(&r.date)).collect();
    // نفس الأيام بس بكمية وسعر أعلى في يوم 22 سبتمبر
    let changed = parse_file(&FILE.replace("\"sheep\": 5, \"price\": 60000", "\"sheep\": 9, \"price\": 99000")).unwrap();
    let p = build_preview(&db, "f", &changed, &days, "2026-12-14 22:40", false, &[]);
    assert!(p.rows.is_empty(), "يوم قديم اتعرض تاني رغم إنه اتستورد");
    assert_eq!(p.total, 0.0);
}

// الأيام الجديدة بس هي اللي تظهر، والأيام القديمة تفضل متجاهلة
#[test]
fn only_new_days_show_up() {
    let file = parse_file(FILE).unwrap();
    let db = db();
    let seen = vec![buy_day_key("2026-09-22"), buy_day_key("2026-09-23")];
    let p = build_preview(&db, "f", &file, &seen, "2026-12-14 22:40", false, &[]);
    assert!(p.rows.iter().all(|r| r.date != "2026-09-22" && r.date != "2026-09-23"));
    assert!(p.rows.iter().any(|r| r.kind == KIND_SERVICE));
    assert!(p.rows.iter().any(|r| r.kind == KIND_COWS));
    assert_eq!(p.ignored_days, 2);
    assert!(p.new_days >= 2);
    // يوم الترحيل اللي اتستورد ما بيرجعش يتحسب رصيد افتتاحي تاني
    assert!(p.opening.is_empty());
}

// أيام الذبح بتتقارن باليوم برضه: اليوم المستورد بيتجاهل، والجديد بس هو اللي يظهر
#[test]
fn slaughter_days_are_skipped_by_day() {
    let file = parse_file(
        r#"{"customers":[],"daily":[
        {"date":"2026-11-01","sheep":20,"goats":6,"cows":0},
        {"date":"2026-11-02","sheep":5,"goats":0,"cows":0}]}"#,
    )
    .unwrap();
    let db = db();
    let p = build_preview(&db, "f", &file, &[], "", false, &[]);
    assert_eq!(p.slaughter.len(), 2);
    let seen = vec![sale_day_key("2026-11-01")];
    let p2 = build_preview(&db, "f", &file, &seen, "2026-12-14 22:40", false, &[]);
    assert_eq!(p2.slaughter.len(), 1);
    assert_eq!(p2.slaughter[0].date, "2026-11-02");
    assert_eq!(p2.ignored_slaughter, 1);
}

// البصمة المحفوظة بعد التأكيد = اليوم + نوع الفاتورة (والأيام المعدّلة كمان)
#[test]
fn seen_keys_use_day_and_type() {
    let mut l = line("sheep", "4", "78000", "312000", "", 0, 0);
    l.date = "2026-11-05".into();
    l.orig_date = "2026-11-01".into();
    let day = SlaughterLine {
        no: 0,
        key: String::new(),
        date: "2026-11-02".into(),
        orig_date: "2026-11-02".into(),
        sheep: "3".into(),
        goats: "0".into(),
        cows: "0".into(),
        rice: String::new(),
    };
    let opening = vec![OpeningLine { kind: "sheep".into(), qty: "10".into(), date: "2026-09-22".into() }];
    let keys = seen_keys(&[l], &[day], &opening);
    assert_eq!(keys.len(), 4);
    assert!(keys.contains(&"buy|2026-11-01".to_string()));
    assert!(keys.contains(&"buy|2026-11-05".to_string()));
    assert!(keys.contains(&"sale|2026-11-02".to_string()));
    assert!(keys.contains(&"buy|2026-09-22".to_string()));
}

#[test]
fn notes_follow_agreed_format() {
    let lines = vec![
        line("sheep", "4", "78000", "312000", "", 0, 0),
        line("goats", "2", "40000", "80000", "", 0, 0),
        line("cows", "1", "430000", "430000", "", 0, 0),
    ];
    let groups = group_lines(&lines, 1, "", 1).unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(group_notes(&groups[0]), "شراء 4 خـ * 78 + 2 مـ * 40 + 1 بـ * 430");
}

#[test]
fn each_day_gets_its_own_invoice() {
    let lines = vec![
        ImportLine { key: String::new(), date: "2026-11-01".into(), orig_date: String::new(), kind: "sheep".into(), qty: "4".into(), price: "78000".into(), total: "312000".into(), note: String::new(), account: 0, sub: 0, treasury: 0, no: 0 },
        ImportLine { key: String::new(), date: "2026-11-02".into(), orig_date: String::new(), kind: "sheep".into(), qty: "2".into(), price: "80000".into(), total: "160000".into(), note: String::new(), account: 0, sub: 0, treasury: 0, no: 0 },
        ImportLine { key: String::new(), date: "2026-11-01".into(), orig_date: String::new(), kind: "goats".into(), qty: "1".into(), price: "70000".into(), total: "70000".into(), note: String::new(), account: 0, sub: 0, treasury: 0, no: 0 },
    ];
    let groups = group_lines(&lines, 1, "", 1).unwrap();
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].date, "2026-11-01");
    assert_eq!(group_plan(&groups[0]).len(), 2);
    assert_eq!(groups[1].date, "2026-11-02");
    assert_eq!(group_notes(&groups[0]), "شراء 4 خـ * 78 + 1 مـ * 70");
}

#[test]
fn slaughter_makes_a_zero_price_sale() {
    let day = SlaughterLine {
        no: 0,
        key: "sale|2026-11-01".into(),
        date: "2026-11-01".into(),
        orig_date: "2026-11-01".into(),
        sheep: "20".into(),
        goats: "6".into(),
        cows: "0".into(),
        rice: "4".into(),
    };
    assert_eq!(slaughter_notes(&day).unwrap(), "ذبح 20 خـ + 6 مـ + 4ك أرز");
    assert_eq!(slaughter_plan(&day).unwrap().len(), 3);
    let empty = SlaughterLine { sheep: "0".into(), goats: "0".into(), cows: "0".into(), rice: "".into(), ..day };
    assert!(slaughter_plan(&empty).unwrap().is_empty());
}

// ملاحظات فاتورة البيع: الصيغة المختصرة المتفق عليها، من غير أي سعر ولا أصفار
#[test]
fn sale_note_lists_names_and_units_without_prices() {
    let day = SlaughterLine {
        no: 0,
        key: "sale|2026-12-14".into(),
        date: "2026-12-14".into(),
        orig_date: "2026-12-14".into(),
        sheep: "1".into(),
        goats: "1".into(),
        cows: "1".into(),
        rice: "50".into(),
    };
    assert_eq!(
        slaughter_notes(&day).unwrap(),
        "ذبح 1 خـ + 1 مـ + 1 بـ + 50ك أرز"
    );
}

// الفعل بحسب محتوى الفاتورة: فيها ذبائح = «ذبح»، ومن غير ذبائح = «توزيع»
#[test]
fn sale_note_verb_follows_the_invoice_content() {
    let day = |sheep: &str, goats: &str, cows: &str, rice: &str| SlaughterLine {
        key: "sale|2026-12-14".into(),
        date: "2026-12-14".into(),
        orig_date: "2026-12-14".into(),
        sheep: sheep.into(),
        goats: goats.into(),
        cows: cows.into(),
        rice: rice.into(),
        no: 0,
    };
    // ذبائح + رز: ذبح
    assert_eq!(slaughter_notes(&day("1", "1", "1", "50")).unwrap(), "ذبح 1 خـ + 1 مـ + 1 بـ + 50ك أرز");
    // الرز لوحده: توزيع
    assert_eq!(slaughter_notes(&day("0", "0", "0", "50")).unwrap(), "توزيع 50ك أرز");
    // المصاحف لوحدها: توزيع، وجمعها 1 مصحف / 2-10 مصاحف / 11 وطالع مصحف
    let mushaf = |q: f64| build_sale_note(&[("mushaf".to_string(), q)]);
    assert_eq!(mushaf(1.0), "توزيع 1 مصحف");
    assert_eq!(mushaf(2.0), "توزيع 2 مصاحف");
    assert_eq!(mushaf(5.0), "توزيع 5 مصاحف");
    assert_eq!(mushaf(10.0), "توزيع 10 مصاحف");
    assert_eq!(mushaf(11.0), "توزيع 11 مصحف");
    assert_eq!(mushaf(12.0), "توزيع 12 مصحف");
    assert_eq!(mushaf(50.0), "توزيع 50 مصحف");
    // مصاحف مع ذبيحة: الفعل ذبح
    let mixed = vec![("sheep".to_string(), 1.0), ("mushaf".to_string(), 2.0)];
    assert_eq!(build_sale_note(&mixed), "ذبح 1 خـ + 2 مصاحف");
}

#[test]
fn services_join_the_day_invoice() {
    let lines = vec![
        line("sheep", "4", "78000", "312000", "", 0, 0),
        line("service", "1", "10000", "10000", "دواء", 0, 0),
        line("service", "2", "50500", "101000", "تذكرة", 0, 0),
    ];
    let groups = group_lines(&lines, 1, "", 1).unwrap();
    // فاتورة واحدة لليوم: الحيوانات + بنود الخدمة جواها (اليوم + الحساب + الخزينة)
    assert_eq!(groups.len(), 1);
    assert_eq!(group_notes(&groups[0]), "شراء 4 خـ * 78 + دواء + تذكرة");
    assert_eq!(groups[0].service_count, 2);
    let plan = group_plan(&groups[0]);
    assert_eq!(plan.len(), 3);
    let svc: Vec<_> = plan.iter().filter(|p| p.3).collect();
    assert_eq!(svc.len(), 2);
    assert_eq!(svc[0].0, ITEM_SERVICE);
    assert_eq!(svc[0].1, 1.0);
    assert_eq!(svc[0].2, 10000.0);
    assert_eq!(svc[1].1, 2.0);
    assert_eq!(svc[1].2, 50500.0);
}

#[test]
fn service_on_another_account_makes_its_own_group() {
    let lines = vec![
        line("sheep", "4", "78000", "312000", "", 0, 0),
        line("service", "1", "30000", "30000", "وقود", 7, 0),
        line("service", "1", "5000", "5000", "مستلزمات", 7, 0),
    ];
    let groups = group_lines(&lines, 1, "", 1).unwrap();
    // الحيوانات على الرئيسي، وبنود الخدمة على الحساب 7 في فاتورة واحدة
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].account, 1);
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
    let p = build_preview(&db(), "f", &file, &[], "", false, &[]);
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
    let p = build_preview(&db, &path, &file, &[], "", false, &[]);
    let lines: Vec<ImportLine> = p
        .rows
        .iter()
        .filter(|r| !r.carry)
        .map(|r| ImportLine {
            key: r.key.clone(),
            date: r.date.clone(),
            orig_date: r.date.clone(),
            kind: r.kind.clone(),
            qty: r.qty.to_string(),
            price: r.price.to_string(),
            total: r.total.to_string(),
            note: r.note.clone(),
            account: 0,
            sub: 0, treasury: 0, no: 0
        })
        .collect();
    let groups = group_lines(&lines, 1, "", 1).unwrap();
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
        baseet_core::text::fmt_money(total)
    );
    assert!((total - p.total).abs() < 0.005, "الإجمالي مش مطابق: {} ≠ {}", total, p.total);
    assert!(p.total > 0.0);

    // لو استوردنا كل الأيام اللي في الملف، مفيش أي حاجة جديدة تظهر تاني
    let mut seen: Vec<String> = p.rows.iter().map(|r| buy_day_key(&r.date)).collect();
    seen.extend(p.slaughter.iter().map(|d| sale_day_key(&d.date)));
    let again = build_preview(&db, &path, &file, &seen, "2026-12-14 22:40", false, &[]);
    println!(
        "بعد استيراد كل الأيام: سطور {} | ذبح {} | افتتاحي {} | إجمالي {} | أيام اتجاهلت {}",
        again.rows.len(),
        again.slaughter.len(),
        again.opening.len(),
        again.total_text,
        again.ignored_days
    );
    assert!(again.rows.is_empty(), "رجعت سطور بعد استيراد كل الأيام");
    assert!(again.slaughter.is_empty(), "رجعت أيام ذبح بعد استيرادها");
    assert!(again.opening.is_empty(), "رجع رصيد افتتاحي بعد استيراده");
    assert_eq!(again.total, 0.0);

    // أول استيراد: رصيد افتتاحي بس، وقيمته = كل المشتريات − الذبح (محسوبة هنا مستقلة)
    let op = build_preview(&db, &path, &file, &[], "", true, &[]);
    let g = |k: &str| op.opening_balance.iter().find(|o| o.kind == k).unwrap().qty;
    // نفس معادلة matching: الافتتاحي + مشتريات in_summary − الذبح السنوي − الذبح اليومي
    let mut exp: std::collections::HashMap<&str, f64> = std::collections::HashMap::new();
    let base = file.opening.clone().unwrap_or_default();
    *exp.entry("sheep").or_insert(0.0) += base.sheep.unwrap_or(0.0);
    *exp.entry("goats").or_insert(0.0) += base.goats.unwrap_or(0.0);
    *exp.entry("cows").or_insert(0.0) += base.cows.unwrap_or(0.0);
    for c in &file.customers {
        if !c.in_summary {
            continue;
        }
        for r in &c.rows {
            *exp.entry("sheep").or_insert(0.0) += r.sheep.unwrap_or(0.0);
            *exp.entry("goats").or_insert(0.0) += r.goats.unwrap_or(0.0);
            *exp.entry("cows").or_insert(0.0) += r.cows.unwrap_or(0.0);
        }
    }
    for a in &file.annual {
        *exp.entry("sheep").or_insert(0.0) -= a.sheep.unwrap_or(0.0);
        *exp.entry("goats").or_insert(0.0) -= a.goats.unwrap_or(0.0);
        *exp.entry("cows").or_insert(0.0) -= a.cows.unwrap_or(0.0);
    }
    for d in &file.daily {
        *exp.entry("sheep").or_insert(0.0) -= d.sheep.unwrap_or(0.0);
        *exp.entry("goats").or_insert(0.0) -= d.goats.unwrap_or(0.0);
        *exp.entry("cows").or_insert(0.0) -= d.cows.unwrap_or(0.0);
    }
    println!(
        "الرصيد الافتتاحي: خرفان {} | معز {} | أبقار {} | رز {} | مصاحف {} | أيام {} — ولسه مفيش فواتير: {}",
        g("sheep"),
        g("goats"),
        g("cows"),
        g("rice"),
        g("mushaf"),
        op.opening_days,
        op.rows.is_empty() && op.slaughter.is_empty()
    );
    for k in ["sheep", "goats", "cows"] {
        assert!((g(k) - exp[k].max(0.0)).abs() < 0.001, "رصيد {} مش مطابق", k);
    }
    // أرصدة الخزائن من صفحة الملخص في الملف
    let trs = opening_treasury(&db, &file);
    println!(
        "أرصدة الخزائن: {}",
        trs.iter()
            .map(|t| format!("{} = {} (خزينة {})", t.label, t.amount_text, t.treasury))
            .collect::<Vec<_>>()
            .join(" | ")
    );
    let bank = trs.iter().find(|t| t.key == "bank").unwrap();
    assert_eq!(bank.amount, file.program_bank.unwrap_or(0.0));
    let cash = trs.iter().find(|t| t.key == "cash").unwrap();
    assert_eq!(cash.amount, file.program_cash.unwrap_or(0.0));

    // وبعد ما يتسجل، الاستيراد العادي مش بيلاقي أي يوم جديد
    let keys = all_day_keys(&file);
    let after = build_preview(&db, &path, &file, &keys, "", false, &[]);
    assert!(after.rows.is_empty() && after.slaughter.is_empty());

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

// ====================== أول استيراد: رصيد افتتاحي ======================

// أول استيراد والداتابيز فاضية: مفيش فواتير، كل اللي في الملف رصيد افتتاحي كميات بس
#[test]
fn first_import_gives_opening_balance_only() {
    let file = parse_file(FILE).unwrap();
    let p = build_preview(&db(), "f", &file, &[], "", true, &[]);
    assert!(p.first_import);
    assert!(p.rows.is_empty(), "أول استيراد المفروض ميعملش سطور فواتير");
    assert!(p.slaughter.is_empty());
    assert!(p.opening.is_empty());
    let get = |k: &str| p.opening_balance.iter().find(|o| o.kind == k).unwrap().qty;
    // 10 ترحيل + 5 + 3 خرفان، و4 معز، وبقرة واحدة، ومن غير رز ولا مصاحف
    assert_eq!(get("sheep"), 18.0);
    assert_eq!(get("goats"), 4.0);
    assert_eq!(get("cows"), 1.0);
    assert_eq!(get("rice"), 0.0);
    assert_eq!(get("mushaf"), 0.0);
    assert!(p.opening_days > 0);
    // الماشية موجودة في الأصناف التجريبية، والرز والمصاحف هيتضافوا
    let ex = |k: &str| p.opening_balance.iter().find(|o| o.kind == k).unwrap().existing;
    assert!(ex("sheep") && ex("cows"));
    assert!(!ex("rice") && !ex("mushaf"));
}

// الرصيد الافتتاحي = المشتريات − الذبح، والرز والمصاحف بتتحسب كميات
#[test]
fn opening_balance_subtracts_slaughter_and_counts_rice() {
    let file = parse_file(
        r#"{"customers":[{"id":"c1","name":"تاجر","rows":[
        {"date":"2026-11-01","note":"","qty":0,"cows":0,"goats":2,"sheep":10,"price":1000,"total_override":null,"paid":0},
        {"date":"2026-11-02","note":"أرز","qty":7,"cows":0,"goats":0,"sheep":0,"price":100,"total_override":null,"paid":0},
        {"date":"2026-11-03","note":"مصاحف","qty":3,"cows":0,"goats":0,"sheep":0,"price":50,"total_override":null,"paid":0}]}],
        "daily":[{"date":"2026-11-01","sheep":4,"goats":1,"cows":0}]}"#,
    )
    .unwrap();
    let p = build_preview(&db(), "f", &file, &[], "", true, &[]);
    let get = |k: &str| p.opening_balance.iter().find(|o| o.kind == k).unwrap().qty;
    assert_eq!(get("sheep"), 6.0);
    assert_eq!(get("goats"), 1.0);
    // الرز والمصاحف مش بيتاخدوا من الملف، بيتسألوا في النافذة
    assert_eq!(get("rice"), 0.0);
    assert_eq!(get("mushaf"), 0.0);
    let src = |k: &str| p.opening_balance.iter().find(|o| o.kind == k).unwrap().source.clone();
    assert_eq!(src("sheep"), "file");
    assert_eq!(src("rice"), "manual");
    assert_eq!(src("mushaf"), "manual");
}

// أرصدة الخزائن بتتقرا من صفحة الملخص: بنك البرنامج ونقدية البرنامج
#[test]
fn opening_balance_takes_bank_and_cash_from_summary() {
    let file = parse_file(
        r#"{"customers":[],"daily":[],"program_bank":250000,"program_cash":1000000}"#,
    )
    .unwrap();
    let mut db = Db::default();
    db.treasuries.push(item(1, "درج النقدية", false));
    db.treasuries.push(item(2, "خزينة البنك", false));
    let rows = opening_treasury(&db, &file);
    assert_eq!(rows.len(), 2);
    let bank = rows.iter().find(|r| r.key == "bank").unwrap();
    assert_eq!(bank.amount, 250000.0);
    assert_eq!(bank.treasury, 2, "بنك البرنامج يروح خزينة البنك");
    let cash = rows.iter().find(|r| r.key == "cash").unwrap();
    assert_eq!(cash.amount, 1000000.0);
    assert_eq!(cash.treasury, 1, "نقدية البرنامج تروح درج النقدية");
    // من غير خزينة بنك: مفيش اختيار افتراضي والواجهة تسأله
    let mut db2 = Db::default();
    db2.treasuries.push(item(1, "درج النقدية", false));
    let rows2 = opening_treasury(&db2, &file);
    assert_eq!(rows2.iter().find(|r| r.key == "bank").unwrap().treasury, 0);
}

// رصيد الخزينة الافتتاحي بيظهر في كشف الخزينة كرصيد سابق
#[test]
fn treasury_opening_shows_in_the_statement() {
    let mut db = Db::default();
    db.treasuries.push(item(1, "درج النقدية", false));
    db.treasuries[0].opening = 5000.0;
    let from = baseet_core::text::parse_date("2026-12-01").unwrap();
    let to = baseet_core::text::parse_date("2026-12-31").unwrap();
    let rows = baseet_core::treasury::statement_data(&db, 1, from, to);
    assert_eq!(rows[0].movement, "رصيد سابق");
    assert_eq!(rows[0].balance, Some(5000.0));
    // الرصيد السابق مش وارد ولا منصرف — بيتعرض كرصيد بس
    assert_eq!(rows[0].income, None);
    assert_eq!(rows[0].outgo, None);
    // من غير استيراد: تاريخه اليوم اللي قبل بداية الكشف
    assert_eq!(rows[0].date, "2026-11-30");
}

// اسم الحركة للتحويل حسب الاتجاه: بنك → درج = سحب، درج → بنك = إيداع، وأي حاجة تانية = تحويل
#[test]
fn transfer_names_follow_direction() {
    let mut db = Db::default();
    db.treasuries.push(item(1, "درج النقدية", false));
    db.treasuries.push(item(2, "خزينة البنك", false));
    db.treasuries.push(item(3, "خزينة تانية", false));
    db.transactions.push(baseet_core::model::TreasuryTx {
        no: 1,
        date: "2026-12-03".to_string(),
        from: Some(2),
        to: 1,
        amount: 500.0,
        notes: String::new(),
    });
    db.transactions.push(baseet_core::model::TreasuryTx {
        no: 2,
        date: "2026-12-04".to_string(),
        from: Some(1),
        to: 2,
        amount: 300.0,
        notes: String::new(),
    });
    assert_eq!(baseet_core::treasury::transfer_in_label(&db, 2, 1), "سحب");
    assert_eq!(baseet_core::treasury::transfer_in_label(&db, 1, 2), "إيداع");
    assert_eq!(baseet_core::treasury::transfer_out_label(&db, 1, 3), "تحويل");
    assert_eq!(baseet_core::treasury::transfer_out_label(&db, 2, 3), "تحويل");

    // في كشف درج النقدية: البنك → الدرج وارد باسم «سحب»، والدرج → البنك منصرف باسم «إيداع»
    let from = baseet_core::text::parse_date("2026-12-01").unwrap();
    let to = baseet_core::text::parse_date("2026-12-31").unwrap();
    let rows = baseet_core::treasury::statement_data(&db, 1, from, to);
    let withdraw = rows.iter().find(|r| r.movement == "سحب").expect("سطر السحب");
    assert_eq!(withdraw.income, Some(500.0));
    // الطرف اللي الفلوس بتخرج منه اسمه «تحويل» دايمًا، والمستقبِل هو اللي بياخد «سحب»/«إيداع»
    let out = rows.iter().find(|r| r.outgo == Some(300.0)).expect("سطر التحويل الخارج");
    assert_eq!(out.movement, "تحويل");
}

// سطر «رصيد سابق» بيتاريخ باليوم اللي قبل «من»، حتى لو الرصيد الافتتاحي اتسجل يوم تاني
#[test]
fn treasury_opening_row_takes_the_day_before_from() {
    let mut db = Db::default();
    db.treasuries.push(item(1, "درج النقدية", false));
    db.treasuries[0].opening = 5000.0;
    db.opening_date = Some("2026-12-15".to_string());
    let from = baseet_core::text::parse_date("2026-12-01").unwrap();
    let to = baseet_core::text::parse_date("2026-12-31").unwrap();
    let rows = baseet_core::treasury::statement_data(&db, 1, from, to);
    assert_eq!(rows[0].movement, "رصيد سابق");
    assert_eq!(rows[0].date, "2026-11-30", "تاريخ سطر الرصيد السابق");
    assert_eq!(rows[0].balance, Some(5000.0));
    assert_eq!(rows[0].income, None);
    assert_eq!(rows[0].outgo, None);
}

// «من» ٣٠/١٢ → الرصيد السابق ٢٩/١٢، و«من» ٢٥/١٢ → ٢٤/١٢
#[test]
fn treasury_opening_row_follows_the_from_date() {
    let mut db = Db::default();
    db.treasuries.push(item(1, "درج النقدية", false));
    db.treasuries[0].opening = 700.0;
    db.opening_date = Some("2026-12-22".to_string());

    for (from, want) in [("2026-12-30", "2026-12-29"), ("2026-12-25", "2026-12-24")] {
        let f = baseet_core::text::parse_date(from).unwrap();
        let t = baseet_core::text::parse_date(from).unwrap();
        let rows = baseet_core::treasury::statement_data(&db, 1, f, t);
        assert_eq!(rows[0].movement, "رصيد سابق");
        assert_eq!(rows[0].date, want, "من {}", from);
    }
}

// تقسيم الذبح اليومي زي matching: الشهر اللي خلص بيتجمّع على السنوي، والشهر الحالي (أو أي شهر جاي) بيفضل لوحده
#[test]
fn daily_rows_split_like_matching() {
    let file = parse_file(
        r#"{"opening":{"sheep":3,"goats":1,"cows":1},
        "customers":[{"id":"a","name":"ت","in_summary":true,"rows":[
          {"date":"2026-06-01","note":"","qty":0,"cows":0,"goats":0,"sheep":10,"price":1000,"total_override":null,"paid":0}]}],
        "annual":[{"month":6,"sheep":4,"goats":0,"cows":0}],
        "daily":[{"date":"2000-01-05","sheep":6,"goats":2,"cows":1},
                 {"date":"2999-01-05","sheep":2,"goats":0,"cows":0}]}"#,
    )
    .unwrap();
    let parts = opening_parts(&file);
    // السنوي = 4 من جدول الملف + 6 من شهر قديم في اليومي
    assert_eq!(parts[2].sheep, "10");
    assert_eq!(parts[2].goats, "2");
    assert_eq!(parts[2].cows, "1");
    // الشهر الحالي = 2 بس (الشهر الجاي بيدخل معاه زي matching)
    assert_eq!(parts[3].sheep, "2");
    // الرصيد = 3 + 10 − 10 − 2
    assert_eq!(parts[4].sheep, "1");
    assert_eq!(parts[4].goats, "-1");
    assert_eq!(parts[4].cows, "0");
}

// جدول «حساب الرصيد» بيتطابق مع سطور صفحة الملخص في matching
#[test]
fn opening_parts_match_the_summary_rows() {
    let file = parse_file(
        r#"{"opening":{"sheep":3,"goats":1,"cows":1},
        "customers":[{"id":"a","name":"ت","in_summary":true,"rows":[
          {"date":"2026-06-01","note":"","qty":0,"cows":0,"goats":0,"sheep":10,"price":1000,"total_override":null,"paid":0}]}],
        "annual":[{"month":6,"sheep":4,"goats":1,"cows":0}],
        "daily":[{"date":"2026-12-01","sheep":1,"goats":0,"cows":0}]}"#,
    )
    .unwrap();
    let parts = opening_parts(&file);
    assert_eq!(parts.len(), 5);
    let get = |i: usize, k: &str| -> String {
        match k {
            "sheep" => parts[i].sheep.clone(),
            "goats" => parts[i].goats.clone(),
            _ => parts[i].cows.clone(),
        }
    };
    assert_eq!(get(0, "sheep"), "3");
    assert_eq!(get(1, "sheep"), "10");
    assert_eq!(get(2, "sheep"), "4");
    assert_eq!(get(3, "sheep"), "1");
    assert_eq!(get(4, "sheep"), "8");
    assert!(parts[4].strong);
    // وسطر الرصيد الأخير = نفس قيمة جدول الرصيد الافتتاحي
    let p = build_preview(&db(), "f", &file, &[], "", true, &[]);
    let row = p.opening_balance.iter().find(|o| o.kind == "sheep").unwrap();
    assert_eq!(row.qty, 8.0);
}

// بعد أول استيراد كل أيام الملف بتتسجل، فالاستيراد العادي مش بيلاقي حاجة جديدة
#[test]
fn all_days_are_marked_after_first_import() {
    let file = parse_file(FILE).unwrap();
    let keys = all_day_keys(&file);
    assert!(keys.contains(&"buy|2026-09-22".to_string()));
    assert!(keys.contains(&"buy|2026-10-01".to_string()));
    let p = build_preview(&db(), "f", &file, &keys, "2026-12-15 09:00", false, &[]);
    assert!(p.rows.is_empty());
    assert!(p.opening.is_empty());
    assert!(p.slaughter.is_empty());
}

// الاستيراد مبيعملش أصناف خالص: الموجود بيرجع بمعرّفه، والناقص رسالة واضحة
#[test]
fn import_never_creates_items() {
    let base = db();
    let before = base.items.len();
    assert_eq!(existing_type_item(&base, KIND_SHEEP).unwrap(), 1);
    assert_eq!(existing_type_item(&base, KIND_GOATS).unwrap(), 2);
    assert_eq!(existing_type_item(&base, KIND_COWS).unwrap(), 3);

    // صنف ناقص: رسالة واضحة، ومفيش أي صنف جديد
    let mut no_rice = db();
    let err = existing_type_item(&no_rice, KIND_RICE).unwrap_err();
    assert!(err.contains("لا يوجد صنف «رز»"), "{}", err);
    assert!(err.contains("لا ينشئ أصنافًا"), "{}", err);
    assert_eq!(no_rice.items.len(), before, "مفيش صنف اتضاف");

    // الرز والمصاحف أصناف مخزون عادية زي أي نوع تاني
    no_rice.items.push(item(9, "رز", false));
    assert_eq!(existing_type_item(&no_rice, KIND_RICE).unwrap(), 9);
}

// صنف الخدمات: «خدمات» بس، ولو مش موجود مفيش بديل تلقائي
#[test]
fn service_item_is_only_the_existing_services_item() {
    let db = db();
    assert_eq!(service_item(&db), Some(4));
    assert_eq!(item_name(&db, 4), "خدمات");
    assert!(item_exists(&db, 4));
    assert!(!item_exists(&db, 99));

    let mut empty = Db::default();
    assert_eq!(service_item(&empty), None, "مفيش صنف خدمي");
    empty.items.push(item(1, "خدمة", true)); // «خدمة» مش «خدمات»
    assert_eq!(service_item(&empty), None);
    empty.items.push(item(2, "خدمات", true));
    assert_eq!(service_item(&empty), Some(2));
}

// الحساب الرئيسي بقى بالتعليم مش بالاسم: المعلّم عليه بيكسب، ولو مفيش تعليم نرجع بالاسم
#[test]
fn main_account_is_marked_not_named() {
    use baseet_core::invoice::default_account;
    let mut db = Db::default();
    db.accounts.push(item(1, "الموردون", false));
    db.accounts.push(item(2, "الرئيس", false));
    assert_eq!(default_account(&db), Some(2), "من غير تعليم: fallback بالاسم");
    db.main_account = Some(1);
    assert_eq!(default_account(&db), Some(1), "المعلّم عليه لازم يكسب");
    db.main_account = Some(99);
    assert_eq!(default_account(&db), Some(2), "تعليم لحساب مش موجود = مفيش تعليم");
    let mut empty = Db::default();
    empty.accounts.push(item(1, "الموردون", false));
    assert_eq!(default_account(&empty), None, "من غير تعليم ومن غير «الرئيس»: مفيش حساب رئيسي");
}

// الرصيد الافتتاحي بنفس معادلة matching: افتتاحي + in_summary − annual − daily
#[test]
fn opening_balance_follows_matching_current_balance() {
    let file = parse_file(
        r#"{"opening":{"sheep":3,"goats":1,"cows":1},
        "customers":[
          {"id":"a","name":"داخل","in_summary":true,"rows":[
            {"date":"2026-06-01","note":"","qty":0,"cows":0,"goats":0,"sheep":10,"price":1000,"total_override":null,"paid":0}]},
          {"id":"b","name":"بره الملخص","in_summary":false,"rows":[
            {"date":"2026-06-02","note":"","qty":0,"cows":0,"goats":0,"sheep":99,"price":1000,"total_override":null,"paid":0}]}],
        "annual":[{"month":6,"sheep":4,"goats":1,"cows":0},{"month":7,"sheep":2,"goats":0,"cows":0}],
        "daily":[{"date":"2026-12-01","sheep":1,"goats":0,"cows":0}]}"#,
    )
    .unwrap();
    let p = build_preview(&db(), "f", &file, &[], "", true, &[]);
    let get = |k: &str| p.opening_balance.iter().find(|o| o.kind == k).unwrap().qty;
    // 3 + 10 (التاجر اللي في الملخص بس) − 4 − 2 − 1 = 6
    assert_eq!(get("sheep"), 6.0);
    // 1 + 0 − 1 = 0
    assert_eq!(get("goats"), 0.0);
    // 1 + 0 − 0 = 1
    assert_eq!(get("cows"), 1.0);
}

// سطر خدمة لوحده: الملاحظات اسمها بس، من غير «شراء» ولا كمية ولا سعر
#[test]
fn service_only_notes_are_just_the_name() {
    let lines = vec![line("service", "1", "20000", "20000", "إصلاح الإطارات", 2, 0)];
    let groups = group_lines(&lines, 1, "", 1).unwrap();
    assert_eq!(groups.len(), 1);
    // مفيش أي بند حيوان في الفاتورة دي
    assert!(group_plan(&groups[0]).iter().all(|p| p.3), "دخل بند مش خدمي");
    assert_eq!(group_notes(&groups[0]), "إصلاح الإطارات");
    assert_eq!(groups[0].service_count, 1);
    assert_eq!(groups[0].service_notes, vec!["إصلاح الإطارات".to_string()]);
}

// أكتر من خدمة: الأسماء بس، مفصولة بـ +
#[test]
fn several_services_are_split_into_separate_invoices() {
    let lines = vec![
        line("service", "1", "20000", "20000", "إصلاح الإطارات", 2, 0),
        line("service", "3", "5000", "15000", "دواء", 2, 0),
    ];
    let groups = group_lines(&lines, 1, "", 1).unwrap();
    // نفس اليوم ونفس الحساب: فاتورة واحدة فيها بندين خدمة
    assert_eq!(groups.len(), 1);
    assert_eq!(group_notes(&groups[0]), "إصلاح الإطارات + دواء");
    let plan = group_plan(&groups[0]);
    assert_eq!(plan.len(), 2);
    assert_eq!(plan[0].0, ITEM_SERVICE);
    assert_eq!(plan[0].1, 1.0);
    assert_eq!(plan[0].2, 20000.0);
    assert_eq!(plan[1].1, 3.0);
    assert_eq!(plan[1].2, 5000.0);
}

#[test]
fn mixed_invoice_keeps_animal_format_and_service_name() {
    let lines = vec![
        line("sheep", "4", "78000", "312000", "", 0, 0),
        line("service", "1", "20000", "20000", "إصلاح الإطارات", 1, 0),
    ];
    let groups = group_lines(&lines, 1, "", 1).unwrap();
    // فاتورة واحدة: نص الحيوانات زي ما هو + اسم الخدمة جنبه
    assert_eq!(groups.len(), 1);
    assert_eq!(group_notes(&groups[0]), "شراء 4 خـ * 78 + إصلاح الإطارات");
    let plan = group_plan(&groups[0]);
    assert_eq!(plan.len(), 2);
    assert_eq!(plan[1].0, ITEM_SERVICE);
    assert_eq!(plan[1].1, 1.0);
}

#[test]
fn each_line_keeps_the_account_chosen_next_to_it() {
    let lines = vec![
        line("sheep", "4", "78000", "312000", "", 0, 0),
        line("sheep", "2", "80000", "160000", "", 3, 0),
        line("service", "1", "20000", "20000", "إصلاح الإطارات", 0, 0),
    ];
    let groups = group_lines(&lines, 1, "", 1).unwrap();
    // فاتورة على الرئيسي (خراف + خدمة)، وفاتورة على الحساب 3
    assert_eq!(groups.len(), 2);
    let main = groups.iter().find(|g| g.account == 1).expect("مفيش فاتورة للحساب الرئيسي");
    let other = groups.iter().find(|g| g.account == 3).expect("مفيش فاتورة للحساب التاني");
    assert_eq!(group_notes(main), "شراء 4 خـ * 78 + إصلاح الإطارات");
    assert_eq!(group_notes(other), "شراء 2 خـ * 80");
    assert_eq!(group_plan(other)[0].1, 2.0);
}

fn snap(key: &str, sheep: f64, goats: f64, cows: f64, sheep_t: f64, goats_t: f64, cows_t: f64, total: f64) -> SeenDay {
    SeenDay {
        key: key.to_string(),
        sheep,
        goats,
        cows,
        sheep_total: sheep_t,
        goats_total: goats_t,
        cows_total: cows_t,
        total,
    }
}

// الفرق بس هو اللي بيتعرض: اليوم اللي زاد فيه 2 خراف بيطلع سطر زيادة بس
#[test]
fn changed_day_shows_only_the_difference() {
    let file = parse_file(
        r#"{"customers":[{"id":"c1","name":"تاجر","rows":[
        {"date":"2026-11-01","sheep":6,"goats":3,"price":80000},
        {"date":"2026-11-02","sheep":2,"price":80000}]}],
        "daily":[{"date":"2026-11-01","sheep":22,"goats":6,"cows":0}]}"#,
    )
    .unwrap();
    let snaps = vec![
        snap("buy|2026-11-01", 4.0, 3.0, 0.0, 320000.0, 240000.0, 0.0, 560000.0),
        snap("buy|2026-11-02", 2.0, 0.0, 0.0, 160000.0, 0.0, 0.0, 160000.0),
        snap("sale|2026-11-01", 20.0, 6.0, 0.0, 0.0, 0.0, 0.0, 0.0),
    ];
    let ch = changed_days(&file, &snaps);
    assert_eq!(ch.len(), 2, "مش متوقع غير يوم الشراء ويوم الذبح");
    let buy = ch.iter().find(|c| !c.sale).unwrap();
    assert_eq!(buy.diff_text, "+2 خراف");
    assert_eq!(buy.lines.len(), 1);
    assert_eq!(buy.lines[0].qty, 2.0);
    assert_eq!(buy.lines[0].total, 160000.0);
    assert_eq!(buy.old_text, "4 خراف + 3 معز");
    assert_eq!(buy.new_text, "6 خراف + 3 معز");
    let sale = ch.iter().find(|c| c.sale).unwrap();
    assert_eq!(sale.diff_text, "+2 خراف");
    assert_eq!(sale.lines[0].price, 0.0, "الذبح بسعر زيرو");
    assert!(!ch.iter().any(|c| c.key == "buy|2026-11-02"));
}

// يوم مش متسجل في الصور (استيراد قديم) مش بيتعرض كأنه اتغيّر
#[test]
fn day_without_snapshot_is_not_changed() {
    let file = parse_file(
        r#"{"customers":[{"id":"c1","name":"تاجر","rows":[{"date":"2026-11-01","sheep":6,"price":80000}]}],"daily":[]}"#,
    )
    .unwrap();
    assert!(changed_days(&file, &[]).is_empty());
    let snaps = vec![snap("buy|2026-10-09", 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)];
    assert!(changed_days(&file, &snaps).is_empty(), "يوم مش في الملف اتعرض");
}

// ناقص في الملف: بيتقال إنه ناقص ومش بيتشال
#[test]
fn a_decrease_is_reported_but_never_removed() {
    let file = parse_file(
        r#"{"customers":[{"id":"c1","name":"تاجر","rows":[{"date":"2026-11-01","sheep":2,"price":80000}]}],"daily":[]}"#,
    )
    .unwrap();
    let snaps = vec![snap("buy|2026-11-01", 4.0, 0.0, 0.0, 320000.0, 0.0, 0.0, 320000.0)];
    let ch = changed_days(&file, &snaps);
    assert_eq!(ch.len(), 1);
    assert_eq!(ch[0].less_text, "-2 خراف");
    assert!(ch[0].lines.is_empty(), "الناقص اتحول لسطر استيراد");
}

// ملاحظات فاتورة التعديل
#[test]
fn changed_note_marks_the_day_as_an_adjustment() {
    let buy = vec![ChangedLine { kind: "sheep".into(), qty: 2.0, price: 80000.0, total: 160000.0 }];
    assert_eq!(changed_notes("2026-11-01", false, &buy), "تعديل يوم 01/11/2026 — شراء 2 خـ * 80");
    let sale = vec![ChangedLine { kind: "goats".into(), qty: 1.0, price: 0.0, total: 0.0 }];
    assert_eq!(changed_notes("2026-11-01", true, &sale), "تعديل يوم 01/11/2026 — ذبح 1 مـ");
}

// مجموع اليوم من الملف: الترحيل مش داخل، والخدمة داخلة في الإجمالي بس
#[test]
fn day_sums_skip_carry_and_include_services_in_the_total() {
    let file = parse_file(
        r#"{"customers":[{"id":"c1","name":"تاجر","rows":[
        {"date":"2026-11-01","sheep":2,"price":80000},
        {"date":"2026-11-01","qty":1,"price":20000,"note":"إصلاح الإطارات"},
        {"date":"2026-11-01","sheep":10,"price":0,"note":"ترحيل"}]}],
        "daily":[{"date":"2026-11-01","sheep":5,"goats":1,"cows":0}]}"#,
    )
    .unwrap();
    let b = buy_day_sums(&file, "2026-11-01");
    assert_eq!(b.sheep, 2.0, "سطر الترحيل دخل مع الشراء");
    assert_eq!(b.sheep_total, 160000.0);
    assert_eq!(b.total, 180000.0, "الخدمة مش داخلة في إجمالي اليوم");
    let s = sale_day_sums(&file, "2026-11-01");
    assert_eq!(s.sheep, 5.0);
    assert_eq!(s.goats, 1.0);
    assert!(has_day(&file, "sale|2026-11-01"));
    assert!(has_day(&file, "buy|2026-11-01"));
    assert!(!has_day(&file, "buy|2026-10-01"));
}

// تلميح الملاحظات لفاتورة بتتكتب بإيد: نفس صيغة الاستيراد
#[test]
fn note_hint_matches_the_invoice_lines() {
    let mut db = Db::default();
    db.items.push(item(1, "خراف", false));
    db.items.push(item(2, "رز", false));
    db.items.push(item(3, "مصاحف", false));
    db.items.push(item(4, "إصلاح الإطارات", true));
    let inv = |kind: u8, lines: Vec<Line>| Invoice {
        kind,
        no: 0,
        date: "2026-12-17".into(),
        account: None,
        sub: None,
        treasury: None,
        notes: String::new(),
        credit: false,
        lines,
        saved: false,
        draft: true,
    };
    db.invoices.push(inv(1, vec![Line { item: 1, qty: 1.0, price: 0.0 }, Line { item: 2, qty: 50.0, price: 0.0 }]));
    assert_eq!(note_hint(&db, 0), "ذبح 1 خـ + 50ك أرز");
    db.invoices.push(inv(1, vec![Line { item: 3, qty: 2.0, price: 0.0 }]));
    assert_eq!(note_hint(&db, 1), "توزيع 2 مصاحف");
    db.invoices.push(inv(0, vec![
        Line { item: 1, qty: 4.0, price: 78000.0 },
        Line { item: 4, qty: 1.0, price: 10000.0 },
    ]));
    assert_eq!(note_hint(&db, 2), "شراء 4 خـ * 78 + إصلاح الإطارات * 10");
    db.invoices.push(inv(1, vec![]));
    assert_eq!(note_hint(&db, 3), "");
}
