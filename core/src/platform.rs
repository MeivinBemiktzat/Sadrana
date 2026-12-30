//! מה שמערכת ההפעלה צריכה לספק לליבה, במקום אחד.
use std::path::PathBuf;
use std::sync::OnceLock;

pub const OS: &str = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "mac" } else if cfg!(target_os = "android") { "android" } else { "linux" };
pub const NAME: &str = if cfg!(windows) { "Windows" } else if cfg!(target_os = "macos") { "macOS" } else if cfg!(target_os = "android") { "Android" } else { "Linux" };
/// "במחשב" או "במכשיר"
pub const DEVICE: &str = if cfg!(target_os = "android") { "מכשיר" } else { "מחשב" };

/// שירותים שזמינים רק מתוך המעטפת (באנדרואיד: דרך Java).
pub trait Host: Send + Sync {
    /// הצפנה או פענוח במאגר המפתחות של המכשיר
    fn seal(&self, data: &[u8], enc: bool) -> Option<Vec<u8>>;
    /// (נתיב, שם, נשלף)
    fn volumes(&self) -> Vec<(String, String, bool)>;
    /// תעודות השורש של המכשיר, כולל כאלה שהמשתמש התקין
    fn certs(&self) -> Vec<Vec<u8>>;
}
static HOST: OnceLock<Box<dyn Host>> = OnceLock::new();
pub fn set_host(h: Box<dyn Host>) {
    let _ = HOST.set(h);
}
pub fn host() -> Option<&'static dyn Host> {
    HOST.get().map(|h| h.as_ref())
}

static ENGINE: OnceLock<PathBuf> = OnceLock::new();
/// התיקייה שבה נמצא מנוע המודלים המקומי; ברירת המחדל היא engine ליד התוכנה.
pub fn set_engine_dir(p: PathBuf) {
    let _ = ENGINE.set(p);
}
pub fn engine() -> Option<PathBuf> {
    let d = ENGINE.get().cloned().or_else(|| Some(std::env::current_exe().ok()?.parent()?.join("engine")))?;
    let names: &[&str] = if cfg!(target_os = "android") {
        if modern() { &["libengine.so", "libengineold.so"] } else { &["libengineold.so"] }
    } else if cfg!(windows) {
        if modern() { &["llama-server.exe", "llama-server-old.exe"] } else { &["llama-server-old.exe"] }
    } else if modern() {
        &["llama-server", "llama-server-old"]
    } else {
        &["llama-server-old"]
    };
    names.iter().map(|n| d.join(n)).find(|p| p.is_file())
}
/// האם המעבד תומך בהוראות שהגרסה המהירה של המנוע דורשת.
fn modern() -> bool {
    #[cfg(target_arch = "x86_64")]
    return is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") && is_x86_feature_detected!("f16c") && is_x86_feature_detected!("bmi2");
    #[cfg(all(target_arch = "aarch64", target_os = "android"))]
    return std::fs::read_to_string("/proc/cpuinfo").is_ok_and(|c| {
        // ליבות קטנות וגדולות מופיעות בנפרד, וכולן צריכות לתמוך
        let f: Vec<&str> = c.lines().filter(|l| l.starts_with("Features")).collect();
        !f.is_empty() && f.iter().all(|l| l.contains("asimddp") && l.contains("asimdhp") && l.contains("fphp"))
    });
    #[cfg(not(any(target_arch = "x86_64", all(target_arch = "aarch64", target_os = "android"))))]
    return cfg!(target_os = "macos");
}

/// זיכרון המכשיר בבתים.
pub fn memory() -> u64 {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::SystemInformation::*;
        let mut m: MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut m) != 0 {
            return m.ullTotalPhys;
        }
    }
    #[cfg(target_os = "macos")]
    unsafe {
        let (mut v, mut n) = (0u64, 8usize);
        if libc::sysctlbyname(c"hw.memsize".as_ptr(), &mut v as *mut _ as *mut _, &mut n, std::ptr::null_mut(), 0) == 0 {
            return v;
        }
    }
    #[cfg(any(target_os = "linux", target_os = "android"))]
    if let Some(k) = std::fs::read_to_string("/proc/meminfo").ok().and_then(|m| m.lines().find(|l| l.starts_with("MemTotal"))?.split_whitespace().nth(1)?.parse::<u64>().ok()) {
        return k * 1024;
    }
    4 << 30
}

/// (מקום פנוי, נפח כולל)
#[cfg(unix)]
#[allow(clippy::unnecessary_cast)]
pub fn space(p: &str) -> Option<(u64, u64)> {
    let c = std::ffi::CString::new(p).ok()?;
    unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        (libc::statvfs(c.as_ptr(), &mut s) == 0).then(|| (s.f_bavail as u64 * s.f_frsize as u64, s.f_blocks as u64 * s.f_frsize as u64))
    }
}

/// הכוננים שמחוברים כעת: (נתיב, שם, נשלף). אינו פונה לכוננים עצמם.
#[cfg(not(windows))]
pub fn volumes() -> Vec<(String, String, bool)> {
    if let Some(h) = host() {
        return h.volumes();
    }
    #[allow(unused_mut)]
    let mut v = vec![("/".to_string(), if cfg!(target_os = "macos") { "דיסק המחשב" } else { "מערכת הקבצים" }.to_string(), false)];
    #[cfg(target_os = "macos")]
    for e in std::fs::read_dir("/Volumes").into_iter().flatten().flatten() {
        // הדיסק הראשי מופיע שם כקישור
        let n = e.file_name().to_string_lossy().to_string();
        if !n.starts_with('.') && e.file_type().is_ok_and(|t| t.is_dir()) {
            v.push((format!("/Volumes/{n}"), n, true));
        }
    }
    #[cfg(target_os = "linux")]
    for l in std::fs::read_to_string("/proc/self/mounts").unwrap_or_default().lines() {
        let Some(p) = l.split(' ').nth(1) else { continue };
        // תווים מיוחדים בנתיב רשומים כמספר אוקטלי
        let mut b = vec![];
        let (r, mut i) = (p.as_bytes(), 0);
        while i < r.len() {
            match (r[i] == b'\\').then(|| p.get(i + 1..i + 4).and_then(|o| u8::from_str_radix(o, 8).ok())).flatten() {
                Some(c) => {
                    b.push(c);
                    i += 4;
                }
                None => {
                    b.push(r[i]);
                    i += 1;
                }
            }
        }
        let p = String::from_utf8_lossy(&b).to_string();
        let usb = p.starts_with("/media/") || p.starts_with("/run/media/");
        if (usb || p.starts_with("/mnt/")) && !v.iter().any(|x| x.0 == p) {
            v.push((p.clone(), crate::util::name_of(&p), usb));
        }
    }
    v
}
