use chrono::NaiveDate;

pub fn norm_digits(s: &str) -> String {
    s.trim()
        .chars()
        .map(|c| match c {
            '٠'..='٩' => char::from_digit(c as u32 - '٠' as u32, 10).unwrap(),
            '۰'..='۹' => char::from_digit(c as u32 - '۰' as u32, 10).unwrap(),
            _ => c,
        })
        .collect()
}

pub fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(&norm_digits(s), "%Y-%m-%d").ok()
}

// عرض التاريخ للمستخدم: يوم/شهر/سنة (13/12/2026).
// التخزين والحساب والفرز بيفضلوا ISO (2026-12-13) — التحويل للعرض بس.
pub fn fmt_date(iso: &str) -> String {
    match parse_date(iso) {
        Some(d) => d.format("%d/%m/%Y").to_string(),
        None => iso.to_string(),
    }
}

pub fn group_int(digits: &str) -> String {
    let n = digits.chars().count();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (n - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

// الكمية: حتى 3 أرقام عشرية بدون أصفار زائدة، مع فواصل الآلاف
pub fn fmt_qty(x: f64) -> String {
    let s = format!("{:.3}", x.abs());
    let (i, f) = s.split_once('.').unwrap();
    let f = f.trim_end_matches('0');
    let sign = if x < -0.0005 { "-" } else { "" };
    if f.is_empty() {
        format!("{}{}", sign, group_int(i))
    } else {
        format!("{}{}.{}", sign, group_int(i), f)
    }
}

// المبالغ: بنخفي ".00" (الصفرين) لو الرقم صحيح، ونفضّل الكسور لو موجودة
pub fn fmt_money(x: f64) -> String {
    let s = format!("{:.2}", x.abs());
    let (i, f) = s.split_once('.').unwrap();
    let sign = if x < -0.005 { "-" } else { "" };
    if f == "00" {
        format!("{}{}", sign, group_int(i))
    } else {
        format!("{}{}.{}", sign, group_int(i), f)
    }
}

// حقول الأرقام: مفيش حروف. 1 = أرقام صحيحة فقط (الأكواد)، 2 = تاريخ (أرقام و -)
pub fn digits_only(s: &str) -> String {
    norm_digits(s).chars().filter(|c| c.is_ascii_digit()).collect()
}

// يقبل الأرقام العربية، وفواصل الآلاف (1,000,000)، والفاصلة العشرية (. أو ٫)
//
// الفاصلة العادية (أو ٬) مقبولة كفاصل آلاف بس: لازم بعدها ٣ أرقام بالظبط
// والأول قبلها ١..٣ أرقام. أي فاصلة تانية بترجع None بدل ما تتشال في الخفا —
// «12,5» كانت بتتقرا ١٢٥، و«1.234,56» كانت بتتقرا حوالي جنيه.
// الفاصلة العربية «،» مش فاصل آلاف، فبترفض على طول (يعني «١٢،٥» مرفوضة).
pub fn parse_num(s: &str) -> Option<f64> {
    let t = norm_digits(s).trim().to_string();
    if t.is_empty() || t.contains('\u{060c}') {
        return None;
    }
    // نفصل العلامة والجزء العشري قبل ما نفحص فواصل الآلاف
    let (sign, body) = match t.strip_prefix('-') {
        Some(r) => ("-", r),
        None => ("", t.as_str()),
    };
    let body = body.strip_prefix('+').unwrap_or(body);
    let (int_part, frac_part) = match body.char_indices().find(|(_, c)| *c == '.' || *c == '\u{066b}') {
        Some((i, c)) => (&body[..i], Some(&body[i + c.len_utf8()..])),
        None => (body, None),
    };
    let digits = |x: &str| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit());
    if let Some(f) = frac_part {
        if !digits(f) {
            return None;
        }
    }
    let groups: Vec<&str> = int_part.split([',', '\u{066c}']).collect();
    if groups.len() == 1 {
        if !digits(groups[0]) {
            return None;
        }
    } else {
        // أول مجموعة ١..٣ أرقام، والباقي ٣ أرقام بالظبط
        if groups[0].is_empty() || groups[0].len() > 3 || !digits(groups[0]) {
            return None;
        }
        if groups[1..].iter().any(|g| g.len() != 3 || !digits(g)) {
            return None;
        }
    }
    let mut num = String::from(sign);
    for g in &groups {
        num.push_str(g);
    }
    if let Some(f) = frac_part {
        num.push('.');
        num.push_str(f);
    }
    num.parse::<f64>().ok().filter(|v| v.is_finite())
}
