// نسخة واحدة بس من البرنامج.
//
// القفل على مستوى النظام، مش ملف جوه مجلد البيانات: النسخة التانية بتقفل على طول
// قبل ما تفتح قاعدة البيانات أصلًا، فمفيش أي احتمال إنها تلمس الدفتر أو تتكتب مع
// النسخة الشغالة. على ويندوز القفل mutex باسم ثابت في النظام، وعلى لينكس سوكيت
// في مجلد الملفات المؤقتة (بيتشال لوحده لما العملية تقفل).

pub const BUSY_MESSAGE: &str = "البرنامج مفتوح بالفعل. اقفل النسخة الشغالة الأول وبعدين افتح من جديد.";

// اسم الـmutex على ويندوز: ثابت ومكتوب بالحرف، و«Local\» معناه لكل المستخدمين
// على الجهاز (أي نسخة من أي مسار بتشوفه)
#[cfg(windows)]
const MUTEX_NAME: &str = "Local\\BaseetAccountingSingleInstance";

#[cfg(windows)]
pub struct InstanceLock {
    handle: windows_sys::Win32::Foundation::HANDLE,
}

#[cfg(windows)]
impl Drop for InstanceLock {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.handle);
            }
        }
    }
}

// بياخد القفل. None = فيه نسخة شغالة بالفعل.
#[cfg(windows)]
pub fn acquire() -> Option<InstanceLock> {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    let name: Vec<u16> = MUTEX_NAME.encode_utf16().chain(std::iter::once(0)).collect();
    // bInitialOwner = 0: مش محتاجين ملكية، مجرد وجود الكائن باسمه معناه «البرنامج شغال»
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if handle.is_null() {
        // فشل نداء النظام نفسه: منقفلش البرنامج على المستخدم بسببه
        return Some(InstanceLock { handle });
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // فيه نسخة شغالة: نقفل الهاندل بتاعنا ونقول مفيش قفل
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(handle);
        }
        return None;
    }
    Some(InstanceLock { handle })
}

#[cfg(unix)]
pub struct InstanceLock {
    _listener: std::os::unix::net::UnixListener,
    path: std::path::PathBuf,
}

#[cfg(unix)]
impl Drop for InstanceLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

// بياخد القفل. None = فيه نسخة شغالة بالفعل.
#[cfg(unix)]
pub fn acquire() -> Option<InstanceLock> {
    use std::os::unix::net::UnixListener;

    let user = std::env::var("USER").or_else(|_| std::env::var("USERNAME")).unwrap_or_default();
    let path = std::env::temp_dir().join(format!("baseet-single-{}.sock", user));
    match UnixListener::bind(&path) {
        Ok(listener) => Some(InstanceLock { _listener: listener, path }),
        Err(_) => {
            // الملف موجود من نسخة قفلت من غير ما تنضّف (crash): لو محدش سامع عليه،
            // نشيله ونجرب تاني مرة واحدة
            let stale = std::os::unix::net::UnixStream::connect(&path).is_err();
            if stale {
                let _ = std::fs::remove_file(&path);
                if let Ok(listener) = UnixListener::bind(&path) {
                    return Some(InstanceLock { _listener: listener, path });
                }
            }
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_instance_is_refused_and_first_can_reopen() {
        let first = acquire();
        assert!(first.is_some(), "أول نسخة لازم تاخد القفل");
        assert!(acquire().is_none(), "النسخة التانية لازم تترفض وهي شغالة");
        drop(first);
        let again = acquire();
        assert!(again.is_some(), "بعد ما الأول يقفل، الفتح يشتغل عادي");
        drop(again);
    }
}
