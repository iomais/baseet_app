// اختبار: حساب «له / عليه» وكشف الحساب من الفواتير الآجلة والتحويلات والرصيد الافتتاحي
use baseet_core::accounts::{account_statement, view};
use baseet_core::db::{load_db, open_db, save_db};
use baseet_core::model::{Db, Invoice, Line, Named, PersonTx};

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

#[test]
fn credit_invoices_and_payments_make_balance() {
    let mut db = Db::default();
    let mut acc = named(1, "موردين");
    let mut sub = named(11, "عيسى");
    sub.opening = -500.0; // له 500 قبل البرنامج
    acc.subs.push(sub);
    db.accounts.push(acc);
    db.treasuries.push(named(1, "درج النقدية"));

    // فاتورة شراء آجلة بـ 1000 (له 1000)
    db.invoices.push(Invoice {
        kind: 0,
        no: 1,
        date: "2026-12-01".to_string(),
        account: Some(1),
        sub: Some(11),
        treasury: Some(1),
        notes: String::new(),
        credit: true,
        lines: vec![Line { item: 1, qty: 1.0, price: 1000.0 }],
        saved: true,
        draft: false,
    });
    // فاتورة شراء نقدي بـ 4000 — المفروض متأثرش على رصيد الحساب
    db.invoices.push(Invoice {
        kind: 0,
        no: 2,
        date: "2026-12-02".to_string(),
        account: Some(1),
        sub: Some(11),
        treasury: Some(1),
        notes: String::new(),
        credit: false,
        lines: vec![Line { item: 1, qty: 1.0, price: 4000.0 }],
        saved: true,
        draft: false,
    });
    // سداد 200 من الخزينة للحساب (مدين 200)
    db.person_tx.push(PersonTx {
        no: 1,
        date: "2026-12-05".to_string(),
        from_acc: 0,
        from_sub: 0,
        to_acc: 1,
        to_sub: 11,
        from_tr: Some(1),
        to_tr: None,
        amount: 200.0,
        notes: String::new(),
        vkind: 0,
        vno: 0,
        allocs: Vec::new(),
    });

    // الرصيد = -500 (افتتاحي) - 1000 (شراء آجل) + 200 (سداد) = -1300 → له 1300
    let v = view(&db);
    assert_eq!(v.rows.len(), 1);
    assert_eq!(v.rows[0].balance, -1300.0);
    assert_eq!(v.rows[0].side, "له");
    assert_eq!(v.rows[0].balance_text, "1,300");

    let st = account_statement(&db, 1, 11, "2026-12-01", "2026-12-31").unwrap();
    // سطر افتتاحي + فاتورة آجلة + فاتورة نقدية (سطر متوازن) + سداد
    assert_eq!(st.rows.len(), 4);
    assert_eq!(st.rows[0].movement, "رصيد افتتاحي");
    assert_eq!(st.rows[1].credit, "1,000");
    assert_eq!(st.rows[2].debit, "4,000");
    assert_eq!(st.rows[2].credit, "4,000"); // نقدي: متوازن، الرصيد ما اتغيّرش
    assert_eq!(st.rows[2].balance, "1,500");
    assert_eq!(st.rows[3].debit, "200");
    assert_eq!(st.balance, -1300.0);
    // مجاميع الحركة داخل الفترة: مدين = 4000 نقدي + 200 سداد، دائن = 1000 آجل + 4000 نقدي
    assert_eq!(st.debit_total_text, "4,200");
    assert_eq!(st.credit_total_text, "5,000");

    // مدى بيبدأ بعد تاريخ الفاتورة: الفاتورة بتتجمع في الرصيد الافتتاحي ومش بتظهر كسطر
    let st2 = account_statement(&db, 1, 11, "2026-12-03", "2026-12-31").unwrap();
    assert_eq!(st2.rows.len(), 2); // رصيد افتتاحي + سداد
    assert_eq!(st2.rows[0].movement, "رصيد افتتاحي");
    assert_eq!(st2.rows[0].credit, "1,500"); // 500 افتتاحي + 1000 فاتورة قبل المدى
    assert_eq!(st2.rows[1].debit, "200");
    assert_eq!(st2.balance, -1300.0);
    // المجاميع بتحسب حركة الفترة بس (الفاتورة النقدية اللي قبل المدى خرجت بره)
    assert_eq!(st2.debit_total_text, "200");
    assert_eq!(st2.credit_total_text, "0");

    // الحفظ وإعادة التحميل: الرصيد الافتتاحي وعلامة الآجل بيفضلوا
    let dir = std::env::temp_dir().join(format!("sahl_acc_test_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("acc.db");
    let _ = std::fs::remove_file(&path);
    let conn = open_db(path.to_str().unwrap()).unwrap();
    save_db(&conn, &db).unwrap();
    let back = load_db(&conn).unwrap();
    assert_eq!(back.accounts[0].subs[0].opening, -500.0);
    assert!(back.invoices[0].credit);
    assert!(!back.invoices[1].credit);
    assert_eq!(view(&back).rows[0].balance, -1300.0);
}

// راتب موظف مدفوع بفاتورة شراء نقدي: بيظهر في كشفه سطر متوازن والرصيد يفضل صفر
#[test]
fn cash_salary_shows_as_balanced_line() {
    let mut db = Db::default();
    let mut acc = named(7, "مرتبات");
    let mut sub = named(71, "إسلام");
    sub.person = Some(1);
    acc.subs.push(sub);
    db.accounts.push(acc);
    db.treasuries.push(named(1, "درج النقدية"));

    // راتب 3000 نقدي بصنف خدمي
    db.invoices.push(Invoice {
        kind: 0,
        no: 20,
        date: "2026-12-10".to_string(),
        account: Some(7),
        sub: Some(71),
        treasury: Some(1),
        notes: String::new(),
        credit: false,
        lines: vec![Line { item: 6, qty: 1.0, price: 3000.0 }],
        saved: true,
        draft: false,
    });

    // الليستة: الرصيد صفر ومفيش له ولا عليه
    let v = view(&db);
    assert_eq!(v.rows.len(), 1);
    assert_eq!(v.rows[0].balance, 0.0);
    assert_eq!(v.rows[0].side, "");
    assert_eq!(v.rows[0].debit_text, "");
    assert_eq!(v.rows[0].credit_text, "");

    // الكشف: رصيد افتتاحي + سطر الراتب المتوازن
    let st = account_statement(&db, 7, 71, "2026-12-01", "2026-12-31").unwrap();
    assert_eq!(st.rows.len(), 2);
    assert_eq!(st.rows[0].movement, "رصيد افتتاحي");
    assert_eq!(st.rows[0].balance, "0");
    assert_eq!(st.rows[1].movement, "فاتورة شراء رقم 20");
    assert_eq!(st.rows[1].debit, "3,000");
    assert_eq!(st.rows[1].credit, "3,000");
    assert_eq!(st.rows[1].balance, "0");
    assert_eq!(st.balance, 0.0);
    assert_eq!(st.side, "");
    assert_eq!(st.balance_text, "0");
    assert_eq!(st.debit_total_text, "3,000");
    assert_eq!(st.credit_total_text, "3,000");
}

// «كل الحسابات»: كشف واحد بيجمع كل الحسابات الفرعية، وكل سطر بيبان اسم صاحبه
#[test]
fn all_accounts_statement_combines_every_sub() {
    let mut db = Db::default();
    let mut acc = named(1, "موردين");
    let mut s1 = named(11, "تاجر أ");
    s1.opening = -500.0;
    let mut s2 = named(12, "تاجر ب");
    s2.opening = 200.0;
    acc.subs.push(s1);
    acc.subs.push(s2);
    db.accounts.push(acc);
    db.treasuries.push(named(1, "درج النقدية"));

    // فاتورة آجلة على تاجر أ 1000، وفاتورة آجلة على تاجر ب 300
    for (no, sub, price) in [(1u32, 11u32, 1000.0), (2, 12, 300.0)] {
        db.invoices.push(Invoice {
            kind: 0,
            no,
            date: "2026-12-01".to_string(),
            account: Some(1),
            sub: Some(sub),
            treasury: Some(1),
            notes: String::new(),
            credit: true,
            lines: vec![Line { item: 1, qty: 1.0, price }],
            saved: true,
            draft: false,
        });
    }

    let all = account_statement(&db, 0, 0, "2026-12-01", "2026-12-31").unwrap();
    assert_eq!(all.title, "كل الحسابات");
    // الافتتاحي = مجموع افتتاحي الفرعين: -500 + 200 = -300 (له 300)
    assert_eq!(all.opening_text, "-300");
    // الحركات: سطرين لكل فاتورة + سطر الافتتاحي
    let moves: Vec<&str> = all.rows.iter().map(|r| r.movement.as_str()).collect();
    // البيان بقى «فاتورة شراء رقم X» بس — اسم الحساب انتقل لعمود «الحساب»
    assert!(moves.iter().all(|m| !m.contains("تاجر")), "مفيش اسم حساب في البيان");
    let who: Vec<&str> = all.rows.iter().map(|r| r.account.as_str()).collect();
    assert!(who.iter().any(|m| m.contains("تاجر أ")), "اسم الحساب في عمود الحساب");
    assert!(who.iter().any(|m| m.contains("تاجر ب")), "اسم الحساب في عمود الحساب");
    assert!(all.multi, "الكشف فيه أكتر من حساب");
    // الرصيد = -300 + (-1000) + (-300) = -1600 (له)، لأن فواتير الشراء الآجلة دائن
    assert_eq!(all.balance, -1600.0);

    // كشف حساب واحد بس زي الأول
    let one = account_statement(&db, 1, 11, "2026-12-01", "2026-12-31").unwrap();
    assert_eq!(one.balance, -1500.0);
    assert!(one.rows.iter().all(|r| !r.movement.contains("تاجر ب")));
}
