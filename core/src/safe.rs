//! הצפנה בסיסמה, נעילת סדרנא ואיתור מידע רגיש. הכול מקומי.
use crate::{util::*, App};
use argon2::Argon2;
use base64::{engine::general_purpose::STANDARD, Engine};
use chacha20poly1305::{aead::{stream, Aead, KeyInit}, XChaCha20Poly1305};
use rusqlite::params;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::sync::atomic::Ordering::Relaxed;

pub type Key = [u8; 32];

pub fn random<const N: usize>() -> R<[u8; N]> {
    let mut b = [0; N];
    getrandom::fill(&mut b).map_err(|_| "לא ניתן ליצור מפתח אקראי".to_string())?;
    Ok(b)
}
pub fn derive(pass: &str, salt: &[u8]) -> R<Key> {
    let mut k = [0; 32];
    // 64MB ושלושה סבבים: מאט ניחוש סיסמאות
    let p = argon2::Params::new(65536, 3, 1, Some(32)).map_err(|e| e.to_string())?;
    Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, p).hash_password_into(pass.as_bytes(), salt, &mut k).map_err(|e| e.to_string())?;
    Ok(k)
}
pub fn enc(k: &Key, d: &[u8]) -> R<Vec<u8>> {
    let n = random::<24>()?;
    let mut o = n.to_vec();
    o.extend(XChaCha20Poly1305::new(k.into()).encrypt(&n.into(), d).map_err(|_| "ההצפנה נכשלה".to_string())?);
    Ok(o)
}
pub fn dec(k: &Key, d: &[u8]) -> R<Vec<u8>> {
    if d.len() < 24 {
        return Err("הנתונים המוצפנים פגומים".into());
    }
    XChaCha20Poly1305::new(k.into()).decrypt(d[..24].into(), &d[24..]).map_err(|_| "הנתונים המוצפנים פגומים".to_string())
}

const CHUNK: usize = 1 << 20;
fn fill(r: &mut impl Read, b: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < b.len() {
        match r.read(&mut b[n..])? {
            0 => break,
            x => n += x,
        }
    }
    Ok(n)
}
/// הצפנת קובץ במנות, כך שגם קובץ גדול אינו נטען כולו לזיכרון.
pub fn enc_file(k: &Key, src: &str, dst: &str) -> R<()> {
    let mut i = std::fs::File::open(src).map_err(|e| io_he(&e))?;
    let mut o = std::io::BufWriter::new(std::fs::File::create(dst).map_err(|e| io_he(&e))?);
    let n = random::<19>()?;
    let mut s = stream::EncryptorBE32::from_aead(XChaCha20Poly1305::new(k.into()), n.as_slice().into());
    o.write_all(&n).map_err(|e| io_he(&e))?;
    let (mut a, mut b) = (vec![0; CHUNK], vec![0; CHUNK]);
    let mut la = fill(&mut i, &mut a).map_err(|e| io_he(&e))?;
    let bad = |_| "ההצפנה נכשלה".to_string();
    loop {
        let lb = if la == CHUNK { fill(&mut i, &mut b).map_err(|e| io_he(&e))? } else { 0 };
        if lb == 0 {
            o.write_all(&s.encrypt_last(&a[..la]).map_err(bad)?).map_err(|e| io_he(&e))?;
            break;
        }
        o.write_all(&s.encrypt_next(&a[..la]).map_err(bad)?).map_err(|e| io_he(&e))?;
        std::mem::swap(&mut a, &mut b);
        la = lb;
    }
    o.flush().map_err(|e| io_he(&e))
}
pub fn dec_file(k: &Key, src: &str, dst: &str) -> R<()> {
    let mut i = std::fs::File::open(src).map_err(|e| io_he(&e))?;
    let mut n = [0; 19];
    let bad = |_| "הקובץ בגיבוי פגום ולא ניתן לפענח אותו".to_string();
    i.read_exact(&mut n).map_err(|_| "הקובץ בגיבוי פגום".to_string())?;
    let mut o = std::io::BufWriter::new(std::fs::File::create(dst).map_err(|e| io_he(&e))?);
    let mut s = stream::DecryptorBE32::from_aead(XChaCha20Poly1305::new(k.into()), n.as_slice().into());
    let (mut a, mut b) = (vec![0; CHUNK + 16], vec![0; CHUNK + 16]);
    let mut la = fill(&mut i, &mut a).map_err(|e| io_he(&e))?;
    loop {
        let lb = if la == CHUNK + 16 { fill(&mut i, &mut b).map_err(|e| io_he(&e))? } else { 0 };
        if lb == 0 {
            o.write_all(&s.decrypt_last(&a[..la]).map_err(bad)?).map_err(|e| io_he(&e))?;
            break;
        }
        o.write_all(&s.decrypt_next(&a[..la]).map_err(bad)?).map_err(|e| io_he(&e))?;
        std::mem::swap(&mut a, &mut b);
        la = lb;
    }
    o.flush().map_err(|e| io_he(&e))
}

