// تقدير عرض النص بالبكسل — نفس نموذج الملف المرجعي بتاع المستخدم:
// عرض تقريبي لكل حرف بوحدة em، × مقاس الخط × 96/72، × 1.07 لو عريض.

/// هامش إضافي حول المحتوى: 5 بكسل يمين + 5 بكسل يسار
pub const EXTRA_PADDING_PX: f64 = 10.0;
/// تقدير للهامش الداخلي اللي إكسل بيضيفه
pub const EXCEL_INNER_MARGIN_PX: f64 = 4.0;
/// أقصى عرض لعمود «ملاحظات»؛ اللي يزيد عليه يلتف في سطر تاني بدل ما يوسّع الصفحة
pub const NOTES_MAX_WIDTH_PX: f64 = 360.0;

/// عرض تقريبي للحرف بوحدة em
pub fn char_em(ch: char) -> f64 {
    let o = ch as u32;
    if (0x064B..=0x065F).contains(&o) || o == 0x0670 {
        return 0.0; // تشكيل عربي: بلا عرض
    }
    if ch == ' ' || ch == '\u{a0}' {
        return 0.28;
    }
    if ch.is_ascii_digit() || ('\u{0660}'..='\u{0669}').contains(&ch) {
        return 0.56;
    }
    if (0x0600..=0x06FF).contains(&o) || (0x0750..=0x077F).contains(&o) || (0xFB50..=0xFEFF).contains(&o) {
        return 0.52;
    }
    if ".,:;|!'\"".contains(ch) {
        return 0.30;
    }
    if "-–/()".contains(ch) {
        return 0.36;
    }
    if ch.is_uppercase() {
        0.66
    } else {
        0.55
    }
}

/// عرض النص بالبكسل عند مقاس خط بالنقط (9 يعني 9pt)
pub fn text_px(text: &str, size_pt: f64, bold: bool) -> f64 {
    let factor = size_pt * 96.0 / 72.0 * if bold { 1.07 } else { 1.0 };
    text.split('\n')
        .map(|line| line.chars().map(char_em).sum::<f64>() * factor)
        .fold(0.0, f64::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arabic_letters_and_digits_have_the_reference_weights() {
        assert_eq!(char_em('ب'), 0.52);
        assert_eq!(char_em('1'), 0.56);
        assert_eq!(char_em(' '), 0.28);
        assert_eq!(char_em(','), 0.30);
        assert_eq!(char_em('/'), 0.36);
        assert_eq!(char_em('A'), 0.66);
        assert_eq!(char_em('a'), 0.55);
        assert_eq!(char_em('\u{064E}'), 0.0);
    }

    #[test]
    fn bold_is_seven_percent_wider() {
        let r = text_px("رصيد سابق", 9.0, false);
        let b = text_px("رصيد سابق", 9.0, true);
        assert!((b / r - 1.07).abs() < 1e-9, "{} {}", r, b);
    }

    #[test]
    fn size_in_points_becomes_pixels() {
        assert!((text_px("م", 9.0, false) - 6.24).abs() < 1e-6);
    }
}
