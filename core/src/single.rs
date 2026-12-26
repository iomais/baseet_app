// نسخة واحدة بس من البرنامج.
//
// القفل على مستوى النظام، مش ملف جوه مجلد البيانات: النسخة التانية بتقفل على طول
// قبل ما تفتح قاعدة البيانات أصلًا، فمفيش أي احتمال إنها تلمس الدفتر أو تتكتب مع
// النسخة الشغالة. على ويندوز القفل mutex باسم ثابت في النظام، وعلى لينكس سوكيت
// في مجلد الملفات المؤقتة (بيتشال لوحده لما العملية تقفل).

pub const BUSY_MESSAGE: &str = "البرنامج مفتوح بالفعل. لا يمكن فتح أكثر من نافذة.";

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

// ====================== الانتظار بدل الرفض الفوري ======================
// بعد التحديث البرنامج القديم بيقفل والجديد بيفتح في نفس اللحظة: الجديد بيلاقي
// القفل لسه متاخد ويقفل برسالة «البرنامج مفتوح بالفعل». هنا بنستنى شوية بدل الرفض.

pub const UPDATE_WAIT: std::time::Duration = std::time::Duration::from_secs(20);
pub const UPDATE_WAIT_ENV: &str = "BASEET_UPDATE_START";

// بيحاول كل 100 ملّي لحد ما الوقت يخلص. None = لسه مشغول.
fn retry<T>(timeout: std::time::Duration, mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let deadline = std::time::Instant::now() + timeout;
    loop {
        if let Some(v) = f() {
            return Some(v);
        }
        if std::time::Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

// زي acquire، بس بيستنى القفل يتفك (بحد أقصى timeout)
pub fn acquire_waiting(timeout: std::time::Duration) -> Option<InstanceLock> {
    retry(timeout, acquire)
}

// زي lock_data_dir، بس بيستنى
pub fn lock_data_dir_waiting(
    dir: &std::path::Path,
    timeout: std::time::Duration,
) -> Option<DataLock> {
    retry(timeout, || lock_data_dir(dir))
}

// هل إحنا اتفتحنا من داخل التحديث؟ ساعتها بس نستنى القفل بدل ما نقفل على طول.
pub fn started_by_update() -> bool {
    std::env::var(UPDATE_WAIT_ENV).map(|v| v == "1").unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::time::Duration;

    // كل الاختبارات هنا بتستخدم نفس اسم القفل، فلازم واحد ورا التاني
    static SERIAL: Mutex<()> = Mutex::new(());

    #[test]
    fn second_instance_is_refused_and_first_can_reopen() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let first = acquire();
        assert!(first.is_some(), "أول نسخة لازم تاخد القفل");
        assert!(acquire().is_none(), "النسخة التانية لازم تترفض وهي شغالة");
        drop(first);
        let again = acquire();
        assert!(again.is_some(), "بعد ما الأول يقفل، الفتح يشتغل عادي");
        drop(again);
    }

    // النسخة اللي جاية من التحديث بتستنى القديمة تقفل، مش تقفل هي.
    // القفل بيفضل جوه الثريد اللي خده: الهاندل بتاع ويندوز مش Send.
    #[test]
    fn update_start_waits_for_the_old_instance_to_close() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let old = acquire().expect("النسخة القديمة");
        let waiter = std::thread::spawn(|| {
            let got = acquire_waiting(Duration::from_secs(10));
            got.is_some()
        });
        std::thread::sleep(Duration::from_millis(400));
        drop(old); // القديمة قفلت
        assert!(
            waiter.join().unwrap(),
            "النسخة الجديدة كان لازم تاخد القفل بعد ما القديمة تقفل"
        );
    }

    // لو القديمة لسه شغالة، بعد الوقت المحدد بيقول مشغول
    #[test]
    fn waiting_gives_up_with_the_busy_answer() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let old = acquire().expect("النسخة القديمة");
        assert!(
            acquire_waiting(Duration::from_millis(300)).is_none(),
            "لازم يقول مشغول بعد ما الوقت يخلص"
        );
        drop(old);
    }

    // قفل البيانات كمان بيستنى
    #[test]
    fn data_lock_waiting_waits_for_release() {
        let mut dir = std::env::temp_dir();
        dir.push(format!("baseet-datalock-wait-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let first = lock_data_dir(&dir).expect("أول قفل");
        let d2 = dir.clone();
        let waiter = std::thread::spawn(move || {
            let got = lock_data_dir_waiting(&d2, Duration::from_secs(10));
            got.is_some()
        });
        std::thread::sleep(Duration::from_millis(300));
        drop(first);
        assert!(
            waiter.join().unwrap(),
            "قفل البيانات كان لازم يتاخد بعد ما اتفك"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

// ====================== الطبقة التانية: قفل على ملف جوه مجلد البيانات ======================
// حتى لو حد حايل على قفل النظام أو القفل فشل لأي سبب، مستحيل عمليتين يفتحوا نفس قاعدة
// البيانات: التانية بتلاقي الملف مشغول وتقفل. الملف مش بيانات — بيتستثنى من نسخ التثبيت،
// والنسخ الاحتياطي أصلًا بياخد قاعدة البيانات لوحدها.

pub const DATA_LOCK_FILE: &str = "baseet.lock";

#[cfg(windows)]
pub struct DataLock {
    handle: windows_sys::Win32::Foundation::HANDLE,
    path: std::path::PathBuf,
}

#[cfg(windows)]
impl Drop for DataLock {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.handle);
            }
        }
        let _ = std::fs::remove_file(&self.path);
    }
}

