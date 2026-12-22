// اختبار: ترتيب الحسابات الفرعية وربطها بالأشخاص بيتحفظوا في قاعدة البيانات ويرجعوا بعد إعادة التحميل
use baseet_core::db::{load_db, open_db, save_db};
use baseet_core::lists::{add_sub, reorder_sub, set_sub_person};
use baseet_core::model::{Db, Named, Person};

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
fn sub_order_and_person_survive_reload() {
    let dir = std::env::temp_dir().join(format!("sahl_test_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sub_order.db");
    let _ = std::fs::remove_file(&path);
    let conn = open_db(path.to_str().unwrap()).unwrap();

    let mut db = Db::default();
    db.accounts.push(named(1, "حساب تجربة"));
    db.persons.push(Person {
        id: 7,
        name: "شخص تجربة".to_string(),
        employee: false,
        supplier: true,
        customer: false,
    });

    add_sub(&mut db, 0, "أول", None).unwrap();
    add_sub(&mut db, 0, "تاني", None).unwrap();
    add_sub(&mut db, 0, "تالت", Some(7)).unwrap();
    // نسحب «أول» بعد «تالت»
    reorder_sub(&mut db, 0, 0, 2).unwrap();
    set_sub_person(&mut db, 0, 0, Some(7)).unwrap();

    save_db(&conn, &db).unwrap();
    let back = load_db(&conn).unwrap();

    let names: Vec<String> = back.accounts[0].subs.iter().map(|s| s.name.clone()).collect();
    assert_eq!(names, vec!["تاني", "تالت", "أول"], "ترتيب الحسابات الفرعية لم يُحفظ");
    assert_eq!(back.accounts[0].subs[0].person, Some(7), "ربط الشخص لم يُحفظ");
    assert_eq!(back.accounts[0].subs[1].person, Some(7), "ربط الشخص لم يُحفظ");

    let _ = std::fs::remove_file(&path);
}
