// اختبار: رسالة نقل حركات الحساب الرئيسي للفرع الجديد (فصحى، زي باقي رسايل البرنامج)

use baseet_core::lists::SubMove;
use baseet_core::store::moved_notice;

fn mv(entries: usize, opening: bool) -> SubMove {
    SubMove { entries, opening }
}

#[test]
fn notice_for_one_two_many() {
    assert_eq!(
        moved_notice(&mv(1, false), "فرع القاهرة"),
        "تم نقل حركة واحدة من الحساب الرئيسي إلى الحساب الفرعي «فرع القاهرة»."
    );
    assert_eq!(
        moved_notice(&mv(2, false), "فرع القاهرة"),
        "تم نقل حركتين من الحساب الرئيسي إلى الحساب الفرعي «فرع القاهرة»."
    );
    assert_eq!(
        moved_notice(&mv(3, false), "فرع القاهرة"),
        "تم نقل 3 حركات من الحساب الرئيسي إلى الحساب الفرعي «فرع القاهرة»."
    );
    assert_eq!(
        moved_notice(&mv(11, false), "فرع القاهرة"),
        "تم نقل 11 حركة من الحساب الرئيسي إلى الحساب الفرعي «فرع القاهرة»."
    );
}

// الرصيد الافتتاحي لوحده، ومع الحركات
#[test]
fn notice_mentions_the_opening_balance() {
    assert_eq!(
        moved_notice(&mv(0, true), "فرع"),
        "ونُقل الرصيد الافتتاحي إلى الحساب الفرعي «فرع»."
    );
    assert_eq!(
        moved_notice(&mv(2, true), "فرع"),
        "تم نقل حركتين من الحساب الرئيسي إلى الحساب الفرعي «فرع»، ونُقل الرصيد الافتتاحي إلى الحساب الفرعي «فرع»."
    );
}

// مفيش حاجة اتنقلت: مفيش رسالة
#[test]
fn no_move_means_no_notice() {
    assert_eq!(moved_notice(&mv(0, false), "فرع"), "");
}