// على ويندوز: فتح الملف من غير مشاركة (share mode = 0). أي عملية تانية تحاول تفتحه
// بتفشل، والقفل بيفك لوحده لو البرنامج وقع. مشغول = None.
#[cfg(windows)]
pub fn lock_data_dir(dir: &std::path::Path) -> Option<DataLock> {
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::Storage::FileSystem::CreateFileW;

    let _ = std::fs::create_dir_all(dir);
    let path = dir.join(DATA_LOCK_FILE);
    let wide: Vec<u16> = path.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    const GENERIC_READ_WRITE: u32 = 0x8000_0000 | 0x4000_0000;
    const NO_SHARE: u32 = 0; // مش مشارك: أي محاولة تانية تفتح الملف بتفشل
    const OPEN_ALWAYS: u32 = 4;
    const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
    let handle = unsafe {
        CreateFileW(
            wide.as_ptr(),
            GENERIC_READ_WRITE,
            NO_SHARE,
            std::ptr::null(),
            OPEN_ALWAYS,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        )
    };
    if handle.is_null() || handle == INVALID_HANDLE_VALUE {
        return None;
    }
    Some(DataLock { handle, path })
}

#[cfg(unix)]
pub struct DataLock {
    path: std::path::PathBuf,
}

#[cfg(unix)]
impl Drop for DataLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

// على لينكس: الملف بيتعمل حصريًا (create_new). لو موجود، بنقرا رقم العملية اللي كتبته؛
// لو العملية دي مش شغالة، الملف قديم من نسخة وقعت — بنشيله وبنعيد المحاولة.
#[cfg(unix)]
pub fn lock_data_dir(dir: &std::path::Path) -> Option<DataLock> {
    use std::io::Write;

    let _ = std::fs::create_dir_all(dir);
    let path = dir.join(DATA_LOCK_FILE);
    for _ in 0..2 {
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                let _ = write!(f, "{}", std::process::id());
                return Some(DataLock { path });
            }
            Err(_) => {
                let pid = std::fs::read_to_string(&path).unwrap_or_default();
                let alive = pid
                    .trim()
                    .parse::<u32>()
                    .map(|p| std::path::Path::new(&format!("/proc/{}", p)).exists())
                    .unwrap_or(false);
                if alive {
                    return None;
                }
                let _ = std::fs::remove_file(&path);
            }
        }
    }
    None
}

#[cfg(test)]
mod data_lock_tests {
    use super::*;

    fn tmp(tag: &str) -> std::path::PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("baseet-datalock-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn second_process_cannot_take_the_data_lock() {
        let dir = tmp("basic");
        let first = lock_data_dir(&dir).expect("أول قفل");
        assert!(dir.join(DATA_LOCK_FILE).exists(), "ملف القفل اتعمل");
        assert!(lock_data_dir(&dir).is_none(), "التاني مرفوض والدفتر مفتوح");
        drop(first);
        assert!(!dir.join(DATA_LOCK_FILE).exists(), "القفل بيتشال عند الإغلاق");
        assert!(lock_data_dir(&dir).is_some(), "بعد الإغلاق الفتح شغال");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn stale_lock_from_a_dead_process_is_cleared() {
        let dir = tmp("stale");
        std::fs::write(dir.join(DATA_LOCK_FILE), "999999").unwrap();
        assert!(lock_data_dir(&dir).is_some(), "القفل القديم بيتشال والفتح بيكمل");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
