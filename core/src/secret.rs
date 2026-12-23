//! הצפנת סודות: DPAPI של Windows, כך שהמפתח קריא רק לחשבון המשתמש הנוכחי.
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

/// בסביבת פיתוח שאינה Windows אין DPAPI; הערך נשמר בקידוד בלבד. המוצר מופץ ל-Windows.
#[cfg(not(windows))]
fn dp(data: &[u8], _: bool) -> R<Vec<u8>> {
    Ok(data.to_vec())
}

pub fn seal(s: &str) -> R<String> {
    Ok(STANDARD.encode(dp(s.as_bytes(), true)?))
}
pub fn open(s: &str) -> Option<String> {
    String::from_utf8(dp(&STANDARD.decode(s).ok()?, false).ok()?).ok()
}
