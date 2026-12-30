//! הצפנת סודות כך שיהיו קריאים רק לחשבון הנוכחי: DPAPI ב-Windows, צרור המפתחות ב-Mac,
//! שירות הסודות ב-Linux ומאגר המפתחות החומרתי באנדרואיד.
use crate::util::*;
use base64::{engine::general_purpose::STANDARD, Engine};

#[cfg(windows)]
fn dp(data: &[u8], enc: bool) -> R<Vec<u8>> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::*;
    let inp = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
    let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    let ok = unsafe {
        if enc {
            CryptProtectData(&inp, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        } else {
            CryptUnprotectData(&inp, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        }
    };
    if ok == 0 {
        return Err("הצפנת המפתח נכשלה במערכת ההפעלה".into());
    }
    let v = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec() };
    unsafe { LocalFree(out.pbData as _) };
    Ok(v)
}

#[cfg(target_os = "android")]
fn dp(data: &[u8], enc: bool) -> R<Vec<u8>> {
    crate::platform::host().and_then(|h| h.seal(data, enc)).ok_or("מאגר המפתחות של המכשיר אינו זמין".into())
}

#[cfg(all(unix, not(target_os = "android")))]
fn dp(data: &[u8], enc: bool) -> R<Vec<u8>> {
    use chacha20poly1305::{aead::Aead, KeyInit, XChaCha20Poly1305, XNonce};
    let c = XChaCha20Poly1305::new((&unix::key()?).into());
    if enc {
        let mut n = [0u8; 24];
        getrandom::fill(&mut n).map_err(|_| "אין מקור אקראיות")?;
        let mut o = n.to_vec();
        o.extend(c.encrypt(XNonce::from_slice(&n), data).map_err(|_| "ההצפנה נכשלה")?);
        Ok(o)
    } else {
        let (n, d) = data.split_at_checked(24).ok_or("סוד לא תקין")?;
        c.decrypt(XNonce::from_slice(n), d).map_err(|_| "הסוד אינו קריא בחשבון הזה".into())
    }
}

/// תיקיית הנתונים, למקרה שאין במחשב מאגר סודות.
pub fn set_dir(p: &std::path::Path) {
    #[cfg(all(unix, not(target_os = "android")))]
    let _ = unix::DIR.set(p.to_path_buf());
    let _ = p;
}

#[cfg(all(unix, not(target_os = "android")))]
mod unix {
    use super::*;
    use std::io::{Read, Write};
    use std::process::{Command, Stdio};
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};
    pub static DIR: OnceLock<std::path::PathBuf> = OnceLock::new();

    /// מפתח ההצפנה נוצר פעם אחת ונשמר במאגר של המערכת; רק אם אין מאגר, בקובץ שקריא למשתמש בלבד.
    pub fn key() -> R<[u8; 32]> {
        static K: Mutex<Option<[u8; 32]>> = Mutex::new(None);
        let mut g = K.lock().unwrap();
        if let Some(k) = *g {
            return Ok(k);
        }
        let parse = |s: String| STANDARD.decode(s.trim()).ok().and_then(|v| <[u8; 32]>::try_from(v).ok());
        let file = DIR.get().map(|d| d.join("secret.key"));
        let k = match file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).and_then(parse).or_else(|| get().and_then(parse)) {
            Some(k) => k,
            None => {
                let mut k = [0u8; 32];
                getrandom::fill(&mut k).map_err(|_| "אין מקור אקראיות")?;
                let s = STANDARD.encode(k);
                put(&s);
                if get().and_then(parse) != Some(k) {
                    use std::os::unix::fs::OpenOptionsExt;
                    let f = file.ok_or("אין מקום לשמור את מפתח ההצפנה")?;
                    std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(f).and_then(|mut o| o.write_all(s.as_bytes())).map_err(|e| io_he(&e))?;
                }
                k
            }
        };
        *g = Some(k);
        Ok(k)
    }

    /// כלי המערכת מקבל את הסוד בקלט ולא בשורת הפקודה. מאגר נעול עלול להמתין למשתמש, ולכן יש מגבלת זמן.
    fn tool(cmd: &str, args: &[&str], input: &str) -> Option<String> {
        let mut c = Command::new(cmd).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
        c.stdin.take()?.write_all(input.as_bytes()).ok()?;
        let t = Instant::now();
        while c.try_wait().ok()?.is_none() {
            if t.elapsed() > Duration::from_secs(25) {
                let _ = c.kill();
                let _ = c.wait();
                return None;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        let mut s = String::new();
        c.stdout.take()?.read_to_string(&mut s).ok()?;
        Some(s).filter(|s| !s.trim().is_empty())
    }
    #[cfg(target_os = "macos")]
    fn get() -> Option<String> {
        tool("/usr/bin/security", &["find-generic-password", "-a", "sadrana", "-s", "Sadrana", "-w"], "")
    }
    #[cfg(target_os = "macos")]
    fn put(s: &str) {
        tool("/usr/bin/security", &["-i"], &format!("add-generic-password -U -a sadrana -s Sadrana -w {s}\n"));
    }
    #[cfg(not(target_os = "macos"))]
    fn get() -> Option<String> {
        tool("secret-tool", &["lookup", "app", "sadrana"], "")
    }
    #[cfg(not(target_os = "macos"))]
    fn put(s: &str) {
        tool("secret-tool", &["store", "--label=Sadrana", "app", "sadrana"], s);
    }
}

pub fn seal(s: &str) -> R<String> {
    Ok(STANDARD.encode(dp(s.as_bytes(), true)?))
}
pub fn open(s: &str) -> Option<String> {
    String::from_utf8(dp(&STANDARD.decode(s).ok()?, false).ok()?).ok()
}
