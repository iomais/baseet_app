// اختبار: سند القبض وسند الصرف — أثرهما على الخزينة ورصيد الحساب وكشفي الحساب والخزينة
use baseet_core::accounts::{account_statement, view};
use baseet_core::model::{Db, Invoice, Line, Named, Person};
use baseet_core::treasury::{delete_tx, next_voucher_no, save_voucher, statement_data};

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

fn db_with_customer() -> Db {
    let mut db = Db::default();
    db.persons.push(Person { id: 1, name: "عيسى".into(), employee: false, supplier: false, customer: true });
    let mut acc = named(1, "العملاء");
    let mut sub = named(11, "عيسى");
    sub.person = Some(1);
    acc.subs.push(sub);
    db.accounts.push(acc);
    db.treasuries.push(named(1, "درج النقدية"));
    db.treasuries.push(named(2, "خزينة البنك"));
    // فاتورة بيع آجلة 1000 → العميل عليه 1000
    db.invoices.push(Invoice {
        kind: 1,
        no: 1,
        date: "2026-12-01".to_string(),
        account: Some(1),
        sub: Some(11),
        treasury: None,
        notes: String::new(),
        credit: true,
        lines: vec![Line { item: 1, qty: 1.0, price: 1000.0 }],
        saved: true,
        draft: false,
    });
    db
}

#[test]
fn receipt_voucher_adds_to_treasury_and_settles_account() {
    let mut db = db_with_customer();
    assert_eq!(view(&db).rows[0].balance, 1000.0); // عليه 1000

    // سند قبض 400 على درج النقدية
    let msg = save_voucher(&mut db, None, 1, "2026-12-05", 1, 11, 1, "400", "دفعة من العميل", &[]).unwrap();
    assert!(msg.contains("سند قبض رقم 1"));
    assert_eq!(db.person_tx.len(), 1);
    assert_eq!(db.person_tx[0].vno, 1);
    assert_eq!(next_voucher_no(&db, 1), 2);

    // رصيد الحساب قلّ 400
    assert_eq!(view(&db).rows[0].balance, 600.0);

    // كشف الخزينة: وارد 400 باسم السند
    let from = chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
    let to = chrono::NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
    let rows = statement_data(&db, 1, from, to);
    // كشف الخزينة بيكتب الاسم المختصر بس: سند القبض = «قبض»
    let row = rows.iter().find(|r| r.movement == "قبض").expect("سطر السند في كشف الخزينة");
    assert_eq!(row.income, Some(400.0));
    assert_eq!(row.outgo, None);
    assert_eq!(row.account, "العملاء / عيسى");
    assert_eq!(rows.last().unwrap().balance, Some(400.0));

    // كشف الحساب: دائن 400 بمصدره
    let st = account_statement(&db, 1, 11, "2026-12-01", "2026-12-31").unwrap();
    let line = st.rows.iter().find(|r| r.movement.contains("سند قبض")).expect("سطر السند في كشف الحساب");
    assert_eq!(line.credit, "400");
    // خانة مدين الفاضية بتظهر «0» زي عمود الرصيد (قرار مقصود: كل خلايا الكشف فيها رقم)
    assert_eq!(line.debit, "0");
    assert!(line.movement.contains("سند قبض رقم 1 — إلى خزينة درج النقدية"));
    assert_eq!(st.balance, 600.0);
}

