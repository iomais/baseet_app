// توقيع حزم التحديث.
//
// كل حزمة تحديث لازم يكون جنبها ملف توقيع بنفس الاسم + `.sig`، ومحتواه توقيع
// RSA (PKCS#1 v1.5 مع SHA-256) على بايتات الحزمة بالمفتاح الخاص اللي بره البرنامج.
// البرنامج جوّاه المفتاح العام بس (الملف اللي جنب الملف ده)، فمحدش يقدر يعمل حزمة
// مقبولة من غير المفتاح الخاص. حزمة من غير توقيع أو بتوقيع مفتاح تاني بتترفض
// قبل ما أي ملف يتغيّر.

use std::path::{Path, PathBuf};

/// لاحقة ملف التوقيع
pub const SIG_SUFFIX: &str = ".sig";

/// المفتاح العام اللي الحزم بتتقبل بيه. بيتغيّر بس لو المفتاح الخاص اتغيّر،
/// وساعتها أي نسخة قديمة عند المستخدم مش هتقبل تحديثات من المفتاح الجديد.
pub const PUBLIC_KEY_PEM: &str = include_str!("baseet-signing.pub");

pub const MISSING_SIG: &str = "الحزمة دي مش موقّعة، فمش هتتثبت. نزّل ملف التوقيع اللي جنبها من صفحة الإصدار (نفس اسم الحزمة وزوّد عليه .sig) وحطه جنب الحزمة في نفس المجلد، وبعدها جرّب تاني.";
pub const BAD_SIG: &str = "توقيع الحزمة مش صح. الملف ده مش نسخة رسمية من البرنامج، فمش هيتثبت.";
pub const BROKEN_SIG: &str = "ملف التوقيع اللي جنب الحزمة تالف أو ناقص. نزّله تاني من صفحة الإصدار وجرّب.";

// مسار الحزمة ومسار التوقيع من الملف اللي المستخدم اختاره.
// يقبل إنه يختار الحزمة نفسها أو ملف التوقيع.
pub fn resolve(picked: &Path) -> (PathBuf, PathBuf) {
    let name = picked.to_string_lossy().to_string();
    if let Some(base) = name.strip_suffix(SIG_SUFFIX) {
        // اختار ملف التوقيع: الحزمة هي الاسم من غيره
        let pkg = PathBuf::from(base);
        if pkg.exists() {
            return (pkg, picked.to_path_buf());
        }
        // يمكن الحزمة اسمها .zip وملف التوقيع من غير .zip
        let with_zip = PathBuf::from(format!("{}.zip", base));
        if with_zip.exists() {
            return (with_zip, picked.to_path_buf());
        }
        return (pkg, picked.to_path_buf());
    }
    let sig = PathBuf::from(format!("{}{}", name, SIG_SUFFIX));
    (picked.to_path_buf(), sig)
}

// توقيع بايتات مع مفتاح عام معيّن. الاختبارات بتستخدمه بمفاتيح تجريبية.
pub fn verify_bytes(pub_pem: &str, data: &[u8], sig_b64: &str) -> Result<(), String> {
    use rsa::pkcs1v15::Pkcs1v15Sign;
    use rsa::pkcs8::DecodePublicKey;
    use rsa::RsaPublicKey;
    use sha2::{Digest, Sha256};

    let clean: String = sig_b64.chars().filter(|c| !c.is_whitespace()).collect();
    if clean.is_empty() {
        return Err(BROKEN_SIG.to_string());
    }
    let sig = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &clean)
        .map_err(|_| BROKEN_SIG.to_string())?;
    let key = RsaPublicKey::from_public_key_pem(pub_pem).map_err(|_| BAD_SIG.to_string())?;
    let digest = Sha256::digest(data);
    key.verify(Pkcs1v15Sign::new::<Sha256>(), &digest, &sig).map_err(|_| BAD_SIG.to_string())
}

