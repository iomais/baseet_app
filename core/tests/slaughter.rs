// اختبار مطابقة الذبح مع برنامج matching على نفس الداتا الحقيقية.
// المرجع: matching/hesabat_.py → compute() و split_daily()
use sahl_core::model::*;
use sahl_core::slaughter::{annual_view_at, daily_view};

fn db() -> Db {
    let mut db = Db::default();
    db.slaughter_opening = SlaughterCount { cows: 1.0, goats: 1.0, sheep: 3.0 };
    db.slaughter_daily = vec![
        SlaughterDay { date: "2026-11-01".into(), cows: 1.0, goats: 0.0, sheep: 20.0 },
        SlaughterDay { date: "2026-11-02".into(), cows: 0.0, goats: 0.0, sheep: 0.0 },
        SlaughterDay { date: "2026-11-03".into(), cows: 0.0, goats: 0.0, sheep: 0.0 },
        SlaughterDay { date: "2026-11-04".into(), cows: 0.0, goats: 6.0, sheep: 22.0 },
        SlaughterDay { date: "2026-11-05".into(), cows: 0.0, goats: 2.0, sheep: 5.0 },
        SlaughterDay { date: "2026-11-06".into(), cows: 0.0, goats: 1.0, sheep: 15.0 },
        SlaughterDay { date: "2026-11-07".into(), cows: 0.0, goats: 0.0, sheep: 16.0 },
        SlaughterDay { date: "2026-11-08".into(), cows: 0.0, goats: 1.0, sheep: 4.0 },
        SlaughterDay { date: "2026-11-09".into(), cows: 0.0, goats: 2.0, sheep: 0.0 },
        SlaughterDay { date: "2026-11-10".into(), cows: 1.0, goats: 0.0, sheep: 16.0 },
        SlaughterDay { date: "2026-11-11".into(), cows: 0.0, goats: 0.0, sheep: 0.0 },
        SlaughterDay { date: "2026-11-12".into(), cows: 0.0, goats: 1.0, sheep: 23.0 },
        SlaughterDay { date: "2026-11-13".into(), cows: 0.0, goats: 0.0, sheep: 6.0 },
        SlaughterDay { date: "2026-11-14".into(), cows: 0.0, goats: 2.0, sheep: 0.0 },
        SlaughterDay { date: "2026-11-15".into(), cows: 0.0, goats: 3.0, sheep: 12.0 },
        SlaughterDay { date: "2026-11-16".into(), cows: 0.0, goats: 0.0, sheep: 0.0 },
        SlaughterDay { date: "2026-11-17".into(), cows: 0.0, goats: 1.0, sheep: 9.0 },
        SlaughterDay { date: "2026-11-18".into(), cows: 0.0, goats: 0.0, sheep: 0.0 },
        SlaughterDay { date: "2026-11-19".into(), cows: 0.0, goats: 0.0, sheep: 3.0 },
        SlaughterDay { date: "2026-11-20".into(), cows: 3.0, goats: 2.0, sheep: 14.0 },
        SlaughterDay { date: "2026-11-21".into(), cows: 0.0, goats: 0.0, sheep: 16.0 },
        SlaughterDay { date: "2026-11-22".into(), cows: 0.0, goats: 0.0, sheep: 10.0 },
        SlaughterDay { date: "2026-11-23".into(), cows: 0.0, goats: 1.0, sheep: 7.0 },
        SlaughterDay { date: "2026-11-24".into(), cows: 0.0, goats: 0.0, sheep: 4.0 },
        SlaughterDay { date: "2026-11-25".into(), cows: 2.0, goats: 0.0, sheep: 31.0 },
        SlaughterDay { date: "2026-11-26".into(), cows: 0.0, goats: 0.0, sheep: 0.0 },
        SlaughterDay { date: "2026-11-27".into(), cows: 0.0, goats: 2.0, sheep: 23.0 },
        SlaughterDay { date: "2026-11-28".into(), cows: 0.0, goats: 0.0, sheep: 0.0 },
        SlaughterDay { date: "2026-11-29".into(), cows: 0.0, goats: 0.0, sheep: 18.0 },
        SlaughterDay { date: "2026-11-30".into(), cows: 0.0, goats: 5.0, sheep: 12.0 },
        SlaughterDay { date: "2026-12-01".into(), cows: 0.0, goats: 1.0, sheep: 10.0 },
        SlaughterDay { date: "2026-12-03".into(), cows: 1.0, goats: 3.0, sheep: 6.0 },
        SlaughterDay { date: "2026-12-04".into(), cows: 2.0, goats: 6.0, sheep: 10.0 },
        SlaughterDay { date: "2026-12-05".into(), cows: 0.0, goats: 1.0, sheep: 10.0 },
        SlaughterDay { date: "2026-12-06".into(), cows: 0.0, goats: 2.0, sheep: 13.0 },
        SlaughterDay { date: "2026-12-07".into(), cows: 0.0, goats: 0.0, sheep: 0.0 },
        SlaughterDay { date: "2026-12-08".into(), cows: 0.0, goats: 1.0, sheep: 16.0 },
        SlaughterDay { date: "2026-12-09".into(), cows: 0.0, goats: 0.0, sheep: 15.0 },
        SlaughterDay { date: "2026-12-10".into(), cows: 0.0, goats: 0.0, sheep: 0.0 },
        SlaughterDay { date: "2026-12-11".into(), cows: 0.0, goats: 4.0, sheep: 12.0 },
        SlaughterDay { date: "2026-12-12".into(), cows: 0.0, goats: 0.0, sheep: 5.0 },
        SlaughterDay { date: "2026-12-13".into(), cows: 0.0, goats: 0.0, sheep: 0.0 },
    ];
    db.slaughter_annual = vec![
        SlaughterMonth { year: 2026, month: 6, cows: 9.0, goats: 16.0, sheep: 273.0 },
        SlaughterMonth { year: 2026, month: 7, cows: 15.0, goats: 22.0, sheep: 284.0 },
        SlaughterMonth { year: 2026, month: 8, cows: 8.0, goats: 25.0, sheep: 303.0 },
        SlaughterMonth { year: 2026, month: 9, cows: 10.0, goats: 27.0, sheep: 286.0 },
        SlaughterMonth { year: 2026, month: 10, cows: 8.0, goats: 32.0, sheep: 291.0 },
    ];
    db
}