#[test]
fn payment_voucher_takes_from_treasury_and_settles_supplier() {
    // مورد عليه فاتورة شراء آجلة بس (من غير فاتورة بيع)
    let mut db = db_with_customer();
    db.persons[0].customer = false;
    db.persons[0].supplier = true;
    db.invoices.clear();
    // فاتورة شراء آجلة 900 → المورد له 900
    db.invoices.push(Invoice {
        kind: 0,
        no: 2,
        date: "2026-12-02".to_string(),
        account: Some(1),
        sub: Some(11),
        treasury: None,
        notes: String::new(),
        credit: true,
        lines: vec![Line { item: 1, qty: 1.0, price: 900.0 }],
        saved: true,
        draft: false,
    });

    // سند صرف 300 من خزينة البنك
    save_voucher(&mut db, None, 2, "2026-12-06", 1, 11, 2, "300", "سداد جزء", &[]).unwrap();
    assert_eq!(next_voucher_no(&db, 2), 2);

    let from = chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
    let to = chrono::NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
    let rows = statement_data(&db, 2, from, to);
    // سند الصرف = «صرف»
    let row = rows.iter().find(|r| r.movement == "صرف").expect("سطر السند في كشف الخزينة");
    assert_eq!(row.outgo, Some(300.0));
    assert_eq!(rows.last().unwrap().balance, Some(-300.0));

    // الرصيد: شراء آجل 900 (له) − سداد 300 = −600 (له 600)
    assert_eq!(view(&db).rows[0].balance, -600.0);

    // الحذف يرجّع الرصيد زي الأول
    let no = db.person_tx[0].no;
    delete_tx(&mut db, no).unwrap();
    assert_eq!(view(&db).rows[0].balance, -900.0);

    // التعديل بيحافظ على رقم السند
    let mut db2 = db_with_customer();
    save_voucher(&mut db2, None, 1, "2026-12-05", 1, 11, 1, "400", "", &[]).unwrap();
    let no2 = db2.person_tx[0].no;
    save_voucher(&mut db2, Some(no2), 1, "2026-12-05", 1, 11, 1, "250", "تعديل", &[]).unwrap();
    assert_eq!(db2.person_tx.len(), 1);
    assert_eq!(db2.person_tx[0].vno, 1);
    assert_eq!(db2.person_tx[0].amount, 250.0);
    assert_eq!(view(&db2).rows[0].balance, 750.0);
}

// ====================== التخصيص على الفواتير ======================

use baseet_core::treasury::{allocated_for, open_invoices};

fn db_with_two_invoices() -> Db {
    let mut db = db_with_customer();
    db.invoices.push(Invoice {
        kind: 1,
        no: 2,
        date: "2026-12-02".to_string(),
        account: Some(1),
        sub: Some(11),
        treasury: None,
        notes: String::new(),
        credit: true,
        lines: vec![Line { item: 1, qty: 1.0, price: 500.0 }],
        saved: true,
        draft: false,
    });
    db
}

#[test]
fn voucher_allocation_reduces_invoice_remaining() {
    let mut db = db_with_customer();
    save_voucher(&mut db, None, 1, "2026-12-05", 1, 11, 1, "700", "", &[(1, "700".into())]).unwrap();
    assert_eq!(allocated_for(&db, 1, 1), 700.0);
    let open = open_invoices(&db, 1, 11, 1, None);
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].no, 1);
    assert_eq!(open[0].remaining, 300.0);
    assert_eq!(view(&db).rows[0].balance, 300.0);
}

#[test]
fn voucher_extra_becomes_prepayment() {
    let mut db = db_with_customer();
    save_voucher(&mut db, None, 1, "2026-12-05", 1, 11, 1, "1200", "", &[(1, "1000".into())]).unwrap();
    assert_eq!(allocated_for(&db, 1, 1), 1000.0);
    assert!(open_invoices(&db, 1, 11, 1, None).is_empty());
    assert_eq!(view(&db).rows[0].balance, -200.0);
}

#[test]
fn voucher_allocation_is_validated() {
    let mut db = db_with_two_invoices();
    let over = save_voucher(&mut db, None, 1, "2026-12-05", 1, 11, 1, "400", "", &[(1, "1200".into())]).unwrap_err();
    assert!(over.contains("أكبر من المتبقي"), "{}", over);
    let sum = save_voucher(&mut db, None, 1, "2026-12-05", 1, 11, 1, "400", "", &[(1, "300".into()), (2, "300".into())]).unwrap_err();
    assert!(sum.contains("أكبر من مبلغ السند"), "{}", sum);
    let dup = save_voucher(&mut db, None, 1, "2026-12-05", 1, 11, 1, "400", "", &[(1, "100".into()), (1, "100".into())]).unwrap_err();
    assert!(dup.contains("مكرّرة"), "{}", dup);
    assert!(db.person_tx.is_empty());
}