/* ---------- נעילה ---------- */
pub fn has_lock(app: &App) -> bool {
    app.db.get("lock_hash").is_some()
}
fn right(app: &App, pass: &str) -> bool {
    let Some(v) = app.db.get("lock_hash") else { return true };
    let b = |k: &str| STANDARD.decode(v[k].as_str().unwrap_or("")).unwrap_or_default();
    derive(pass, &b("salt")).is_ok_and(|k| k.iter().zip(b("hash")).fold(b("hash").len() ^ 32, |a, (x, y)| a | (x ^ y) as usize) == 0)
}
pub fn lock_now(app: &App) {
    if has_lock(app) && !app.locked.swap(true, Relaxed) {
        app.emit("lock", json!({}));
    }
}
pub fn unlock(app: &App, pass: &str) -> R<()> {
    // ניסיונות מטופלים בזה אחר זה, עם השהיה לאחר טעות
    let _g = app.unlock.lock().unwrap_or_else(|e| e.into_inner());
    if !right(app, pass) {
        std::thread::sleep(std::time::Duration::from_millis(1200));
        return Err("הסיסמה שגויה".into());
    }
    app.locked.store(false, Relaxed);
    app.emit("settings", json!({}));
    Ok(())
}
pub fn set_lock(app: &App, old: &str, new: &str) -> R<()> {
    unlock(app, old)?;
    if new.is_empty() {
        app.db.exec("DELETE FROM settings WHERE key='lock_hash'", [])?;
    } else {
        if new.chars().count() < 4 {
            return Err("הסיסמה קצרה מדי. דרושים לפחות 4 תווים".into());
        }
        let s = random::<16>()?;
        app.db.set("lock_hash", &json!({"salt": STANDARD.encode(s), "hash": STANDARD.encode(derive(new, &s)?)}))?;
    }
    app.emit("settings", json!({}));
    Ok(())
}

/* ---------- מידע רגיש ---------- */
fn id_ok(d: &[u32]) -> bool {
    d.len() == 9 && d.iter().any(|x| *x != d[0]) && d.iter().enumerate().map(|(i, x)| { let y = x * (i as u32 % 2 + 1); y / 10 + y % 10 }).sum::<u32>() % 10 == 0
}
fn luhn(d: &[u32]) -> bool {
    d.iter().rev().enumerate().map(|(i, x)| if i % 2 == 1 { let y = x * 2; y / 10 + y % 10 } else { *x }).sum::<u32>() % 10 == 0
}
/// סוגי המידע הרגיש שבטקסט. נשמר רק הסוג, לא הערך עצמו.
pub fn detect(t: &str) -> Vec<&'static str> {
    use regex_lite::Regex;
    use std::sync::OnceLock;
    static RX: OnceLock<[Regex; 6]> = OnceLock::new();
    let r = RX.get_or_init(|| {
        [
            r#"(?i)(?:ת\.?\s?ז\.?|ת["״']ז|תעודת\s+זהות|מס(?:פר|')?\s+זהות|\bid\s*(?:no|number|#)?)[^0-9]{0,24}(\d{8,9}|\d{1,2}[- ]\d{3}[- ]\d{3}[- ]\d)"#,
            r"(?:^|[^0-9.\-])([3-6]\d{3}[ -]?\d{4}[ -]?\d{4}[ -]?\d{2,4}|3[47]\d{2}[ -]?\d{6}[ -]?\d{5})(?:$|[^0-9.\-])",
            r"(?i)(?:סיסמה|סיסמא|קוד\s+סודי|\bpassword|\bpasswd|\bpwd|\bpin\s*code)\s*[:=]\s*\S{4,}",
            r"\bIL\d{2}[ -]?(?:\d[ -]?){19}\b",
            r"\bAIza[0-9A-Za-z_\-]{30,}|\bsk-[0-9A-Za-z_\-]{24,}|\bghp_[0-9A-Za-z]{30,}|\bAKIA[0-9A-Z]{16}\b|-----BEGIN [A-Z ]*PRIVATE KEY-----",
            r#"(?:דרכון|(?i:passport))[^0-9]{0,24}\d{7,9}"#,
        ]
        .map(|x| Regex::new(x).unwrap())
    });
    let digits = |s: &str| s.chars().filter_map(|c| c.to_digit(10)).collect::<Vec<_>>();
    let mut v = vec![];
    if r[0].captures_iter(t).any(|c| { let mut d = digits(&c[1]); if d.len() == 8 { d.insert(0, 0) } id_ok(&d) }) {
        v.push("id");
    }
    if r[1].captures_iter(t).any(|c| { let d = digits(&c[1]); luhn(&d) && d.iter().any(|x| *x != d[0]) }) {
        v.push("card");
    }
    for (i, k) in [(2, "password"), (3, "bank"), (4, "key"), (5, "passport")] {
        if r[i].is_match(t) {
            v.push(k);
        }
    }
    v
}

