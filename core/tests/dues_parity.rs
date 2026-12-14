// اختبار مطابقة المستحقات مع برنامج matching على نفس الداتا الحقيقية (بالقرش).
// المرجع: matching/hesabat_.py → compute(): dues = مجموع (المدفوع − الإجمالي) للتجار
// الداخلين في الملخص + البنود الإضافية. والمطابقة: البنك + النقدية + المستحقات − البرنامج = الصافي.
use sahl_core::model::*;
use sahl_core::recon;

fn db() -> Db {
    let mut db = Db::default();
    db.accounts = vec![Named {
        id: 2, name: "الموردون".into(), service: false, last_price: None, opening: 0.0, person: None,
        subs: vec![
            Named { id: 21, name: "جيرا".into(), service: false, last_price: None, opening: 0.0, person: None, subs: vec![] },
            Named { id: 22, name: "عيسي".into(), service: false, last_price: None, opening: 0.0, person: None, subs: vec![] },
            Named { id: 23, name: "زولا".into(), service: false, last_price: None, opening: 0.0, person: None, subs: vec![] },
            Named { id: 24, name: "شعبان".into(), service: false, last_price: None, opening: 0.0, person: None, subs: vec![] },
        ],
    }];
    db.trader_rows = vec![
        TraderRow { acc: 2, sub: 21, date: "2026-09-22".into(), note: "ترحيل".into(), qty: 1.0, cows: 0.0, goats: 26.0, sheep: 165.0, price: 0.0, total: 164176.0, paid: 164935.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-09-11".into(), note: "إطعام الجمعة".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 172.0, total: 172.0, paid: 50000.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-09-18".into(), note: "إطعام الجمعة".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 130.0, total: 130.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-09-25".into(), note: "إطعام الجمعة".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 130.0, total: 130.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-09-22".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 9.0, price: 800.0, total: 7200.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-09-23".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 17.0, price: 800.0, total: 13600.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-09-26".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 10.0, price: 800.0, total: 8000.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-10-03".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 20.0, price: 800.0, total: 16000.0, paid: -4000.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-10-02".into(), note: "إطعام الجمعة".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 140.0, total: 140.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-10-09".into(), note: "إطعام الجمعة".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 120.0, total: 120.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-10-16".into(), note: "إطعام الجمعة".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 130.0, total: 130.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-10-23".into(), note: "إطعام الجمعة".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 130.0, total: 130.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "None".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 5.0, price: 800.0, total: 4000.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-10-26".into(), note: "من عيسى".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 0.0, total: 0.0, paid: 4000.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-10-30".into(), note: "إطعام الجمعة".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 755.0, total: 755.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-11-10".into(), note: "بنزين توزيع المصاحف".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 300.0, total: 300.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-11-06".into(), note: "إطعام الجمعة".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 130.0, total: 130.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-11-14".into(), note: "إطعام الجمعة".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 130.0, total: 130.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-11-20".into(), note: "إطعام الجمعة".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 130.0, total: 130.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-11-27".into(), note: "إطعام الجمعة".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 130.0, total: 130.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-12-02".into(), note: "تذكرة القطار".into(), qty: 2.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 505.0, total: 1010.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-12-03".into(), note: "الفندق".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 415.0, total: 415.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-12-04".into(), note: "تكاليف الإطعام".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 130.0, total: 130.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-12-05".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 0.0, total: 0.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-12-06".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 0.0, total: 0.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 21, date: "2026-12-07".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 0.0, total: 0.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-01".into(), note: "ترحيل".into(), qty: 0.0, cows: 61.0, goats: 79.0, sheep: 686.0, price: 0.0, total: 1280445.0, paid: 1310130.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-04".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 35.0, price: 800.0, total: 28000.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "".into(), qty: 0.0, cows: 2.0, goats: 0.0, sheep: 0.0, price: 4300.0, total: 8600.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "بنزين".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 500.0, total: 500.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "اوراق".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 125.0, total: 125.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "رصيد".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 50.0, total: 50.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-05".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 10.0, price: 800.0, total: 8000.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 13.0, price: 800.0, total: 10400.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-06".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 6.0, price: 800.0, total: 4800.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 15.0, sheep: 0.0, price: 700.0, total: 10500.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "أوراق الذبح".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 30.0, total: 30.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-07".into(), note: "الفلوس لزولا".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 14.0, price: 800.0, total: 11200.0, paid: -27000.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "تنظيف السيارة".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 50.0, total: 50.0, paid: 100000.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "رواتب إلا مقدد".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 11900.0, total: 11900.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "أوراق الذبح".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 30.0, total: 30.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "مصروفات البنك".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 150.0, total: 150.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-08".into(), note: "بنزين".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 500.0, total: 500.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "راتب مقداد".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 1800.0, total: 1800.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-09".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 11.0, price: 800.0, total: 8800.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-10".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 3.0, price: 800.0, total: 2400.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "".into(), qty: 0.0, cows: 2.0, goats: 0.0, sheep: 0.0, price: 4300.0, total: 8600.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "أوراق الذبح".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 160.0, total: 160.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-11".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 5.0, price: 800.0, total: 4000.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-12".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 6.0, price: 800.0, total: 4800.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "بنزين".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 500.0, total: 500.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-13".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 0.0, total: 0.0, paid: 100000.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-14".into(), note: "الأموال لزولا".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 20.0, price: 800.0, total: 16000.0, paid: -21000.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "بنزين".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 500.0, total: 500.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-15".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 7.0, price: 800.0, total: 5600.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "".into(), qty: 0.0, cows: 2.0, goats: 0.0, sheep: 0.0, price: 4300.0, total: 8600.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "مصروفات البنك".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 150.0, total: 150.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-16".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 14.0, price: 800.0, total: 11200.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-17".into(), note: "بنزين".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 500.0, total: 500.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-18".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 0.0, total: 0.0, paid: 100000.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "لزولا".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 0.0, total: 0.0, paid: -17000.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "مصروفات البنك".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 150.0, total: 150.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-20".into(), note: "أوراق الذبح".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 50.0, total: 50.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "أوراق الذبح".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 60.0, total: 60.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "رصيد".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 50.0, total: 50.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "بنزين".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 500.0, total: 500.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-21".into(), note: "أوراق الذبح".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 100.0, total: 100.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-22".into(), note: "أوراق الذبح".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 50.0, total: 50.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-23".into(), note: "أوراق الذبح".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 30.0, total: 30.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-24".into(), note: "أوراق الذبح".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 10.0, total: 10.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "دواء".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 85.0, total: 85.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-25".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 67.0, price: 780.0, total: 52260.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "بنزين".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 500.0, total: 500.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "أوراق الذبح".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 70.0, total: 70.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "رصيد".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 50.0, total: 50.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-26".into(), note: "أوراق الذبح".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 80.0, total: 80.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "رصيد".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 20.0, total: 20.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-29".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 28.0, price: 780.0, total: 21840.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "أوراق الذبح".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 100.0, total: 100.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "None".into(), note: "بنزين".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 500.0, total: 500.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-30".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 11.0, price: 780.0, total: 8580.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-11-30".into(), note: "أوراق الذبح".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 60.0, total: 60.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-12-01".into(), note: "أوراق الذبح".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 50.0, total: 50.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-12-03".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 2.0, price: 780.0, total: 1560.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-12-04".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 18.0, price: 780.0, total: 14040.0, paid: 100000.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-12-04".into(), note: "بنزين".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 500.0, total: 500.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-12-04".into(), note: "أوراق".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 110.0, total: 110.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-12-04".into(), note: "رصيد".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 50.0, total: 50.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-12-04".into(), note: "مصروفات البنك".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 150.0, total: 150.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-12-05".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 10.0, price: 780.0, total: 7800.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-12-05".into(), note: "أوراق".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 45.0, total: 45.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-12-06".into(), note: "رصيد للمؤسسة".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 350.0, total: 350.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-12-06".into(), note: "بنزين".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 500.0, total: 500.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-12-06".into(), note: "أوراق".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 65.0, total: 65.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-12-06".into(), note: "رواتب".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 13900.0, total: 13900.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-12-08".into(), note: "كهرباء".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 800.0, total: 800.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-12-08".into(), note: "بنزين".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 500.0, total: 500.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-12-09".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 55.0, price: 780.0, total: 42900.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-12-09".into(), note: "".into(), qty: 0.0, cows: 2.0, goats: 0.0, sheep: 0.0, price: 4300.0, total: 8600.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-12-09".into(), note: "تنظيف السيارة".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 50.0, total: 50.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-12-09".into(), note: "دواء الأرز (سم فئران)".into(), qty: 1.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 50.0, total: 50.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-12-09".into(), note: "أرز".into(), qty: 10.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 600.0, total: 6000.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 22, date: "2026-12-12".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 0.0, total: 0.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 23, date: "2026-11-03".into(), note: "ترحيل".into(), qty: 0.0, cows: 0.0, goats: 43.0, sheep: 494.0, price: 0.0, total: 418560.0, paid: 415360.0, imported: true },
        TraderRow { acc: 2, sub: 23, date: "2026-11-02".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 16.0, price: 800.0, total: 12800.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 23, date: "2026-11-04".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 2.0, price: 800.0, total: 1600.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 23, date: "2026-11-06".into(), note: "من عيسى".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 12.0, price: 800.0, total: 9600.0, paid: 27000.0, imported: true },
        TraderRow { acc: 2, sub: 23, date: "2026-11-08".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 4.0, price: 800.0, total: 3200.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 23, date: "2026-11-09".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 4.0, price: 800.0, total: 3200.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 23, date: "2026-11-10".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 18.0, price: 800.0, total: 14400.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 23, date: "2026-11-14".into(), note: "من عيسى".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 8.0, price: 800.0, total: 6400.0, paid: 21000.0, imported: true },
        TraderRow { acc: 2, sub: 23, date: "2026-11-15".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 10.0, price: 800.0, total: 8000.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 23, date: "2026-11-18".into(), note: "من عيسى".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 0.0, total: 0.0, paid: 17000.0, imported: true },
        TraderRow { acc: 2, sub: 23, date: "2026-12-09".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 4.0, price: 780.0, total: 3120.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 23, date: "2026-12-11".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 10.0, price: 850.0, total: 8500.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "None".into(), note: "".into(), qty: 0.0, cows: 1.0, goats: 5.0, sheep: 98.0, price: 870.0, total: 88090.0, paid: 88100.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "2026-08-04".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 2.0, price: 780.0, total: 1560.0, paid: 1550.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "2026-08-24".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 4.0, price: 780.0, total: 3120.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "2026-08-25".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 5.0, price: 750.0, total: 3750.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "2026-08-26".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 0.0, total: 0.0, paid: 6900.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "2026-08-27".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 11.0, price: 750.0, total: 8250.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "2026-08-28".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 2.0, price: 750.0, total: 1500.0, paid: 9700.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "2026-09-05".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 2.0, sheep: 0.0, price: 700.0, total: 1400.0, paid: 1420.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "2026-09-06".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 6.0, price: 750.0, total: 4500.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "None".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 5.0, sheep: 0.0, price: 700.0, total: 3500.0, paid: 8000.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "2026-09-07".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 1.0, price: 750.0, total: 750.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "None".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 3.0, sheep: 0.0, price: 700.0, total: 2100.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "2026-09-09".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 1.0, sheep: 0.0, price: 700.0, total: 700.0, paid: 3550.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "2026-09-10".into(), note: "باراكا".into(), qty: 0.0, cows: 1.0, goats: 0.0, sheep: 0.0, price: 4300.0, total: 4300.0, paid: 4200.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "2026-09-10".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 2.0, price: 750.0, total: 1500.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "None".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 6.0, sheep: 0.0, price: 700.0, total: 4200.0, paid: 5800.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "2026-09-12".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 1.0, price: 770.0, total: 770.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "None".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 2.0, sheep: 0.0, price: 700.0, total: 1400.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "2026-09-17".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 0.0, total: 0.0, paid: 2170.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "2026-09-23".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 2.0, price: 800.0, total: 1600.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "2026-09-24".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 3.0, price: 800.0, total: 2400.0, paid: 0.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "2026-09-25".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 0.0, price: 0.0, total: 0.0, paid: 4000.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "2026-09-26".into(), note: "باراكا".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 2.0, price: 800.0, total: 1600.0, paid: 1600.0, imported: true },
        TraderRow { acc: 2, sub: 24, date: "2026-12-11".into(), note: "".into(), qty: 0.0, cows: 0.0, goats: 0.0, sheep: 6.0, price: 800.0, total: 4800.0, paid: 4800.0, imported: true },
    ];
    db.recon.extras = vec![
        ReconItem { name: "راتب إسلام (يوضع بالسالب)".into(), amount: -3000.0 },
        ReconItem { name: "شحن كهرباء".into(), amount: 0.0 },
        ReconItem { name: "مصاريف إسلام".into(), amount: 2468.0 },
        ReconItem { name: "مصاريف سفر خاصة بإسلام".into(), amount: 865.0 },
        ReconItem { name: "بخاخة".into(), amount: 200.0 },
        ReconItem { name: "إسلام".into(), amount: 185.0 },
        ReconItem { name: "بند جديد".into(), amount: 0.0 },
    ];
    db.recon.banks = vec![
        ReconItem { name: "بنك أكرم".into(), amount: 4735.0 },
        ReconItem { name: "بنك عيسى".into(), amount: 0.0 },
        ReconItem { name: "M-Pesa".into(), amount: 115.0 },
    ];
    db.recon.cash = 87450.0;
    db.recon.prog_bank = 0.0;
    db.recon.prog_cash = 95760.0;
    db
}

#[test]
fn dues_equal_matching_to_the_piaster() {
    let db = db();
    let t = recon::totals(&db);
    // matching: المستحقات = 1,932 من أرصدة التجار + 718 بنود = 2,650.00
    assert!((t.dues - 2650.0).abs() < 0.005, "المستحقات: {}", t.dues);
    // البنوك الفعلية 4,850.00 والنقدية 87,450.00
    assert!((t.bank - 4850.0).abs() < 0.005, "البنك: {}", t.bank);
    // الإجمالي 94,950.00 وإجمالي البرنامج 95,760.00 والصافي −810.00 (فرق حقيقي عند إسلام)
    assert!((t.total - 94950.0).abs() < 0.005, "الإجمالي: {}", t.total);
    assert!((t.prog - 95760.0).abs() < 0.005, "البرنامج: {}", t.prog);
    assert!((t.net + 810.0).abs() < 0.005, "الصافي: {}", t.net);
}

#[test]
fn each_trader_balance_matches_matching() {
    // أرصدة التجار بنفس اتفاقية دفتر المورد (موجب = عليه): جيرا +2,123 | عيسي −13,075 | زولا +9,020 | شعبان 0
    // وهي نفس أرقام matching بس بإشارة الدفتر
    let db = db();
    let expect = [(21u32, 2123.0), (22, -13075.0), (23, 9020.0), (24, 0.0)];
    for (sub, want) in expect {
        let got = recon::sub_balance(&db, 2, sub);
        assert!((got - want).abs() < 0.005, "حساب {}: {} بدل {}", sub, got, want);
    }
}

#[test]
fn excluding_a_trader_changes_dues_by_his_balance() {
    let mut db = db();
    db.recon.off = vec![(2, 22)]; // استبعد عيسي
    let t = recon::totals(&db);
    assert!((t.dues - (2650.0 - 13075.0)).abs() < 0.005, "المستحقات بعد الاستبعاد: {}", t.dues);
}
