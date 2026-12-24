//! גיבוי מוצפן, עיון בגיבויים ושחזור גרסאות קודמות.
use crate::{ops::Op, safe, scan, util::*, App};
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::params;
use serde_json::{json, Map, Value};
use std::fs;
use std::path::Path;
use std::sync::atomic::Ordering::Relaxed;

fn set_key(src: &str, dst: &str) -> String {
    format!("enc:{}|{}", path_key(src), path_key(dst))
}
pub fn encrypted(app: &App, src: &str, dst: &str) -> bool {
    app.db.get(&set_key(src, dst)).is_some()
}
fn target(app: &App, src: &str, dst: &str) -> String {
    if let Some(d) = app.db.get(&set_key(src, dst)).and_then(|v| v["dir"].as_str().map(String::from)) {
        return d;
    }
    if src.is_empty() || Path::new(src).is_file() { dst.into() } else { join(dst, &safe_name(&name_of(src))) }
}
fn stored(app: &App, src: &str, dst: &str) -> R<(String, safe::Key)> {
    let v = app.db.get(&set_key(src, dst)).ok_or("לגיבוי המוצפן לא הוגדרה סיסמה")?;
    let k = v["key"].as_str().and_then(crate::secret::open).and_then(|k| STANDARD.decode(k).ok()).and_then(|k| k.try_into().ok()).ok_or("המפתח השמור של הגיבוי אינו קריא. יש לפתוח את הגיבוי שוב עם הסיסמה")?;
    Ok((v["dir"].as_str().unwrap_or("").into(), k))
}

