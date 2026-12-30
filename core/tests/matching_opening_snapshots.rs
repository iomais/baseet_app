// اختبار: أرقام أيام الرصيد الافتتاحي بتتحفظ وقت استيراد الرصيد نفسه، مش مع أول
// استيراد بعده — عشان لو يوم منهم اتغيّر في الملف بين الاستيرادين، الفرق يبان.

use std::fs;
use std::path::PathBuf;

use baseet_core::matching::{changed_days, parse_file};
use baseet_core::model::Named;
use baseet_core::store::Store;

fn tmp_app_dir(tag: &str) -> PathBuf {
    let mut d = std::env::temp_dir();
    d.push(format!("baseet-opening-snap-{}-{}", tag, std::process::id()));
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

const V1: &str = r#"{"customers":[{"id":"c1","name":"تاجر","rows":[
 {"date":"2026-12-18","sheep":10,"price":100},
 {"date":"2026-12-19","sheep":4,"price":100}]}],"daily":[]}"#;

// نفس الملف بعد التعديل: يوم ١٩ بقى ٦ خراف (٤×١٠٠ + ٢×٢٠٠)، وفيه يوم جديد ٢٠
const V2: &str = r#"{"customers":[{"id":"c1","name":"تاجر","rows":[
 {"date":"2026-12-18","sheep":10,"price":100},
 {"date":"2026-12-19","sheep":4,"price":100},
 {"date":"2026-12-19","sheep":2,"price":200},
 {"date":"2026-12-20","sheep":5,"price":1000}]}],"daily":[]}"#;

#[test]
fn opening_import_saves_the_day_figures() {
    let dir = tmp_app_dir("main");
    std::env::set_var("BASEET_APP_DIR", &dir);
    let mut st = Store::open().expect("فتح البرنامج على مجلد مؤقت");
    st.db.accounts.push(named(1, "الرئيس", false));
    st.db.main_account = Some(1);
    st.db.treasuries.push(named(1, "الخزينة", false));
    st.db.items.push(named(1, "خراف", false));
    st.db.next_item_id = 2;

    let path = dir.join("hesabat.json");
    fs::write(&path, V1).unwrap();

    st.matching_commit_opening(&path, &[], &[]).expect("استيراد الرصيد الافتتاحي");

    let days = &st.matching.as_ref().expect("ذاكرة الاستيراد").days;
    let d18 = days.iter().find(|d| d.key == "buy|2026-12-18").expect("مفيش أرقام ليوم ١٨");
    assert_eq!(d18.sheep, 10.0);
    assert_eq!(d18.sheep_total, 1000.0);
    let d19 = days.iter().find(|d| d.key == "buy|2026-12-19").expect("مفيش أرقام ليوم ١٩");
    assert_eq!(d19.sheep, 4.0);
    assert_eq!(d19.sheep_total, 400.0);

    // الملف اتغيّر بعد كده: الفرق لازم يبان من غير ما نستنى استيراد في النص
    fs::write(&path, V2).unwrap();
    let file = parse_file(V2).unwrap();
    let ch = changed_days(&file, days);
    let day19 = ch
        .iter()
        .find(|c| c.key == "buy|2026-12-19")
        .expect("التغيير في يوم ١٩ مش ظاهر");
    assert_eq!(day19.diff_text, "+2 خراف");
    assert_eq!(day19.diff_total, 400.0);
}