#[test]
fn annual_totals_match_matching() {
    // matching: السنوي = المستورد (يونيو–أكتوبر) + تجميع اليومي للشهور اللي خلصت (نوفمبر)
    // الناتج عند matching: خراف 1723، ماعز 151، أبقار 57 — وديسمبر لسه «جارٍ» مش داخل.
    let v = annual_view_at(&db(), 2026, "2026-12");
    assert_eq!(v.totals.sheep, 1723.0, "خراف");
    assert_eq!(v.totals.goats, 151.0, "ماعز");
    assert_eq!(v.totals.cows, 57.0, "أبقار");
    // الرصيد الافتتاحي زي matching
    assert_eq!(v.opening.sheep, 3.0);
    assert_eq!(v.opening.goats, 1.0);
    assert_eq!(v.opening.cows, 1.0);
    // ديسمبر جارٍ: أرقامه معروضة بس مش محسوبة في إجمالي السنة
    let dec = v.rows.iter().find(|r| r.month == 12).expect("ديسمبر");
    assert!(dec.current);
    assert_eq!(dec.sheep_text, "97");
    assert_eq!(dec.goats_text, "18");
    assert_eq!(dec.cows_text, "3");
    // نوفمبر اتجمّع تلقائي من اليومي
    let nov = v.rows.iter().find(|r| r.month == 11).expect("نوفمبر");
    assert_eq!(nov.sheep_text, "286");
    assert_eq!(nov.goats_text, "29");
    assert_eq!(nov.cows_text, "7");
    assert_eq!(nov.status, "تجميع تلقائي");
    // يونيو مستورد ومش متجمّع من اليومي
    let jun = v.rows.iter().find(|r| r.month == 6).expect("يونيو");
    assert_eq!(jun.sheep_text, "273");
    assert_eq!(jun.status, "مستورد");
}

#[test]
fn daily_month_totals_match_matching() {
    // ديسمبر عند matching: 12 صف، خراف 97، ماعز 18، أبقار 3
    let v = daily_view(&db(), "2026-12");
    assert_eq!(v.rows.len(), 12);
    assert_eq!(v.totals.sheep, 97.0);
    assert_eq!(v.totals.goats, 18.0);
    assert_eq!(v.totals.cows, 3.0);
    // نوفمبر: 30 صف، خراف 286، ماعز 29، أبقار 7
    let n = daily_view(&db(), "2026-11");
    assert_eq!(n.rows.len(), 30);
    assert_eq!(n.totals.sheep, 286.0);
    assert_eq!(n.totals.goats, 29.0);
    assert_eq!(n.totals.cows, 7.0);
}

#[test]
fn no_double_counting_between_stored_and_daily() {
    // لو نفس الشهر متسجل مستورد وفيه يوميات، لازم يتجمعوا مرة واحدة بس
    let mut db = db();
    db.slaughter_daily.push(SlaughterDay { date: "2026-06-30".into(), cows: 0.0, goats: 0.0, sheep: 1.0 });
    let v = annual_view_at(&db, 2026, "2026-12");
    let jun = v.rows.iter().find(|r| r.month == 6).expect("يونيو");
    assert_eq!(jun.sheep_text, "274");
    assert_eq!(jun.status, "مستورد + تجميع");
}