// نفس التحقق، بس للحزمة على القرص: بيتقرا الملف على مراحل مش كله في الذاكرة.
pub fn verify_package(package: &Path, sig_path: &Path) -> Result<(), String> {
    use rsa::pkcs1v15::Pkcs1v15Sign;
    use rsa::pkcs8::DecodePublicKey;
    use rsa::RsaPublicKey;
    use sha2::{Digest, Sha256};

    if !sig_path.exists() {
        return Err(MISSING_SIG.to_string());
    }
    let sig_b64 = std::fs::read_to_string(sig_path).map_err(|_| BROKEN_SIG.to_string())?;
    let clean: String = sig_b64.chars().filter(|c| !c.is_whitespace()).collect();
    if clean.is_empty() {
        return Err(BROKEN_SIG.to_string());
    }
    let sig = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &clean)
        .map_err(|_| BROKEN_SIG.to_string())?;

    let mut f = std::fs::File::open(package).map_err(|e| format!("تعذّر قراءة الحزمة: {}", e))?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut f, &mut hasher).map_err(|e| format!("تعذّر قراءة الحزمة: {}", e))?;
    let digest = hasher.finalize();

    let key = RsaPublicKey::from_public_key_pem(PUBLIC_KEY_PEM).map_err(|_| BAD_SIG.to_string())?;
    key.verify(Pkcs1v15Sign::new::<Sha256>(), &digest, &sig).map_err(|_| BAD_SIG.to_string())
}

// من الملف اللي المستخدم اختاره: بيدوّر على التوقيع ويتأكد، وبيرجّع مسار الحزمة.
// أي فشل هنا معناه مفيش تحديث خالص — مفيش ملف بيتغيّر قبل النداء ده.
pub fn check_picked(picked: &Path) -> Result<PathBuf, String> {
    let (package, sig) = resolve(picked);
    verify_package(&package, &sig)?;
    Ok(package)
}

#[cfg(test)]
mod tests {
    use super::*;

    // البايتات اللي التوقيعين التجريبيين اتوقعوا عليها
    const FIXTURE: &[u8] = b"baseet package fixture v1";

    // توقيع بالمفتاح الحقيقي (المفتاح الخاص بره البرنامج)
    const GOOD_SIG: &str = "pCojH+kJnM3sRKMJ+O4XOBph0exnQSrht+RLcda/0GyiZDlhTwq5iZWBc1J88y7p+eviS5dxcXQR3MrQDwpwCMMMeZ9SrAskifKFwK+N+FNOVpq2VAZVMpSVZuEYWLRMaIQcrKgTA/HD5DuhGFV7qV5jPiCDVGryAbf1WTmoik5vldcIZ0GcyAjoN8Q8KCukKIhc2nzKIQnOlfEBr8l/yue67DR1VABgkQ0fVDX5jm2ulB+T677VPYY4fv2r7vNCIT5JCmNK0Srgl054W9LGuRn4zuft3fHf7utOolR2DcH51hPXhNdz9oUGu4H694kLkxi5X2gDleJ3iQRXLZRsN/Z/h5imyx31ECEHfBIVeeCfsw1hGjKgVj0UctXeMZEPx6zRBnVoHp4xZJvWfjgXgvev22bOBN+s1tMqOGf748emQHTS80+x9LVEbj/TEUX8hvLVHc7GHoZcwGPv45XszuDuQK2mpU1evEdetSeji/pFX0jjlwz8JCfJ/7sJSE0F";

    // نفس البايتات موقّعة بمفتاح تاني (مش مفتاح البرنامج)
    const OTHER_SIG: &str = "XZ0e+EASVX/MfIwYXCNKt1iOCRgsCmDrevZ1CiWf8EuPw5XXPMl309DLypm0pelN8i2jquwNyCU3qra2F9hQbYBgUo8PMvoz1hqYcTfL/mQEL+2A+oCJp5aQ0afYSHaWm+ZVoNd/lyrrR5ntuAV4C43TBiOKDdbSHI409vyb3bYDamaFWeQPe4gBXkPQ2N8ptS/bRdQuBEeeqU3Z45fWg5sqmNWIdBZoKhTJZHLjTGGdhNTuuNpO5DxucHh9mlYalCuAgwgoGeMRcCdJecwnRIBV77IGZYGZ0Qr3SQvuD0CzpKMVa9x+YYMWn0Uhv6q9Hz1TeBFZw4i/9WxZ1Zy+HQ==";