pub fn check_file(app: &App, id: i64, text: &str) -> R<bool> {
    let k = detect(text);
    if k.is_empty() {
        app.db.exec("DELETE FROM sensitive WHERE file_id=?1 AND private=0", [id])?;
        return Ok(false);
    }
    app.db.exec("INSERT INTO sensitive(file_id,kinds,found) VALUES(?1,?2,?3) ON CONFLICT(file_id) DO UPDATE SET kinds=excluded.kinds", params![id, json!(k).to_string(), now()])?;
    Ok(true)
}

pub fn scan(app: &App) -> R<Value> {
    let ids: Vec<i64> = app.db.with(|c| c.prepare("SELECT id FROM files WHERE kind IN ('document','spreadsheet','presentation','image','code','ebook') AND content_state=1")?.query_map([], |r| r.get(0))?.collect())?;
    let mut n = 0;
    for (i, id) in ids.iter().enumerate() {
        if app.stopping.load(Relaxed) {
            break;
        }
        let t: String = app.db.one("SELECT body FROM fts WHERE rowid=?1", [id]).unwrap_or_default();
        n += check_file(app, *id, &t)? as i64;
        if i % 100 == 0 {
            app.progress("sensitive", i, ids.len());
        }
    }
    app.progress("sensitive", 1, 1);
    app.db.set("sensitive_scan_ts", &now().into())?;
    Ok(json!({"found": n}))
}

pub fn list(app: &App) -> R<Value> {
    let v = app.db.rows("SELECT f.id,f.path,f.name,f.ext,f.kind,f.size,f.mtime,s.kinds,s.private,s.ignored FROM sensitive s JOIN files f ON f.id=s.file_id ORDER BY s.private,s.ignored,f.mtime DESC LIMIT 2000", [])?;
    Ok(json!({"items": v, "scanned": app.db.get("sensitive_scan_ts")}))
}

/// סימון קבצים כפרטיים: לא שמם ולא תוכנם נשלחים ל-AI.
pub fn set_private(app: &App, paths: &[String], on: bool) -> R<()> {
    for p in paths {
        app.db.exec("INSERT INTO sensitive(file_id,kinds,found,private) SELECT id,'[]',?1,?2 FROM files WHERE path=?3 ON CONFLICT(file_id) DO UPDATE SET private=excluded.private", params![now(), on, p])?;
        if on {
            app.db.exec("DELETE FROM embeds WHERE file_id IN (SELECT id FROM files WHERE path=?1)", [p])?;
        }
    }
    app.db.exec("DELETE FROM sensitive WHERE private=0 AND kinds='[]'", [])?;
    app.emit("files", json!({}));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crypto() {
        let k = derive("סוד", b"0123456789abcdef").unwrap();
        assert_eq!(dec(&k, &enc(&k, b"abc").unwrap()).unwrap(), b"abc");
        let d = std::env::temp_dir().join(format!("sadrana-enc-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = |n: &str| d.join(n).to_string_lossy().to_string();
        for n in [0, 5, CHUNK, CHUNK + 1, CHUNK * 2] {
            let v: Vec<u8> = (0..n).map(|i| (i % 253) as u8).collect();
            std::fs::write(f("a"), &v).unwrap();
            enc_file(&k, &f("a"), &f("b")).unwrap();
            dec_file(&k, &f("b"), &f("c")).unwrap();
            assert!(std::fs::read(f("c")).unwrap() == v, "{n}");
        }
        let mut b = std::fs::read(f("b")).unwrap();
        b[100] ^= 1;
        std::fs::write(f("b"), b).unwrap();
        assert!(dec_file(&k, &f("b"), &f("c")).is_err());
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn detects() {
        assert_eq!(detect("ת.ז. 123456782 של הלקוח"), ["id"]);
        assert_eq!(detect("תעודת זהות: 12345678-2"), Vec::<&str>::new());
        assert_eq!(detect("מספר הזמנה 123456782"), Vec::<&str>::new());
        assert_eq!(detect("כרטיס 4580-4580-4580-4580 סוף"), if luhn(&[4, 5, 8, 0, 4, 5, 8, 0, 4, 5, 8, 0, 4, 5, 8, 0]) { vec!["card"] } else { vec![] });
        assert_eq!(detect("card 4111 1111 1111 1111"), ["card"]);
        assert_eq!(detect("סיסמה: abcd1234"), ["password"]);
        assert!(detect("החלפת סיסמה בבנק").is_empty());
    }
}