fn unlock(dir: &str, pass: &str) -> R<safe::Key> {
    let v: Value = fs::read(join(dir, "key.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or("זו אינה תיקיית גיבוי מוצפן של סדרנא")?;
    let d = |k: &str| STANDARD.decode(v[k].as_str().unwrap_or("")).unwrap_or_default();
    let k = safe::derive(pass, &d("salt"))?;
    if safe::dec(&k, &d("check")).ok().as_deref() != Some(b"sadrana") {
        return Err("הסיסמה שגויה".into());
    }
    Ok(k)
}
fn remember(app: &App, src: &str, dst: &str, dir: &str, k: &safe::Key) -> R<()> {
    app.db.set(&set_key(src, dst), &json!({"dir": dir, "key": crate::secret::seal(&STANDARD.encode(k))?}))
}

/// הכנת גיבוי מוצפן חדש, או חיבור לקיים באותו יעד עם אותה סיסמה.
pub fn setup(app: &App, src: &str, dst: &str, pass: &str) -> R<()> {
    if !Path::new(src).is_dir() {
        return Err("לגיבוי מוצפן יש לבחור תיקייה".into());
    }
    let dir = join(dst, &format!("{}.sadrana", safe_name(&name_of(src))));
    if Path::new(&join(&dir, "key.json")).is_file() {
        let k = unlock(&dir, pass).map_err(|_| "ביעד כבר קיים גיבוי מוצפן לתיקייה הזו, והסיסמה אינה מתאימה לו".to_string())?;
        return remember(app, src, dst, &dir, &k);
    }
    if pass.chars().count() < 8 {
        return Err("לסיסמת הגיבוי דרושים לפחות 8 תווים".into());
    }
    let salt = safe::random::<16>()?;
    let k = safe::derive(pass, &salt)?;
    fs::create_dir_all(&dir).map_err(|e| format!("יעד הגיבוי אינו זמין: {}", io_he(&e)))?;
    fs::write(join(&dir, "key.json"), json!({"format": 1, "salt": STANDARD.encode(salt), "check": STANDARD.encode(safe::enc(&k, b"sadrana")?)}).to_string()).map_err(|e| io_he(&e))?;
    save_index(&dir, &k, &json!({"source": src, "files": {}}))?;
    remember(app, src, dst, &dir, &k)
}

/// פתיחת גיבוי מוצפן קיים, למשל במחשב אחר.
pub fn open(app: &App, dir: &str, pass: &str) -> R<()> {
    let k = unlock(dir, pass)?;
    let ix = index(dir, &k)?;
    let (src, dst) = (ix["source"].as_str().unwrap_or("").to_string(), parent_of(dir));
    remember(app, &src, &dst, dir, &k)?;
    record(app, &name_of(&src), &src, &dst, "ok", ix["files"].as_object().map(|f| f.len()).unwrap_or(0) as i64, 0, "גיבוי קיים שנפתח בסיסמה")
}

fn index(dir: &str, k: &safe::Key) -> R<Value> {
    let b = fs::read(join(dir, "index")).map_err(|e| format!("הגיבוי אינו זמין: {}", io_he(&e)))?;
    serde_json::from_slice(&safe::dec(k, &b)?).map_err(|_| "רשימת הקבצים של הגיבוי פגומה".into())
}
fn save_index(dir: &str, k: &safe::Key, v: &Value) -> R<()> {
    let t = join(dir, "index.new");
    fs::write(&t, safe::enc(k, v.to_string().as_bytes())?).map_err(|e| io_he(&e))?;
    fs::rename(&t, join(dir, "index")).map_err(|e| io_he(&e))
}
fn blob(dir: &str, id: &str) -> String {
    join(dir, &format!("data/{}/{id}", id.get(..2).unwrap_or("00")))
}

#[allow(clippy::too_many_arguments)]
pub fn record(app: &App, name: &str, src: &str, dst: &str, st: &str, files: i64, bytes: i64, msg: &str) -> R<()> {
    app.db.exec("INSERT INTO backups(name,source,dest,created,last_run,status,files,bytes,message) VALUES(?1,?2,?3,?4,?4,?5,?6,?7,?8) ON CONFLICT(source,dest) DO UPDATE SET last_run=excluded.last_run,status=excluded.status,files=excluded.files,bytes=excluded.bytes,message=excluded.message", params![name, src, dst, now(), st, files, bytes, msg])?;
    Ok(())
}

/// גיבוי מצטבר מוצפן: גם שמות הקבצים אינם גלויים ביעד.
pub fn run(app: &App, src: &str, dst: &str, name: Option<&str>) -> R<Value> {
    let nm = name.map(String::from).unwrap_or_else(|| name_of(src));
    let (mut n, mut bytes, mut kept, mut all, mut errs) = (0i64, 0i64, 0i64, 0i64, vec![]);
    let r = (|| -> R<()> {
        let (dir, k) = stored(app, src, dst)?;
        let mut ix = index(&dir, &k)?;
        let base = if Path::new(src).is_dir() { src.to_string() } else { parent_of(src) };
        let mut files: Map<String, Value> = ix["files"].take().as_object().cloned().unwrap_or_default();
        let mut st = vec![src.to_string()];
        while let Some(p) = st.pop() {
            if app.stopping.load(Relaxed) {
                errs.push("הגיבוי נקטע בסגירת התוכנה".into());
                break;
            }
            let Ok(md) = fs::symlink_metadata(&p) else {
                errs.push(format!("{}: אינו זמין", name_of(&p)));
                continue;
            };
            if md.file_type().is_symlink() || (md.is_dir() && (scan::skip_dir(app, &p, &name_of(&p)) || is_within(&p, &dir))) {
                continue;
            }
            if md.is_dir() {
                match fs::read_dir(&p) {
                    Ok(rd) => st.extend(rd.flatten().map(|e| e.path().to_string_lossy().to_string())),
                    Err(e) => errs.push(format!("{}: {}", name_of(&p), io_he(&e))),
                }
                continue;
            }
            all += 1;
            let rel = p[dir_prefix(&base).len()..].replace('\\', "/");
            let old = files.get(&rel).cloned();
            if old.as_ref().is_some_and(|o| o["size"] == md.len() && (o["mtime"].as_i64().unwrap_or(0) - mtime_of(&md)).abs() <= 2) {
                continue;
            }
            let id: String = safe::random::<16>()?.iter().map(|b| format!("{b:02x}")).collect();
            let to = blob(&dir, &id);
            let _ = fs::create_dir_all(parent_of(&to));
            if let Err(e) = safe::enc_file(&k, &p, &to) {
                let _ = fs::remove_file(&to);
                errs.push(format!("{}: {e}", name_of(&p)));
                continue;
            }
            let mut v = vec![];
            if let Some(o) = old {
                v = o["versions"].as_array().cloned().unwrap_or_default();
                v.push(json!({"id": o["id"], "size": o["size"], "mtime": o["mtime"], "ts": o["ts"]}));
                kept += 1;
            }
            files.insert(rel, json!({"id": id, "size": md.len(), "mtime": mtime_of(&md), "ts": now(), "versions": v}));
            n += 1;
            bytes += md.len() as i64;
            // שמירת ביניים, כדי שהפסקה באמצע לא תאבד את מה שכבר גובה
            if n % 500 == 0 {
                save_index(&dir, &k, &json!({"source": src, "files": files}))?;
            }
        }
        save_index(&dir, &k, &json!({"source": src, "files": files}))
    })();
    let (st, msg) = match &r {
        Err(e) => ("failed", e.clone()),
        Ok(()) if !errs.is_empty() => ("partial", format!("{} קבצים לא גובו: {}", errs.len(), errs.iter().take(3).cloned().collect::<Vec<_>>().join("; "))),
        Ok(()) => ("ok", format!("{n} קבצים הוצפנו והועתקו, {} ללא שינוי", all - n)),
    };
    record(app, &nm, src, dst, st, all, bytes, &msg)?;
    r?;
    Ok(json!({"copied": n, "bytes": bytes, "kept_versions": kept, "total": all, "errors": errs.len(), "message": msg}))
}

pub fn list(app: &App) -> R<Vec<Value>> {
    let mut v = app.db.rows("SELECT * FROM backups ORDER BY last_run DESC", [])?;
    for b in v.iter_mut() {
        let (s, d) = (b["source"].as_str().unwrap_or("").to_string(), b["dest"].as_str().unwrap_or("").to_string());
        b["encrypted"] = encrypted(app, &s, &d).into();
        b["target"] = target(app, &s, &d).into();
    }
    Ok(v)
}
fn get(app: &App, id: i64) -> R<(String, String, String)> {
    let b = app.db.row("SELECT source,dest FROM backups WHERE id=?1", [id])?.ok_or("הגיבוי לא נמצא")?;
    let (s, d) = (b["source"].as_str().unwrap_or("").to_string(), b["dest"].as_str().unwrap_or("").to_string());
    let t = target(app, &s, &d);
    if !Path::new(&t).is_dir() {
        return Err("תיקיית הגיבוי אינה זמינה כרגע. אם היא בכונן חיצוני, חברו אותו ונסו שוב".into());
    }
    Ok((s, d, t))
}

/// תוכן הגיבוי: תיקייה אחת, או תוצאות חיפוש בכולו. שמות יחסיים עם "/".
pub fn browse(app: &App, id: i64, path: &str, q: &str) -> R<Value> {
    let (s, d, t) = get(app, id)?;
    let q = q.trim().to_lowercase();
    // rel -> (size, mtime, versions)
    let mut all: Vec<(String, i64, i64, i64)> = vec![];
    if encrypted(app, &s, &d) {
        let (dir, k) = stored(app, &s, &d)?;
        for (rel, f) in index(&dir, &k)?["files"].as_object().into_iter().flatten() {
            all.push((rel.clone(), f["size"].as_i64().unwrap_or(0), f["mtime"].as_i64().unwrap_or(0), f["versions"].as_array().map(|v| v.len()).unwrap_or(0) as i64));
        }
    } else {
        let mut vers: std::collections::HashMap<String, i64> = Default::default();
        for st in fs::read_dir(join(&t, ".versions")).into_iter().flatten().flatten() {
            let b = st.path().to_string_lossy().to_string();
            walk(&b, &mut |rel, _| *vers.entry(rel).or_default() += 1);
        }
        walk(&t, &mut |rel, md| {
            if !rel.starts_with(".versions/") {
                let v = vers.remove(&rel).unwrap_or(0);
                all.push((rel, md.len() as i64, mtime_of(md), v));
            }
        });
        // קבצים שנותרו מהם רק גרסאות קודמות
        all.extend(vers.into_iter().map(|(r, n)| (r, 0, 0, n)));
    }
    let row = |x: &(String, i64, i64, i64)| json!({"rel": x.0, "name": x.0.rsplit('/').next(), "size": x.1, "mtime": x.2, "versions": x.3});
    let total = all.len();
    if !q.is_empty() {
        all.retain(|x| x.0.to_lowercase().contains(&q));
        all.sort();
        return Ok(json!({"path": "", "dirs": [], "files": all.iter().take(500).map(row).collect::<Vec<_>>(), "total": total, "source": s}));
    }
    let pre = if path.is_empty() { String::new() } else { format!("{}/", path.trim_matches('/')) };
    let mut dirs: std::collections::BTreeMap<String, (i64, i64)> = Default::default();
    let mut files = vec![];
    for x in &all {
        let Some(r) = x.0.strip_prefix(&pre) else { continue };
        match r.split_once('/') {
            Some((d, _)) => {
                let e = dirs.entry(d.into()).or_default();
                e.0 += 1;
                e.1 += x.1;
            }
            None => files.push(x.clone()),
        }
    }
    files.sort();
    Ok(json!({"path": path, "dirs": dirs.into_iter().map(|(n, x)| json!({"rel": format!("{pre}{n}"), "name": n, "files": x.0, "size": x.1})).collect::<Vec<_>>(), "files": files.iter().take(3000).map(row).collect::<Vec<_>>(), "total": total, "source": s}))
}
fn walk(base: &str, f: &mut dyn FnMut(String, &fs::Metadata)) {
    let mut st = vec![base.to_string()];
    let n = dir_prefix(base).len();
    while let Some(d) = st.pop() {
        for e in fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path().to_string_lossy().to_string();
            match e.metadata() {
                Ok(m) if m.is_dir() => st.push(p),
                Ok(m) => f(p[n..].replace('\\', "/"), &m),
                _ => {}
            }
        }
    }
}

pub fn versions(app: &App, id: i64, rel: &str) -> R<Vec<Value>> {
    let (s, d, t) = get(app, id)?;
    let mut v = vec![];
    if encrypted(app, &s, &d) {
        let (dir, k) = stored(app, &s, &d)?;
        let f = index(&dir, &k)?["files"][rel].clone();
        let j = |f: &Value, cur: bool| json!({"stamp": f["id"], "size": f["size"], "mtime": f["mtime"], "ts": f["ts"], "current": cur});
        v.push(j(&f, true));
        v.extend(f["versions"].as_array().into_iter().flatten().rev().map(|x| j(x, false)));
        return Ok(v);
    }
    let rel = safe_rel(rel)?;
    if let Ok(m) = fs::metadata(join(&t, &rel)) {
        v.push(json!({"stamp": "", "size": m.len(), "mtime": mtime_of(&m), "current": true}));
    }
    let mut st: Vec<String> = fs::read_dir(join(&t, ".versions")).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    st.sort();
    for x in st.into_iter().rev() {
        if let Ok(m) = fs::metadata(join(&t, &format!(".versions/{x}/{rel}"))) {
            v.push(json!({"stamp": x, "size": m.len(), "mtime": mtime_of(&m), "current": false}));
        }
    }
    Ok(v)
}
fn safe_rel(r: &str) -> R<String> {
    if r.is_empty() || r.contains(':') || r.starts_with(['/', '\\']) || r.split(['/', '\\']).any(|x| x == ".." || x == ".") {
        return Err("נתיב לא תקין בגיבוי".into());
    }
    Ok(r.into())
}

/// תוכנית שחזור: למקום המקורי, או לתיקייה אחרת. תיקייה משוחזרת על כל תוכנה.
pub fn restore(app: &App, id: i64, items: &[Value], to: &str) -> R<Vec<Op>> {
    let (s, d, t) = get(app, id)?;
    let base = if !to.is_empty() { to.to_string() } else if Path::new(&t).join(name_of(&s)).is_file() && !Path::new(&s).is_dir() && t == d { parent_of(&s) } else { s.clone() };
    if !is_abs(&base) {
        return Err("המקום המקורי אינו ידוע. יש לבחור תיקייה לשחזור".into());
    }
    let mut list: Vec<(String, String)> = vec![];
    for i in items {
        let rel = i["rel"].as_str().unwrap_or("");
        if i["dir"] == true {
            let mut st = vec![rel.to_string()];
            while let Some(p) = st.pop() {
                let b = browse(app, id, &p, "")?;
                list.extend(b["files"].as_array().into_iter().flatten().filter(|f| f["size"].as_i64() != Some(0) || f["mtime"] != 0).filter_map(|f| f["rel"].as_str().map(|r| (r.to_string(), String::new()))));
                st.extend(b["dirs"].as_array().into_iter().flatten().filter_map(|x| x["rel"].as_str().map(String::from)));
            }
        } else {
            list.push((rel.into(), i["stamp"].as_str().unwrap_or("").into()));
        }
    }
    let enc = encrypted(app, &s, &d);
    list.into_iter().map(|(rel, stamp)| {
        let rel = safe_rel(&rel)?;
        let src = if enc || stamp.is_empty() { join(&t, if enc { "" } else { &rel }) } else { join(&t, &format!(".versions/{stamp}/{rel}")) };
        Ok(Op { op: "restore".into(), src, dst: join(&base, &rel), reason: if stamp.is_empty() { "העותק האחרון בגיבוי".into() } else { "גרסה קודמת מהגיבוי".into() }, data: json!({"rel": rel, "stamp": stamp, "enc": enc.then(|| json!([s, d]))}) })
    }).collect()
}

/// מפיק את הקובץ המשוחזר אל tmp.
pub fn produce(app: &App, o: &Op, tmp: &str) -> R<()> {
    if o.data["enc"].is_array() {
        let (dir, k) = stored(app, o.data["enc"][0].as_str().unwrap_or(""), o.data["enc"][1].as_str().unwrap_or(""))?;
        let f = index(&dir, &k)?["files"][o.data["rel"].as_str().unwrap_or("")].clone();
        let st = o.data["stamp"].as_str().unwrap_or("");
        let v = if st.is_empty() || f["id"] == st { f } else { f["versions"].as_array().into_iter().flatten().find(|v| v["id"] == st).cloned().ok_or("הגרסה לא נמצאה בגיבוי")? };
        safe::dec_file(&k, &blob(&dir, v["id"].as_str().unwrap_or("")), tmp)?;
        if let Ok(f) = fs::File::options().write(true).open(tmp) {
            let _ = f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(v["mtime"].as_i64().unwrap_or(0).max(0) as u64));
        }
        return Ok(());
    }
    let md = fs::metadata(&o.src).map_err(|e| io_he(&e))?;
    fs::copy(&o.src, tmp).map_err(|e| io_he(&e))?;
    if let (Ok(t), Ok(f)) = (md.modified(), fs::File::options().write(true).open(tmp)) {
        let _ = f.set_modified(t);
    }
    Ok(())
}

pub fn forget(app: &App, id: i64) -> R<()> {
    let b = app.db.row("SELECT source,dest FROM backups WHERE id=?1", [id])?.ok_or("הגיבוי לא נמצא")?;
    app.db.exec("DELETE FROM settings WHERE key=?1", [set_key(b["source"].as_str().unwrap_or(""), b["dest"].as_str().unwrap_or(""))])?;
    app.db.exec("DELETE FROM backups WHERE id=?1", [id]).map(|_| ())
}
