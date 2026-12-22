// بصمة كلمة مرور بالشكل اللي البرنامج بيستخدمه، تتحط في جدول auth في قاعدة البيانات (database/baseet.db).
// الاستخدام: cargo run --example hash_password -- abc123
// (الشرح الكامل في docs/password-reset.md)

fn main() {
    let Some(pw) = std::env::args().nth(1) else {
        eprintln!("الاستخدام: hash_password <كلمة المرور>");
        std::process::exit(2);
    };
    if let Err(e) = baseet_core::auth::check_password(&pw) {
        eprintln!("{}", e);
        std::process::exit(2);
    }
    println!("{}", baseet_core::auth::hash_password(&pw));
}