#[test]
fn deleting_voucher_frees_the_allocation() {
    let mut db = db_with_customer();
    save_voucher(&mut db, None, 1, "2026-12-05", 1, 11, 1, "700", "", &[(1, "700".into())]).unwrap();
    assert_eq!(open_invoices(&db, 1, 11, 1, None)[0].remaining, 300.0);
    delete_tx(&mut db, 1).unwrap();
    assert_eq!(open_invoices(&db, 1, 11, 1, None)[0].remaining, 1000.0);
    assert_eq!(allocated_for(&db, 1, 1), 0.0);
}

#[test]
fn statement_shows_settlement_on_invoice_row() {
    let mut db = db_with_customer();
    save_voucher(&mut db, None, 1, "2026-12-05", 1, 11, 1, "700", "", &[(1, "700".into())]).unwrap();
    let st = account_statement(&db, 1, 11, "2026-12-01", "2026-12-31").unwrap();
    let row = st.rows.iter().find(|r| r.movement.contains("فاتورة بيع")).expect("سطر الفاتورة");
    assert!(row.movement.contains("سداد 700 من سند قبض رقم 1"), "{}", row.movement);
}

// الفاتورة النقدية مش بتتقبل تخصيص سند عليها: فلوسها اتخصمت من الخزينة وقت الحفظ،
// والتخصيص كان بيحسبها مرتين ويطلّع رصيد العميل دائن غلط.
#[test]
fn cash_invoice_cannot_be_allocated_to_a_voucher() {
    let mut db = db_with_customer();
    // نفس الفاتورة بس نقدية (مدفوعة من درج النقدية وقت الحفظ)
    db.invoices[0].credit = false;
    db.invoices[0].treasury = Some(1);

    // مش بتظهر في «الفواتير المفتوحة» جوه السند
    assert!(open_invoices(&db, 1, 11, 1, None).is_empty(), "الفاتورة النقدية مش مفتوحة");

    // ومحاولة تخصيصها مرفوضة برسالة واضحة، ومفيش أي حركة اتسجلت
    let err = save_voucher(&mut db, None, 1, "2026-12-05", 1, 11, 1, "400", "", &[(1, "400".into())])
        .unwrap_err();
    assert!(err.contains("نقدية"), "{}", err);
    assert!(db.person_tx.is_empty(), "مفيش سند اتحفظ");

    // الخزينة: الفلوس متحسبتش مرتين — سطر الفاتورة النقدية بس
    let from = chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
    let to = chrono::NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
    let rows = statement_data(&db, 1, from, to);
    let income: f64 = rows.iter().filter_map(|r| r.income).sum();
    assert_eq!(income, 1000.0, "وارد الخزينة = الفاتورة النقدية مرة واحدة");
    assert_eq!(rows.last().unwrap().balance, Some(1000.0));

    // ورصيد العميل ما اتغيّرش بالسند المرفوض
    assert_eq!(view(&db).rows[0].balance, 0.0);
}

