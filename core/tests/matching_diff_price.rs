// اختبار: سعر فرق اليوم المتغيّر = (إجمالي النوع الجديد − القديم) ÷ الكمية الزيادة،
// مش متوسط سعر اليوم كله (١٠×١٠٠ + ٢×٢٠٠ كان بيتسجل ٢×١١٦٫٦٧ بدل ٢×٢٠٠).

use baseet_core::matching::{changed_days, parse_file};
use baseet_core::settings::SeenDay;

fn snap(sheep: f64, sheep_total: f64) -> SeenDay {
    SeenDay {
        key: "buy|2026-12-20".to_string(),
        sheep,
        goats: 0.0,
        cows: 0.0,
        sheep_total,
        goats_total: 0.0,
        cows_total: 0.0,
        total: sheep_total,
    }
}

#[test]
fn added_animals_are_priced_from_the_difference() {
    let file = parse_file(
        r#"{"customers":[{"id":"c1","name":"تاجر","rows":[
        {"date":"2026-12-20","sheep":10,"price":100},
        {"date":"2026-12-20","sheep":2,"price":200}]}],"daily":[]}"#,
    )
    .unwrap();
    // وقت الاستيراد الأول: ١٠ خراف بـ١٠٠٠
    let ch = changed_days(&file, &[snap(10.0, 1000.0)]);
    assert_eq!(ch.len(), 1);
    assert_eq!(ch[0].lines.len(), 1);
    assert_eq!(ch[0].lines[0].qty, 2.0);
    assert_eq!(ch[0].lines[0].price, 200.0, "سعر الزيادة من فرق الإجمالي");
    assert_eq!(ch[0].diff_total, 400.0, "الفرق ٤٠٠ مش ٢٣٣٫٣٣");
}

// السعر ثابت في اليوم: النتيجة زي الأول
#[test]
fn uniform_price_still_works() {
    let file = parse_file(
        r#"{"customers":[{"id":"c1","name":"تاجر","rows":[
        {"date":"2026-12-20","sheep":12,"price":100}]}],"daily":[]}"#,
    )
    .unwrap();
    let ch = changed_days(&file, &[snap(10.0, 1000.0)]);
    assert_eq!(ch[0].lines[0].price, 100.0);
    assert_eq!(ch[0].diff_total, 200.0);
}
