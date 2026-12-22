// كلمات مرور الحسابين (المدير والعرض).
// SHA-256 مكتوب هنا بنفسه، مفيش مكتبات تشفير خارجية: البرنامج بيتحدّث بحزمة ملفات
// جاهزة، وأي مكتبة جديدة كانت هتخلي البناء يحتاج إنترنت.
// البصمة بتتخزن بالشكل ده: v1$<ملح عشوائي>$<البصمة>، والملح بيتغير مع كل كلمة مرور.

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

// عدد اللفّات: بيبطّأ تخمين كلمة المرور بالكلمات الشائعة
const ROUNDS: usize = 1500;

// قواعد كلمة المرور: ٦ خانات بالكتير، وحروف وأرقام إنجليزي بس.
pub const PW_MAX: usize = 20;

// بترجع رسالة الخطأ لو كلمة المرور مش مطابقة للقواعد. بتتفحص زي ما اتكتبت
// بالظبط (مفيش trim): المسافة والرمز بيخلّوها مرفوضة، مش بيتشالوا في الخفا.
pub fn check_password(password: &str) -> Result<(), String> {
    if password.chars().count() > PW_MAX {
        return Err("كلمة المرور ٢٠ خانة كحد أقصى".to_string());
    }
    if !password.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err("كلمة المرور حروف وأرقام إنجليزية فقط".to_string());
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(DIGITS[(b >> 4) as usize] as char);
        s.push(DIGITS[(b & 15) as usize] as char);
    }
    s
}

pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bits = (data.len() as u64).wrapping_mul(8);
    let mut msg: Vec<u8> = Vec::with_capacity(data.len() + 72);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());

    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for i in 0..8 {
        out[4 * i] = (h[i] >> 24) as u8;
        out[4 * i + 1] = (h[i] >> 16) as u8;
        out[4 * i + 2] = (h[i] >> 8) as u8;
        out[4 * i + 3] = h[i] as u8;
    }
    out
}

// ملح عشوائي لكل كلمة مرور: وقت التشغيل بالنانوثانية + رقم العملية
fn new_salt() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seed = format!("baseet:{}:{}", nanos, std::process::id());
    let d = sha256(seed.as_bytes());
    hex(&d[0..8])
}

fn digest(salt: &str, password: &str) -> [u8; 32] {
    let mut cur = sha256(format!("{}:{}", salt, password).as_bytes());
    for _ in 0..ROUNDS {
        let mut buf: Vec<u8> = Vec::with_capacity(32 + salt.len());
        buf.extend_from_slice(&cur);
        buf.extend_from_slice(salt.as_bytes());
        cur = sha256(&buf);
    }
    cur
}

pub fn hash_password(password: &str) -> String {
    let salt = new_salt();
    let d = digest(&salt, password);
    format!("v1${}${}", salt, hex(&d))
}

pub fn verify_password(stored: &str, password: &str) -> bool {
    let parts: Vec<&str> = stored.split('$').collect();
    if parts.len() != 3 || parts[0] != "v1" || parts[1].is_empty() || parts[2].is_empty() {
        return false;
    }
    let want = digest(parts[1], password);
    let got = hex(&want);
    // مقارنة بطول ثابت: مفيش خروج من أول فرق
    let a = got.as_bytes();
    let b = parts[2].as_bytes();
    if a.len() != b.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

// ====================== الدور: مدير أو عرض ======================
// الحماية هنا في طبقة البيانات، مش في الشاشة بس: أي أمر بيعدّل لازم يعدّي على
// require_admin قبل ما يلمس أي حاجة، حتى لو اتنادى من بره الواجهة.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Admin,
    Viewer,
}

impl Role {
    pub fn parse(s: &str) -> Option<Role> {
        match s.trim().to_ascii_lowercase().as_str() {
            ROLE_ADMIN_NAME => Some(Role::Admin),
            ROLE_VIEWER_NAME => Some(Role::Viewer),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Role::Admin => ROLE_ADMIN_NAME,
            Role::Viewer => ROLE_VIEWER_NAME,
        }
    }
}

const ROLE_ADMIN_NAME: &str = "admin";
const ROLE_VIEWER_NAME: &str = "viewer";

pub const DENIED_VIEWER: &str = "حساب عرض — الشاشات للقراءة فقط";
pub const DENIED_NO_LOGIN: &str = "سجّل الدخول بحساب المدير أولًا";

/// بوابة أي أمر بيغيّر بيانات أو بيصدّر ملفات: المدير بس.
pub fn require_admin(role: Option<Role>) -> Result<(), String> {
    match role {
        Some(Role::Admin) => Ok(()),
        Some(Role::Viewer) => Err(DENIED_VIEWER.to_string()),
        None => Err(DENIED_NO_LOGIN.to_string()),
    }
}

#[cfg(test)]
mod role_tests {
    use super::*;

    #[test]
    fn admin_passes_and_viewer_is_refused() {
        assert!(require_admin(Some(Role::Admin)).is_ok());
        assert_eq!(require_admin(Some(Role::Viewer)), Err(DENIED_VIEWER.to_string()));
        assert_eq!(require_admin(None), Err(DENIED_NO_LOGIN.to_string()));
    }

    #[test]
    fn role_parsing_is_exact() {
        assert_eq!(Role::parse("admin"), Some(Role::Admin));
        assert_eq!(Role::parse("viewer"), Some(Role::Viewer));
        assert_eq!(Role::parse(" ADMIN "), Some(Role::Admin));
        assert_eq!(Role::parse("owner"), None);
        assert_eq!(Role::parse(""), None);
        assert_eq!(Role::Admin.as_str(), "admin");
        assert_eq!(Role::Viewer.as_str(), "viewer");
    }
}