    const OTHER_PUB: &str = "-----BEGIN PUBLIC KEY-----
MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA2P/DK8DoX1hRh6aLdR9r
H4KIDcKPJr14NQ8hpA59w7imf7GQ5+vnflTu52UtW52OH8tt0iTc4qhIZylr2UYl
Dehu5NEGPYLfnQ1XLmvvxj8e+x0E4GcN4mmsK5l0RjYag08w6jeggpufJRYjeNC8
MmlFZ73HZMkETXmR66CFF9KMPXx1Sdl+7q0ZWdfr1j/OeKsmWFrzjwRtxG6qGwZm
jXsu0QVk1P5FiDtLbi5KTY7GSJMXVNQNbq91u7N0T/P4ngArn/Elboh46T4TVifq
GmLWQR7u/nii/BOZkmAQfvsWeHeCsNQ9eFZ1EDoEBwDPIwU9aD4S76Fh73u5DE4h
bQIDAQAB
-----END PUBLIC KEY-----";

    fn tmp(tag: &str) -> PathBuf {
        let mut d = std::env::temp_dir();
        d.push(format!("baseet-sign-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    // حزمة موقّعة بالمفتاح الصح بتتقبل
    #[test]
    fn a_package_signed_with_the_real_key_is_accepted() {
        verify_bytes(PUBLIC_KEY_PEM, FIXTURE, GOOD_SIG).expect("التوقيع الصح لازم يقبل");
    }

    // توقيع مفتاح تاني بيترفض
    #[test]
    fn a_package_signed_with_another_key_is_refused() {
        let e = verify_bytes(PUBLIC_KEY_PEM, FIXTURE, OTHER_SIG).unwrap_err();
        assert_eq!(e, BAD_SIG);
        // وبنفس المفتاح التاني بيتقبل، يعني الفرق في المفتاح مش في الملف
        verify_bytes(OTHER_PUB, FIXTURE, OTHER_SIG).expect("توقيع المفتاح التاني صح على بايتاته");
    }

    // أي تغيير في الحزمة بعد التوقيع بيترفض
    #[test]
    fn a_tampered_package_is_refused() {
        let mut bad = FIXTURE.to_vec();
        bad[0] = b'B';
        assert_eq!(verify_bytes(PUBLIC_KEY_PEM, &bad, GOOD_SIG).unwrap_err(), BAD_SIG);
    }

    // توقيع ناقص أو مش base64
    #[test]
    fn a_broken_signature_is_refused() {
        assert_eq!(verify_bytes(PUBLIC_KEY_PEM, FIXTURE, "not base64!!!").unwrap_err(), BROKEN_SIG);
        assert_eq!(verify_bytes(PUBLIC_KEY_PEM, FIXTURE, "").unwrap_err(), BROKEN_SIG);
    }

    // حزمة على القرص: بالتوقيع بتعدي، ومن غيره بتترفض برسالة واضحة
    #[test]
    fn on_disk_package_needs_the_signature_file_next_to_it() {
        let dir = tmp("disk");
        let pkg = dir.join("baseet-1.2.0.zip");
        std::fs::write(&pkg, FIXTURE).unwrap();
        // من غير توقيع
        let e = check_picked(&pkg).unwrap_err();
        assert_eq!(e, MISSING_SIG);
        // بالتوقيع
        std::fs::write(dir.join("baseet-1.2.0.zip.sig"), GOOD_SIG).unwrap();
        assert_eq!(check_picked(&pkg).unwrap(), pkg);
        // ولو اختار ملف التوقيع نفسه، بيلاقي الحزمة
        let picked = dir.join("baseet-1.2.0.zip.sig");
        assert_eq!(check_picked(&picked).unwrap(), pkg);
        // ولو الحزمة اتغيّرت بعد التوقيع
        std::fs::write(&pkg, b"baseet package fixture v2").unwrap();
        assert_eq!(check_picked(&pkg).unwrap_err(), BAD_SIG);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
