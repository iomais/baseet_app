// اختبار: بصمة اليوم المتغيّر بتتحدّث بس لو المستخدم اختاره في الاستيراد.
// قبل كده أول استيراد بعد التغيير كان بيبصم اليوم بأرقامه الجديدة حتى لو المستخدم
// سيبه، فالفرق ما كانش يظهر له تاني.

use std::fs;
use std::path::PathBuf;

use baseet_core::matching::ImportLine;
use baseet_core::model::Named;
use baseet_core::settings::{MatchingImport, SeenDay};
use baseet_core::store::Store;

static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn tmp_app_dir(tag: &str) -> PathBuf {
    let mut d = std::env::temp_dir();
    d.push(format!("baseet-snap-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn named(id: u32, name: &str, service: bool) -> Named {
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

// الملف: يوم ١٩ بقى ٦ خراف (٤×١٠٠ + ٢×٢٠٠) بعد ما كان ٤، وفيه يوم جديد ٢٠
const FILE: &str = r#"{"customers":[{"id":"c1","name":"تاجر","rows":[
 {"date":"2026-12-19","sheep":4,"price":100},
 {"date":"2026-12-19","sheep":2,"price":200},
 {"date":"2026-12-20","sheep":5,"price":1000},
 {"date":"2026-12-21","sheep":1,"price":1000}]}],"daily":[]}"#;

fn seeded(tag: &str) -> (Store, PathBuf) {
    let dir = tmp_app_dir(tag);
    std::env::set_var("BASEET_APP_DIR", &dir);
    let mut st = Store::open().expect("فتح البرنامج على مجلد مؤقت");
    // مسار البرنامج بيتحدد مرة واحدة في العملية، فالاختبارين في الملف ده بيشاركوا
    // نفس المجلد: بنضيف الأساسيات مرة واحدة بس.
    if !st.db.accounts.iter().any(|a| a.id == 1) {
        st.db.accounts.push(named(1, "الرئيس", false));
    }
    st.db.main_account = Some(1);
    if !st.db.treasuries.iter().any(|t| t.id == 1) {
        st.db.treasuries.push(named(1, "الخزينة", false));
    }
    if !st.db.items.iter().any(|i| i.id == 1) {
        st.db.items.push(named(1, "خراف", false));
    }
    st.db.next_item_id = st.db.next_item_id.max(2);
    // اليوم اللي شوفناه قبل كده: ٤ خراف بـ٤٠٠
    st.matching = Some(MatchingImport {
        at: "2026-12-19 10:00".to_string(),
        file: "hesabat.json".to_string(),
        seen: vec!["buy|2026-12-19".to_string()],
        opened: true,
        days: vec![SeenDay {
            key: "buy|2026-12-19".to_string(),
            sheep: 4.0,
            goats: 0.0,
            cows: 0.0,
            sheep_total: 400.0,
            goats_total: 0.0,
            cows_total: 0.0,
            total: 400.0,
        }],
    });
    let path = dir.join("hesabat.json");
    fs::write(&path, FILE).unwrap();
    (st, path)
}

fn buy_line(date: &str, qty: &str, price: &str) -> ImportLine {
    ImportLine {
        key: format!("buy|{}|1", date),
        treasury: 0,
        no: 0,
        date: date.to_string(),
        orig_date: String::new(),
        kind: baseet_core::matching::KIND_SHEEP.to_string(),
        qty: qty.to_string(),
        price: price.to_string(),
        total: String::new(),
        note: String::new(),
        account: 1,
        sub: 0,
    }
}

fn snap_of(st: &Store, key: &str) -> SeenDay {
    st.matching
        .as_ref()
        .expect("ذاكرة الاستيراد")
        .days
        .iter()
        .find(|d| d.key == key)
        .cloned()
        .unwrap_or_else(|| panic!("مفيش بصمة لـ{}", key))
}

// يوم متغيّر مش مختار: بصمته تفضل زي ما هي والفرق يظهر له تاني،
// ولما يختاره الفرق يتسجّل وبصمته تتحدّث.
#[test]
fn changed_day_snapshot_moves_only_when_selected() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let (mut st, path) = seeded("snap");

    // (١) استيراد يوم جديد من غير ما نختار اليوم المتغيّر (١٩)
    st.matching_commit(
        "2026-12-20",
        &[buy_line("2026-12-20", "5", "1000")],
        &[],
        &[],
        "hesabat.json",
        None,
        Some(1),
        &[],
        &path,
    )
    .expect("استيراد اليوم الجديد");

    let s = snap_of(&st, "buy|2026-12-19");
    assert_eq!(s.sheep, 4.0, "اليوم اللي مااتختارش اتبصم بأرقامه الجديدة");
    assert_eq!(s.sheep_total, 400.0);
    assert_eq!(snap_of(&st, "buy|2026-12-20").sheep, 5.0, "اليوم المستورد ما اتبصمش");

    // (٢) استيراد يوم تاني مع اختيار اليوم المتغيّر
    st.matching_commit(
        "2026-12-21",
        &[buy_line("2026-12-21", "1", "1000")],
        &[],
        &[],
        "hesabat.json",
        None,
        Some(1),
        &["buy|2026-12-19".to_string()],
        &path,
    )
    .expect("استيراد مع اختيار اليوم المتغيّر");

    let s = snap_of(&st, "buy|2026-12-19");
    assert_eq!(s.sheep, 6.0, "بصمة اليوم المختار ما اتحدّثتش");
    assert_eq!(s.sheep_total, 800.0);
    assert!(
        st.db
            .invoices
            .iter()
            .any(|i| i.kind == 0 && i.notes.contains("تعديل يوم")),
        "فاتورة التعديل مش موجودة"
    );
}

// يوم معروف من استيراد قديم (في seen) وملوش أرقام محفوظة: بيتحفظ له أرقام أول استيراد بعده
#[test]
fn known_day_without_figures_gets_them() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let (mut st, path) = seeded("fill");
    {
        let m = st.matching.as_mut().expect("ذاكرة الاستيراد");
        m.seen.push("buy|2026-12-21".to_string());
    }
    assert!(
        st.matching.as_ref().unwrap().days.iter().all(|d| d.key != "buy|2026-12-21"),
        "اليوم بدأ بأرقام محفوظة"
    );

    st.matching_commit(
        "2026-12-20",
        &[buy_line("2026-12-20", "5", "1000")],
        &[],
        &[],
        "hesabat.json",
        None,
        Some(1),
        &[],
        &path,
    )
    .expect("استيراد");

    let s = snap_of(&st, "buy|2026-12-21");
    assert_eq!(s.sheep, 1.0, "اليوم المعروف من غير أرقام ما اتحفظش");
    assert_eq!(s.sheep_total, 1000.0);
}