// دفتر مبني على حسابات رئيسية بلا فروع (زي ما بيحصل فعليًا): لازم الحساب يظهر
// في كومبو بوكس السند جوه تبويب الخزينة، ويقبل سند عليه، ويظهر في كشف حسابه.
#[test]
fn root_account_without_subs_appears_in_voucher_options_and_accepts_voucher() {
    let mut db = Db::default();
    db.persons.push(Person { id: 1, name: "عيسى".into(), employee: false, supplier: false, customer: true });
    // حساب رئيسي بلا فروع
    db.accounts.push(named(1, "العملاء"));
    db.treasuries.push(named(1, "درج النقدية"));
    // فاتورة بيع آجلة على الحساب الرئيسي نفسه (sub = None)
    db.invoices.push(Invoice {
        kind: 1,
        no: 1,
        date: "2026-12-01".to_string(),
        account: Some(1),
        sub: None,
        treasury: None,
        notes: String::new(),
        credit: true,
        lines: vec![Line { item: 1, qty: 1.0, price: 1000.0 }],
        saved: true,
        draft: false,
    });

    // ١) القايمة جوه السند فيها الحساب (مش فاضية)
    let opts = baseet_core::treasury::voucher_options(&db);
    assert!(!opts.accounts.is_empty(), "كومبو بوكس الحسابات مش فاضي");
    assert_eq!(opts.accounts[0].key, "acc:1:0");
    assert_eq!(opts.accounts[0].text, "العملاء");

    // ٢) الفاتورة المفتوحة بتظهر للسند على الحساب الرئيسي
    let open = open_invoices(&db, 1, 0, 1, None);
    assert_eq!(open.len(), 1, "فاتورة الحساب الرئيسي ظاهرة");
    assert_eq!(open[0].remaining, 1000.0);

    // ٣) سند قبض على الحساب الرئيسي بيتحفظ، والتخصيص بيشتغل
    let msg = save_voucher(&mut db, None, 1, "2026-12-05", 1, 0, 1, "400", "دفعة", &[(1, "400".into())])
        .expect("سند على حساب رئيسي");
    assert!(msg.contains("سند قبض"), "{}", msg);
    assert_eq!(allocated_for(&db, 1, 1), 400.0);
    assert_eq!(open_invoices(&db, 1, 0, 1, None)[0].remaining, 600.0);

    // ٤) كشف الحساب الرئيسي بيوري السند نفسه كسطر سند — مش بس ملاحظة سداد على سطر الفاتورة
    let st = account_statement(&db, 1, 0, "2026-12-01", "2026-12-31").expect("كشف الحساب");
    let voucher_row = st
        .rows
        .iter()
        .find(|r| r.tx != -1)
        .expect("سطر السند نفسه في كشف الحساب");
    assert!(voucher_row.movement.contains("سند قبض رقم 1"), "{}", voucher_row.movement);
    assert_eq!(voucher_row.credit, "400");
    assert_eq!(voucher_row.debit, "0");
    assert_eq!(voucher_row.inv, -1, "سطر السند مش تابع لفاتورة");
    assert_eq!(st.balance, 600.0, "الرصيد اتغيّر بالسند");

    // ٥) حساب رئيسي عنده فروع ما بيتعاملش كحساب واحد
    let db2 = db_with_customer();
    let opts2 = baseet_core::treasury::voucher_options(&db2);
    assert!(opts2.accounts.iter().all(|a| a.key != "acc:1:0"), "الحساب اللي ليه فروع مش بيتضاف كحساب واحد");
}

// ====================== الحساب الرئيسي: بلا فروع / مع فروع ======================

