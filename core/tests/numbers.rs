// اختبار: قراءة الأرقام اللي بيكتبها المستخدم — الفاصلة فاصل آلاف بس
use baseet_core::text::{fmt_money, fmt_qty, parse_num};

#[test]
fn thousands_separator_is_accepted() {
    assert_eq!(parse_num("1,000"), Some(1000.0));
    assert_eq!(parse_num("1,000,000"), Some(1_000_000.0));
    assert_eq!(parse_num("1,234.56"), Some(1234.56));
    assert_eq!(parse_num("-1,250.75"), Some(-1250.75));
    assert_eq!(parse_num("١٬٠٠٠"), Some(1000.0));
    assert_eq!(parse_num(" 12 "), Some(12.0));
    assert_eq!(parse_num("1234"), Some(1234.0));
    assert_eq!(parse_num("12.5"), Some(12.5));
    assert_eq!(parse_num("12٫5"), Some(12.5));
}

// الفاصلة في مكان غلط بترجع None بدل ما الرقم يتحوّل في الخفا (12,5 كانت 125)
#[test]
fn other_commas_are_rejected() {
    assert_eq!(parse_num("12,5"), None);
    assert_eq!(parse_num("١٢،٥"), None, "الفاصلة العربية مش فاصل آلاف");
    assert_eq!(parse_num("1.234,56"), None, "الصيغة الأوروبية");
    assert_eq!(parse_num("1,00"), None);
    assert_eq!(parse_num("1,0000"), None);
    assert_eq!(parse_num(",500"), None);
    assert_eq!(parse_num("1,,000"), None);
    assert_eq!(parse_num("abc"), None);
    assert_eq!(parse_num(""), None);
}

// اللي البرنامج بيكتبه لازم يرجع يتقرا زي ما هو (شاشة التعديل بتعيد قراءة النص)
#[test]
fn what_the_program_prints_it_can_read() {
    for v in [0.0, 1.0, 12.5, 400.0, 1234.5, 1234567.89, -1250.75, 0.05] {
        let m = fmt_money(v);
        assert_eq!(parse_num(&m), Some((v * 100.0).round() / 100.0), "المبلغ {}", m);
    }
    for v in [1.0, 2.5, 1234.75] {
        let q = fmt_qty(v);
        assert_eq!(parse_num(&q), Some(v), "الكمية {}", q);
    }
}
