//! עדכון סדרנא ממהדורות GitHub. בודק ומודיע; מוריד ומתקין רק לבקשת המשתמש.
use crate::{ai, util::*, App};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::time::Duration;

pub const URL: &str = "https://api.github.com/repos/MeivinBemiktzat/Sadrana/releases/latest";

fn ver(v: &str) -> Option<(u32, u32, u32)> {
    let mut p = v.trim_start_matches('v').split('.').map(|x| x.parse().ok());
    let r = (p.next()??, p.next()??, p.next()??);
    p.next().is_none().then_some(r)
}
/// קובץ ההתקנה שמתאים למערכת הנוכחית, מתוך קובצי המהדורה.
fn ours(n: &str) -> bool {
    let n = n.to_lowercase();
    let arm = cfg!(target_arch = "aarch64");
    if cfg!(target_os = "linux") {
        // קובץ AppImage מחליף את עצמו; התקנה דרך מנהל החבילות מתעדכנת בחבילה מאותו סוג
        let kind = if std::env::var_os("APPIMAGE").is_some() { ".appimage" } else if std::path::Path::new("/usr/bin/rpm").exists() && !std::path::Path::new("/usr/bin/dpkg").exists() { ".rpm" } else { ".deb" };
        return n.ends_with(kind) && (n.contains("arm64") || n.contains("aarch64")) == arm;
    }
    n.ends_with(if cfg!(windows) { ".exe" } else if cfg!(target_os = "macos") { ".dmg" } else { ".apk" })
}
fn newer(a: &str) -> bool {
    ver(a) > ver(env!("CARGO_PKG_VERSION"))
}

pub fn state(app: &App) -> Value {
    let mut u = app.db.get("update").unwrap_or(Value::Null);
    if !u["version"].as_str().is_some_and(newer) {
        u = Value::Null;
    }
    json!({"available": u, "checked": app.db.get("update_ts")})
}

pub fn check(app: &App) -> R<Value> {
    let net = "לא ניתן לבדוק עדכונים כרגע. ודאו שיש חיבור לאינטרנט ושהכתובת api.github.com פתוחה בסינון";
    let r = ai::agent(app.update_url.starts_with("http://127.0.0.1"))?.get(&app.update_url).set("accept", "application/vnd.github+json").timeout(Duration::from_secs(20)).call().map_err(|_| net.to_string())?;
    let v: Value = r.into_json().map_err(|_| net.to_string())?;
    let tag = v["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string();
    if ver(&tag).is_none() {
        return Err(net.into());
    }
    app.db.set("update_ts", &now().into())?;
    let a = v["assets"].as_array().into_iter().flatten().find(|a| a["name"].as_str().is_some_and(|n| ours(n))).cloned().unwrap_or_default();
    let sha = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).unwrap_or("").to_lowercase();
    if newer(&tag) {
        let first = app.db.get("update").is_none_or(|u| u["version"] != tag.as_str());
        app.db.set("update", &json!({"version": tag, "notes": cut(v["body"].as_str().unwrap_or(""), 6000), "url": a["browser_download_url"], "size": a["size"], "sha": sha, "page": v["html_url"]}))?;
        if first {
            app.notify("עדכון זמין לסדרנא", &format!("גרסה {tag} מוכנה להתקנה. אפשר לעדכן ממסך ההגדרות"));
        }
    }
    app.emit("update", json!({}));
    Ok(state(app))
}

/// מוריד את קובץ ההתקנה ומאמת אותו מול החתימה שפרסם GitHub.
pub fn download(app: &App) -> R<String> {
    let u = state(app)["available"].clone();
    let url = u["url"].as_str().unwrap_or("");
    let local = app.update_url.starts_with("http://127.0.0.1");
    if !url.starts_with("https://github.com/MeivinBemiktzat/Sadrana/releases/download/") && !(local && url.starts_with("http://127.0.0.1")) {
        return Err("לא נמצא קובץ התקנה במהדורה החדשה".into());
    }
    let sha = u["sha"].as_str().filter(|s| s.len() == 64).ok_or("למהדורה אין חתימת אימות, ולכן העדכון לא הורד")?.to_string();
    let dir = app.data.join("updates");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| io_he(&e))?;
    let f = dir.join(safe_name(url.rsplit('/').next().unwrap_or("update")));
    let r = ai::agent(local)?.get(url).timeout(Duration::from_secs(1200)).call().map_err(|_| "ההורדה נכשלה. ודאו שהכתובות github.com ו-githubusercontent.com פתוחות בסינון".to_string())?;
    let total = u["size"].as_u64().unwrap_or(1) as usize;
    let mut o = std::fs::File::create(&f).map_err(|e| io_he(&e))?;
    let mut rd = r.into_reader().take(400 << 20);
    let (mut b, mut n, mut h) = (vec![0u8; 1 << 16], 0usize, Sha256::new());
    loop {
        let k = rd.read(&mut b).map_err(|_| "ההורדה נקטעה. אפשר לנסות שוב".to_string())?;
        if k == 0 {
            break;
        }
        h.update(&b[..k]);
        o.write_all(&b[..k]).map_err(|e| io_he(&e))?;
        n += k;
        app.progress("update", n, total.max(n));
    }
    drop(o);
    if h.finalize().iter().map(|x| format!("{x:02x}")).collect::<String>() != sha {
        let _ = std::fs::remove_file(&f);
        return Err("הקובץ שהורד אינו תואם לחתימה של המהדורה, ולכן נמחק. ייתכן שההורדה נחסמה בסינון".into());
    }
    Ok(f.to_string_lossy().to_string())
}

/// בדיקה תקופתית, אלא אם המשתמש כיבה אותה.
pub fn tick(app: &App) {
    let last = app.db.get("update_ts").and_then(|v| v.as_i64()).unwrap_or(0);
    if app.db.get("update_check").is_none_or(|v| v != false) && now() - last > 20 * 3600 {
        let _ = check(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions() {
        assert!(newer("v99.0.0") && !newer("0.0.1") && !newer("x") && !newer(env!("CARGO_PKG_VERSION")));
        assert!(ver("0.10.0") > ver("0.9.9"));
    }
}