// حساب رئيسي بلا فروع: سند القبض وسند الصرف بيتسجّلوا عليه، وبيظهروا في كشفه كسطر
// سند حقيقي (مش ملاحظة سداد على سطر فاتورة)، ورصيده بيتغيّر بيهم.
#[test]
fn root_without_subs_vouchers_show_in_statement_and_change_balance() {
    let mut db = Db::default();
    db.accounts.push(named(1, "مصروفات"));
    db.treasuries.push(named(1, "درج النقدية"));

    // قبل أي سند: كشفه فيه سطر الرصيد الافتتاحي بس، والرصيد صفر
    let before = account_statement(&db, 1, 0, "2026-12-01", "2026-12-31").unwrap();
    assert_eq!(before.rows.len(), 1, "رصيد افتتاحي بس");
    assert_eq!(before.balance, 0.0);

    // سند صرف 250 من الدرج للحساب (مدين — عليه)، وسند قبض 100 للحساب (دائن — له)
    save_voucher(&mut db, None, 2, "2026-12-05", 1, 0, 1, "250", "مصروف", &[])
        .expect("سند صرف على حساب رئيسي بلا فروع");
    save_voucher(&mut db, None, 1, "2026-12-06", 1, 0, 1, "100", "رد جزء", &[])
        .expect("سند قبض على حساب رئيسي بلا فروع");
    assert_eq!(db.person_tx.len(), 2);

    let st = account_statement(&db, 1, 0, "2026-12-01", "2026-12-31").unwrap();
    assert_eq!(st.title, "مصروفات");
    // سطرين سندات + سطر الافتتاحي
    assert_eq!(st.rows.len(), 3);
    let vouchers: Vec<_> = st.rows.iter().filter(|r| r.tx != -1).collect();
    assert_eq!(vouchers.len(), 2, "السندين في كشف الحساب");
    let pay = vouchers[0];
    assert_eq!(pay.movement, "سند صرف رقم 1 — من خزينة درج النقدية");
    assert_eq!(pay.debit, "250");
    assert_eq!(pay.credit, "0");
    assert_eq!(pay.treasury, "درج النقدية");
    let rec = vouchers[1];
    assert_eq!(rec.movement, "سند قبض رقم 1 — إلى خزينة درج النقدية");
    assert_eq!(rec.debit, "0");
    assert_eq!(rec.credit, "100");
    // الرصيد: 250 عليه − 100 له = 150 عليه
    assert_eq!(st.balance, 150.0);
    assert_eq!(st.side, "عليه");
    assert_eq!(st.balance_text, "150");
    assert_eq!(st.debit_total_text, "250");
    assert_eq!(st.credit_total_text, "100");

    // الحركة لسه بتظهر في كشف الخزينة زي أي سند
    let from = chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
    let to = chrono::NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
    let tr = statement_data(&db, 1, from, to);
    assert_eq!(tr.iter().filter(|r| r.movement == "قبض").count(), 1);
    assert_eq!(tr.iter().filter(|r| r.movement == "صرف").count(), 1);
    // اسم الحساب في كشف الخزينة هو اسم الرئيسي نفسه
    assert!(tr.iter().any(|r| r.account == "مصروفات"), "اسم الحساب في كشف الخزينة");
}

// حساب رئيسي له فروع: السند على الرئيسي نفسه مرفوض، والسند على الفرع شغال زي ما هو.
#[test]
fn root_with_subs_refuses_voucher_on_the_root() {
    let mut db = db_with_customer();

    // الرئيسي مش في كومبو بوكس الحسابات، وفروعه هي اللي فيه
    let opts = baseet_core::treasury::voucher_options(&db);
    assert!(opts.accounts.iter().all(|a| a.key != "acc:1:0"), "الرئيسي مش في الكومبو");
    assert!(opts.accounts.iter().any(|a| a.key == "acc:1:11"), "الفرع في الكومبو");

    // سند قبض على الرئيسي نفسه: مرفوض برسالة واضحة، ومفيش أي حركة اتسجلت
    let err = save_voucher(&mut db, None, 1, "2026-12-05", 1, 0, 1, "400", "", &[]).unwrap_err();
    assert!(err.contains("فروع"), "{}", err);
    assert!(db.person_tx.is_empty(), "مفيش سند اتحفظ على الرئيسي");

    // ونفس السند على الفرع بيتحفظ عادي
    save_voucher(&mut db, None, 1, "2026-12-05", 1, 11, 1, "400", "", &[]).expect("سند على الفرع");
    assert_eq!(view(&db).rows[0].balance, 600.0);

    // كشف الرئيسي مع فروعه: سطر السند على الفرع، والرصيد الإجمالي صح
    let st = account_statement(&db, 1, 0, "2026-12-01", "2026-12-31").unwrap();
    let line = st.rows.iter().find(|r| r.tx != -1).expect("سطر السند في الكشف المجمّع");
    assert_eq!(line.sub, 11, "السطر منسوب للفرع");
    assert_eq!(st.balance, 600.0);
}
