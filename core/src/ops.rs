//! ביצוע פעולות: תוכניות לאישור, הגנות, יומן, סל שחזור וביטול.
use crate::{projects, scan, util::*, App};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::sync::Arc;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Op {
    /// move | copy | rename | trash | mkdir | write | zip | unzip | backup | append | restore | pdf | convert | tag | assign | create_project | create_automation | create_tool
    pub op: String,
    pub src: String,
    pub dst: String,
    pub reason: String,
    pub data: Value,
}

impl Op {
    pub fn new(op: &str, src: &str, dst: &str, reason: &str) -> Op {
        Op { op: op.into(), src: src.into(), dst: dst.into(), reason: reason.into(), data: Value::Null }
    }
}

/// נתיבים שסדרנא לעולם אינה משנה.
pub fn protected(app: &App, p: &str) -> Option<String> {
    let c = clean_path(p);
    if c.is_empty() || !is_abs(&c) {
        return Some("הנתיב אינו נתיב מלא".into());
    }
    if Path::new(&c).parent().is_none() {
        return Some("לא ניתן לשנות את שורש הכונן".into());
    }
    if is_within(&c, &app.data.to_string_lossy()) || is_within(&app.data.to_string_lossy(), &c) {
        return Some("זו תיקיית הנתונים של סדרנא".into());
    }
    if app.known_folders().iter().any(|k| same_path(&k.2, &c)) || dirs::home_dir().is_some_and(|h| is_within(&h.to_string_lossy(), &c)) {
        return Some("זו תיקיית מערכת של המשתמש".into());
    }
    #[cfg(windows)]
    {
        let rest: Vec<String> = c.split('\\').skip(1).map(|s| s.to_lowercase()).collect();
        let first = rest.first().map(|s| s.as_str()).unwrap_or("");
        if ["windows", "program files", "program files (x86)", "programdata", "$recycle.bin", "system volume information", "boot", "recovery"].contains(&first) {
            return Some("זו תיקיית מערכת של Windows".into());
        }
        if first == "users" && rest.get(2).map(|s| s.as_str()) == Some("appdata") {
            return Some("זו תיקיית נתונים של תוכנות".into());
        }
    }
    #[cfg(not(windows))]
    {
        const SYS: &[&str] = if cfg!(target_os = "macos") {
            &["/System", "/Library", "/Applications", "/usr", "/bin", "/sbin", "/etc", "/private/etc", "/private/var/db", "/var/db", "/dev", "/cores", "/opt"]
        } else if cfg!(target_os = "android") {
            &["/system", "/vendor", "/product", "/apex", "/data", "/proc", "/sys", "/dev", "/etc"]
        } else {
            &["/etc", "/usr", "/bin", "/sbin", "/lib", "/lib64", "/boot", "/proc", "/sys", "/dev", "/var", "/opt", "/snap", "/run/systemd"]
        };
        if SYS.iter().any(|r| is_within(&c, r)) {
            return Some("זו תיקיית מערכת".into());
        }
        if crate::platform::volumes().iter().any(|v| same_path(&v.0, &c)) {
            return Some("לא ניתן לשנות את שורש הכונן".into());
        }
        // נתונים של תוכנות אחרות
        let home = if cfg!(target_os = "android") { crate::platform::volumes().into_iter().map(|v| format!("{}/Android", v.0)).collect() } else { dirs::home_dir().map(|h| [if cfg!(target_os = "macos") { "Library" } else { ".config" }, ".local/share", ".ssh", ".gnupg"].iter().map(|x| format!("{}/{x}", h.display())).collect()).unwrap_or(vec![]) };
        // תיקיות הענן של macOS נמצאות בתוך Library, והן של המשתמש
        let cloud = cfg!(target_os = "macos") && (c.contains("/Library/Mobile Documents/") || c.contains("/Library/CloudStorage/"));
        if !cloud && home.iter().any(|r: &String| is_within(&c, r)) {
            return Some("זו תיקיית נתונים של תוכנות".into());
        }
    }
    None
}

/// בדיקת תקינות מראש; מחזירה את הבעיה, אם יש.
pub fn check(app: &App, o: &Op) -> Option<String> {
    let needs_src = matches!(o.op.as_str(), "move" | "copy" | "rename" | "trash" | "unzip" | "backup" | "tag" | "convert" | "restore");
    let needs_dst = matches!(o.op.as_str(), "move" | "copy" | "rename" | "mkdir" | "write" | "append" | "zip" | "unzip" | "backup" | "convert" | "restore" | "pdf");
    let changes_src = matches!(o.op.as_str(), "move" | "rename" | "trash");
    if needs_src && !is_abs(&o.src) {
        return Some("חסר נתיב מקור מלא".into());
    }
    if changes_src {
        if let Some(e) = protected(app, &o.src) {
            return Some(e);
        }
    }
    if needs_dst && !(o.op == "backup" && is_abs(&o.dst) && Path::new(&o.dst).parent().is_none()) {
        if let Some(e) = protected(app, &o.dst).filter(|_| !(o.op == "mkdir" && Path::new(&o.dst).is_dir())) {
            return Some(format!("יעד לא חוקי: {e}"));
        }
    }
    if matches!(o.op.as_str(), "move" | "copy" | "backup") && Path::new(&o.src).is_dir() && is_within(&o.dst, &o.src) {
        return Some("לא ניתן להעביר או להעתיק תיקייה לתוך עצמה".into());
    }
    None
}

pub fn normalize(app: &App, ops: &mut Vec<Op>) {
    for o in ops.iter_mut() {
        if !o.src.is_empty() {
            o.src = crate::search::resolve_folder(app, &o.src);
        }
        if o.op == "rename" && !o.dst.is_empty() && !o.dst.contains(['/', '\\']) {
            o.dst = join(&parent_of(&o.src), &safe_name(&o.dst));
        } else if !o.dst.is_empty() {
            let trailing = o.dst.ends_with(['/', '\\']);
            o.dst = crate::search::resolve_folder(app, &o.dst);
            // יעד שהוא תיקייה: הקובץ נכנס לתוכה בשמו
            if matches!(o.op.as_str(), "move" | "copy") && (trailing || Path::new(&o.dst).is_dir()) && !same_path(&o.src, &o.dst) {
                o.dst = join(&o.dst, &name_of(&o.src));
            }
        }
    }
    ops.retain(|o| !(matches!(o.op.as_str(), "move" | "rename") && o.src == o.dst));
}

/// שומר תוכנית לאישור המשתמש.
pub fn propose(app: &App, title: &str, reason: &str, origin: &str, origin_id: Option<i64>, conv: Option<i64>, mut ops: Vec<Op>) -> R<i64> {
    normalize(app, &mut ops);
    if ops.is_empty() {
        return Err("אין פעולות לביצוע – הכול כבר במקום".into());
    }
    if ops.len() > 20_000 {
        return Err("התוכנית גדולה מדי (מעל 20,000 פעולות)".into());
    }
    let id = app.db.insert("INSERT INTO plans(title,reason,origin,origin_id,conv_id,ops,status,created) VALUES(?1,?2,?3,?4,?5,?6,'pending',?7)", params![title, reason, origin, origin_id, conv, serde_json::to_string(&ops).es()?, now()])?;
    app.emit("plans", json!({"id": id}));
    Ok(id)
}

/// תוכנית להצגה: כל פעולה עם מצבה ועם אזהרות.
pub fn plan(app: &App, id: i64) -> R<Value> {
    let mut p = app.db.row("SELECT * FROM plans WHERE id=?1", [id])?.ok_or("התוכנית לא נמצאה")?;
    let ops: Vec<Op> = serde_json::from_value(p["ops"].take()).unwrap_or_default();
    let mut c = std::collections::BTreeMap::<String, i64>::new();
    let mut bytes = 0i64;
    let pending = p["status"] == "pending";
    let mut created: std::collections::HashSet<String> = Default::default();
    let v: Vec<Value> = ops.iter().enumerate().map(|(i, o)| {
        *c.entry(o.op.clone()).or_default() += 1;
        let mut j = serde_json::to_value(o).unwrap_or_default();
        j["i"] = i.into();
        if matches!(o.op.as_str(), "write" | "append") {
            j["data"] = json!({"bytes": o.data["text"].as_str().map(|t| t.len()).or(o.data["b64"].as_str().map(|t| t.len() / 4 * 3)).unwrap_or(0)});
        }
        if pending {
            let mut warn = check(app, o);
            if warn.is_none() && matches!(o.op.as_str(), "move" | "copy" | "rename" | "trash" | "unzip" | "tag" | "convert" | "pdf") && !o.src.is_empty() && !created.contains(&path_key(&o.src)) {
                match fs::metadata(&o.src) {
                    Ok(m) => bytes += if m.is_file() { m.len() as i64 } else { 0 },
                    Err(_) => warn = Some("הקובץ כבר אינו במקומו".into()),
                }
            }
            if warn.is_none() && matches!(o.op.as_str(), "move" | "copy" | "rename") && Path::new(&o.dst).exists() {
                j["note"] = "ביעד קיים קובץ בשם זהה – יישמר בשם נוסף".into();
            }
            if o.op == "restore" && Path::new(&o.dst).exists() {
                j["note"] = "הקובץ הקיים יוחלף, והוא יישמר לשחזור בביטול הפעולה".into();
            }
            created.insert(path_key(&o.dst));
            if let Some(w) = warn {
                j["warn"] = w.into();
            }
        }
        j
    }).collect();
    p["counts"] = json!(c);
    p["bytes"] = bytes.into();
    p["total"] = v.len().into();
    p["ops"] = v.into();
    if let Some(b) = p["batch_id"].as_i64() {
        p["batch"] = app.db.row("SELECT * FROM batches WHERE id=?1", [b])?.unwrap_or_default();
        p["errors"] = app.db.rows("SELECT kind,src,dst,error FROM operations WHERE batch_id=?1 AND status='failed' LIMIT 50", [b])?.into();
    }
    Ok(p)
}

pub fn decide(app: &Arc<App>, id: i64, approve: bool, skip: &[usize]) -> R<Value> {
    // תפיסה אטומית: לחיצה כפולה לא תריץ פעמיים
    let n = app.db.exec("UPDATE plans SET status=?1,decided=?2 WHERE id=?3 AND status='pending'", params![if approve { "running" } else { "rejected" }, now(), id])?;
    if n == 0 {
        return Err("התוכנית כבר טופלה".into());
    }
    if approve {
        let p = app.db.row("SELECT * FROM plans WHERE id=?1", [id])?.unwrap_or_default();
        let ops: Vec<Op> = serde_json::from_value(p["ops"].clone()).unwrap_or_default();
        let ops: Vec<Op> = ops.into_iter().enumerate().filter(|(i, _)| !skip.contains(i)).map(|x| x.1).collect();
        let s = |k: &str| p[k].as_str().unwrap_or("").to_string();
        let r = execute(app, &s("title"), &s("reason"), &s("origin"), p["origin_id"].as_i64(), &ops)?;
        let st = if r.failed == 0 { "done" } else if r.ok == 0 { "failed" } else { "partial" };
        app.db.exec("UPDATE plans SET status=?1,batch_id=?2 WHERE id=?3", params![st, r.batch, id])?;
        app.db.exec("UPDATE runs SET status=?1,batch_id=?2 WHERE plan_id=?3", params![if st == "done" { "ok" } else { st }, r.batch, id])?;
    } else {
        app.db.exec("UPDATE runs SET status='rejected' WHERE plan_id=?1", [id])?;
    }
    app.emit("plans", json!({"id": id}));
    plan(app, id)
}

pub struct Outcome {
    pub batch: i64,
    pub ok: i64,
    pub failed: i64,
    pub errors: Vec<String>,
}

pub fn execute(app: &Arc<App>, title: &str, reason: &str, origin: &str, origin_id: Option<i64>, ops: &[Op]) -> R<Outcome> {
    let _g = app.op_lock.lock().unwrap_or_else(|e| e.into_inner());
    let batch = app.db.insert("INSERT INTO batches(title,reason,origin,origin_id,ts) VALUES(?1,?2,?3,?4,?5)", params![title, reason, origin, origin_id, now()])?;
    let (mut ok, mut failed, mut errors, mut touched) = (0, 0, vec![], vec![]);
    for (i, o) in ops.iter().enumerate() {
        // נרשם לפני הביצוע, כדי שגם הפסקת חשמל תשאיר עקבות
        let oid = app.db.insert("INSERT INTO operations(batch_id,kind,src,dst,reason,status,ts) VALUES(?1,?2,?3,?4,?5,'running',?6)", params![batch, o.op, o.src, o.dst, o.reason, now()])?;
        let r = match check(app, o) {
            Some(e) => Err(e),
            None => run_one(app, batch, oid, o),
        };
        match r {
            Ok((dst, data)) => {
                ok += 1;
                app.db.exec("UPDATE operations SET status='done',dst=?1,data=?2 WHERE id=?3", params![dst, data.to_string(), oid])?;
                touched.push(o.src.clone());
                touched.push(dst);
            }
            Err(e) => {
                failed += 1;
                app.db.exec("UPDATE operations SET status='failed',error=?1 WHERE id=?2", params![e, oid])?;
                if errors.len() < 20 {
                    errors.push(format!("{}: {e}", name_of(if o.src.is_empty() { &o.dst } else { &o.src })));
                }
            }
        }
        if ops.len() > 20 {
            app.progress("ops", i + 1, ops.len());
        }
    }
    app.db.exec("UPDATE batches SET ok=?1,failed=?2 WHERE id=?3", [ok, failed, batch])?;
    after(app, touched);
    Ok(Outcome { batch, ok, failed, errors })
}

fn after(app: &Arc<App>, mut t: Vec<String>) {
    t.retain(|p| is_abs(p));
    t.sort();
    t.dedup();
    app.touch(&t);
    if !t.is_empty() {
        app.enqueue(scan::Job::Paths(t));
    }
    app.emit("ops", json!({}));
    app.emit("files", json!({}));
}

fn vault_dir(app: &App, src: &str) -> String {
    #[cfg(windows)]
    {
        // באותו כונן – העברה מיידית בלי העתקה
        let d = |p: &str| p.get(..2).unwrap_or("").to_uppercase();
        let data = app.data.to_string_lossy().to_string();
        if d(src) != d(&data) && src.get(1..2) == Some(":") {
            let v = format!("{}\\.sadrana-vault", d(src));
            if fs::create_dir_all(&v).is_ok() {
                let w = wide(&v);
                unsafe { windows_sys::Win32::Storage::FileSystem::SetFileAttributesW(w.as_ptr(), 2) };
                return v;
            }
        }
    }
    // באותה מחיצה – העברה מיידית בלי העתקה
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let dev = |p: &Path| fs::metadata(p).ok().map(|m| m.dev());
        if dev(Path::new(&parent_of(src))) != dev(&app.data) || cfg!(target_os = "android") {
            if let Some(v) = crate::platform::volumes().into_iter().filter(|v| v.0 != "/" && is_within(src, &v.0)).max_by_key(|v| v.0.len()) {
                let v = format!("{}/.sadrana-vault", v.0);
                if fs::create_dir_all(&v).is_ok() {
                    // הגלריה אינה מציגה קבצים מסל השחזור
                    let _ = fs::write(format!("{v}/.nomedia"), "");
                    return v;
                }
            }
        }
    }
    let _ = src;
    app.data.join("vault").to_string_lossy().to_string()
}

fn copy_tree(a: &Path, b: &Path) -> std::io::Result<()> {
    let md = fs::symlink_metadata(a)?;
    if md.file_type().is_symlink() {
        return Err(std::io::Error::other("קישור סימבולי אינו נתמך"));
    }
    if md.is_dir() {
        fs::create_dir_all(b)?;
        for e in fs::read_dir(a)? {
            let e = e?;
            copy_tree(&e.path(), &b.join(e.file_name()))?;
        }
    } else {
        fs::copy(a, b)?;
        if let (Ok(t), Ok(f)) = (md.modified(), fs::File::options().write(true).open(b)) {
            let _ = f.set_modified(t);
        }
        if fs::metadata(b)?.len() != md.len() {
            return Err(std::io::Error::other("ההעתקה לא הושלמה"));
        }
    }
    Ok(())
}

/// העברה בטוחה: שינוי שם באותו כונן, או העתקה מאומתת ואז הסרה בין כוננים.
fn mv(a: &str, b: &str) -> R<()> {
    if let Some(p) = Path::new(b).parent() {
        fs::create_dir_all(p).map_err(|e| io_he(&e))?;
    }
    match fs::rename(a, b) {
        Ok(()) => Ok(()),
        Err(e) if matches!(e.raw_os_error(), Some(17) | Some(18)) => {
            let (pa, pb) = (Path::new(a), Path::new(b));
            if let Err(e) = copy_tree(pa, pb) {
                let _ = if pb.is_dir() { fs::remove_dir_all(pb) } else { fs::remove_file(pb) };
                return Err(io_he(&e));
            }
            (if pa.is_dir() { fs::remove_dir_all(pa) } else { fs::remove_file(pa) }).map_err(|e| format!("הקובץ הועתק ליעד אך המקור לא הוסר: {}", io_he(&e)))
        }
        Err(e) => Err(io_he(&e)),
    }
}

fn index_move(app: &App, a: &str, b: &str) {
    let (lo, hi) = range_of(a);
    let v: Vec<(i64, String)> = app.db.with(|c| c.prepare("SELECT id,path FROM files WHERE path=?1 OR (path>=?2 AND path<?3)")?.query_map([a, &lo, &hi], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()).unwrap_or_default();
    let _ = app.db.tx(|c| {
        for (id, p) in &v {
            scan::repath(c, *id, &format!("{b}{}", &p[a.len()..]), true)?;
        }
        Ok(())
    });
}

fn to_vault(app: &App, batch: i64, oid: i64, src: &str) -> R<String> {
    let v = join(&vault_dir(app, src), &format!("{batch}/{oid}/{}", name_of(src)));
    mv(src, &v)?;
    Ok(v)
}

fn id_of(app: &App, name: &str, data: &Value) -> R<i64> {
    data["project_id"].as_i64().or_else(|| projects::find_by_name(app, name).and_then(|p| p["id"].as_i64())).ok_or_else(|| format!("הפרויקט \"{name}\" לא נמצא"))
}

fn run_one(app: &Arc<App>, batch: i64, oid: i64, o: &Op) -> R<(String, Value)> {
    let nil = Value::Null;
    let exists = |p: &str| fs::symlink_metadata(p).is_ok();
    if matches!(o.op.as_str(), "move" | "copy" | "rename" | "trash" | "unzip" | "backup" | "tag" | "convert" | "restore") && !exists(&o.src) {
        return Err("הקובץ או התיקייה לא נמצאו".into());
    }
    match o.op.as_str() {
        "move" | "rename" => {
            // שינוי אותיות גדולות/קטנות בלבד אינו התנגשות
            let dst = if same_path(&o.src, &o.dst) { o.dst.clone() } else { unique_path(&o.dst) };
            app.touch(&[o.src.clone(), dst.clone()]);
            mv(&o.src, &dst)?;
            index_move(app, &o.src, &dst);
            Ok((dst, nil))
        }
        "copy" => {
            let dst = unique_path(&o.dst);
            app.touch(&[dst.clone()]);
            fs::create_dir_all(parent_of(&dst)).map_err(|e| io_he(&e))?;
            copy_tree(Path::new(&o.src), Path::new(&dst)).map_err(|e| io_he(&e))?;
            Ok((dst, nil))
        }
        "trash" => {
            app.touch(&[o.src.clone()]);
            let info = app.db.row("SELECT size,project_id,project_src,project_conf,project_reason,tags,caption FROM files WHERE path=?1", [&o.src])?.unwrap_or_default();
            let v = to_vault(app, batch, oid, &o.src)?;
            Ok((v, info))
        }
        "mkdir" => {
            if Path::new(&o.dst).is_dir() {
                return Ok((o.dst.clone(), json!({"existed": true})));
            }
            fs::create_dir_all(&o.dst).map_err(|e| io_he(&e))?;
            Ok((o.dst.clone(), nil))
        }
        "write" => {
            let dst = unique_path(&o.dst);
            app.touch(&[dst.clone()]);
            fs::create_dir_all(parent_of(&dst)).map_err(|e| io_he(&e))?;
            let b = match o.data["b64"].as_str() {
                Some(b) => base64::Engine::decode(&base64::engine::general_purpose::STANDARD, b).es()?,
                None => o.data["text"].as_str().unwrap_or("").as_bytes().to_vec(),
            };
            fs::write(&dst, b).map_err(|e| io_he(&e))?;
            Ok((dst, nil))
        }
        // הוספת שורות לקובץ CSV מצטבר. הביטול מחזיר את האורך הקודם
        "append" => {
            use std::io::Write;
            app.touch(&[o.dst.clone()]);
            fs::create_dir_all(parent_of(&o.dst)).map_err(|e| io_he(&e))?;
            let was = fs::metadata(&o.dst).map(|m| m.len()).unwrap_or(0);
            let mut f = fs::File::options().create(true).append(true).open(&o.dst).map_err(|e| if was > 0 { format!("{} ייתכן שהקובץ פתוח ב-Excel", io_he(&e)) } else { io_he(&e) })?;
            let t = o.data["text"].as_str().unwrap_or("");
            let head = o.data["head"].as_str().unwrap_or("");
            let all = if was == 0 { format!("\u{FEFF}{head}{t}") } else { t.to_string() };
            f.write_all(all.as_bytes()).map_err(|e| io_he(&e))?;
            Ok((o.dst.clone(), json!({"was": was, "added": all.len()})))
        }
        "pdf" => {
            let dst = unique_path(&if o.data["action"] == "split" || ext_of(&o.dst) == "pdf" { o.dst.clone() } else { format!("{}.pdf", o.dst) });
            for f in crate::pdf::files_of(&o.src, &o.data) {
                if !exists(&f) {
                    return Err(format!("{}: הקובץ לא נמצא", name_of(&f)));
                }
            }
            app.touch(&[dst.clone()]);
            fs::create_dir_all(parent_of(&dst)).map_err(|e| io_he(&e))?;
            let r = std::panic::catch_unwind(|| crate::pdf::run(&o.src, &dst, &o.data)).unwrap_or_else(|_| Err("מבנה ה-PDF אינו נתמך".into()));
            if r.is_err() {
                let _ = if Path::new(&dst).is_dir() { fs::remove_dir_all(&dst) } else { fs::remove_file(&dst) };
            }
            Ok((dst, r?))
        }
        "convert" => {
            let dst = unique_path(&o.dst);
            app.touch(&[dst.clone()]);
            fs::create_dir_all(parent_of(&dst)).map_err(|e| io_he(&e))?;
            let r = convert(&o.src, &dst, &o.data);
            if r.is_err() {
                let _ = fs::remove_file(&dst);
            }
            Ok((dst, r?))
        }
        "restore" => {
            app.touch(&[o.dst.clone()]);
            fs::create_dir_all(parent_of(&o.dst)).map_err(|e| io_he(&e))?;
            let tmp = join(&parent_of(&o.dst), &format!("~{oid}.sadrana.tmp"));
            if let Err(e) = crate::backup::produce(app, o, &tmp) {
                let _ = fs::remove_file(&tmp);
                return Err(e);
            }
            let old = if exists(&o.dst) { Some(to_vault(app, batch, oid, &o.dst)?) } else { None };
            if let Err(e) = mv(&tmp, &o.dst) {
                if let Some(v) = &old {
                    let _ = mv(v, &o.dst);
                }
                return Err(e);
            }
            Ok((o.dst.clone(), json!({"replaced": old})))
        }
        "zip" => {
            let dst = unique_path(&if ext_of(&o.dst) == "zip" { o.dst.clone() } else { format!("{}.zip", o.dst) });
            let mut src: Vec<String> = o.data["files"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            if !o.src.is_empty() {
                src.push(o.src.clone());
            }
            app.touch(&[dst.clone()]);
            fs::create_dir_all(parent_of(&dst)).map_err(|e| io_he(&e))?;
            let r = make_zip(&src, &dst);
            if r.is_err() {
                let _ = fs::remove_file(&dst);
            }
            Ok((dst, json!({"entries": r?})))
        }
        "unzip" => {
            let dst = unique_path(&o.dst);
            app.touch(&[dst.clone()]);
            let r = unzip(&o.src, &dst);
            if r.is_err() {
                let _ = fs::remove_dir_all(&dst);
            }
            Ok((dst, json!({"entries": r?})))
        }
        "backup" => {
            let n = o.data["name"].as_str();
            let r = if o.data["encrypted"] == true { crate::backup::run(app, &o.src, &o.dst, n) } else { backup(app, &o.src, &o.dst, n) };
            Ok((o.dst.clone(), r?))
        }
        "tag" => {
            let old: Option<String> = app.db.with(|c| c.query_row("SELECT tags FROM files WHERE path=?1", [&o.src], |r| r.get(0)).optional())?;
            let old = old.ok_or("הקובץ עדיין אינו באינדקס")?;
            let mut t: Vec<String> = old.split(' ').filter(|s| !s.is_empty()).map(String::from).collect();
            for x in o.data["tags"].as_array().into_iter().flatten().filter_map(|x| x.as_str()) {
                let x = x.trim().trim_start_matches('#').replace(' ', "_");
                if !x.is_empty() && !t.contains(&x) {
                    t.push(x);
                }
            }
            set_tags(app, &o.src, &t.join(" "))?;
            Ok((String::new(), json!({"old": old})))
        }
        "assign" => {
            let id = id_of(app, &o.dst, &o.data)?;
            let old = app.db.row("SELECT project_id,project_src,project_conf,project_reason FROM files WHERE path=?1", [&o.src])?.unwrap_or_default();
            projects::assign(app, &o.src, Some(id), "manual", 1.0, if o.reason.is_empty() { "שויך ידנית" } else { &o.reason })?;
            Ok((o.dst.clone(), old))
        }
        "create_project" => {
            let id = projects::save(app, None, &o.data)?;
            Ok((o.data["name"].as_str().unwrap_or("").into(), json!({"id": id})))
        }
        "create_automation" => {
            let id = crate::automations::save(app, None, &o.data)?;
            Ok((o.data["name"].as_str().unwrap_or("").into(), json!({"id": id})))
        }
        "create_tool" => {
            let id = crate::flow::save_tool(app, None, &o.data)?;
            Ok((o.data["name"].as_str().unwrap_or("").into(), json!({"id": id})))
        }
        x => Err(format!("פעולה לא מוכרת: {x}")),
    }
}

pub fn set_tags(app: &App, path: &str, tags: &str) -> R<()> {
    app.db.exec("UPDATE files SET tags=?1 WHERE path=?2", params![tags, path])?;
    if let Some(id) = app.db.with(|c| c.query_row("SELECT id FROM files WHERE path=?1", [path], |r| r.get::<_, i64>(0)).optional())? {
        scan::content_one(app, id)?;
    }
    Ok(())
}

fn make_zip(src: &[String], dst: &str) -> R<usize> {
    let mut z = zip::ZipWriter::new(fs::File::create(dst).map_err(|e| io_he(&e))?);
    let mut n = 0;
    let mut used = std::collections::HashSet::new();
    for s in src {
        let base = parent_of(s);
        let mut st = vec![s.clone()];
        while let Some(p) = st.pop() {
            let md = fs::symlink_metadata(&p).map_err(|e| format!("{}: {}", name_of(&p), io_he(&e)))?;
            if md.file_type().is_symlink() || same_path(&p, dst) {
                continue;
            }
            if md.is_dir() {
                for e in fs::read_dir(&p).map_err(|e| io_he(&e))?.flatten() {
                    st.push(e.path().to_string_lossy().to_string());
                }
                continue;
            }
            let mut rel = p[dir_prefix(&base).len()..].replace('\\', "/");
            let orig = rel.clone();
            let mut i = 2;
            while !used.insert(rel.to_lowercase()) {
                rel = format!("{} ({i}).{}", stem_of(&orig), ext_of(&orig));
                i += 1;
            }
            let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(md.len() > u32::MAX as u64);
            z.start_file(rel, opt).es()?;
            std::io::copy(&mut fs::File::open(&p).map_err(|e| format!("{}: {}", name_of(&p), io_he(&e)))?, &mut z).map_err(|e| io_he(&e))?;
            n += 1;
        }
    }
    z.finish().es()?;
    Ok(n)
}

fn unzip(src: &str, dst: &str) -> R<usize> {
    let mut z = zip::ZipArchive::new(fs::File::open(src).map_err(|e| io_he(&e))?).map_err(|_| "ארכיון פגום או מוגן בסיסמה".to_string())?;
    let mut total = 0u64;
    let mut n = 0;
    fs::create_dir_all(dst).map_err(|e| io_he(&e))?;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|_| "ארכיון פגום או מוגן בסיסמה".to_string())?;
        // enclosed_name חוסם נתיבים שיוצאים מהתיקייה
        let Some(rel) = f.enclosed_name() else { return Err("הארכיון מכיל נתיבים חשודים ולכן לא חולץ".into()) };
        let p = Path::new(dst).join(rel);
        if f.is_dir() {
            fs::create_dir_all(&p).map_err(|e| io_he(&e))?;
            continue;
        }
        if let Some(d) = p.parent() {
            fs::create_dir_all(d).map_err(|e| io_he(&e))?;
        }
        let mut w = fs::File::create(&p).map_err(|e| io_he(&e))?;
        total += std::io::copy(&mut std::io::Read::take(&mut f, (50u64 << 30).saturating_sub(total)), &mut w).map_err(|_| "החילוץ נכשל".to_string())?;
        if total >= 50 << 30 {
            return Err("תוכן הארכיון גדול מדי".into());
        }
        n += 1;
    }
    Ok(n)
}

/// המרת תמונה לפורמט אחר ושינוי גודל. המקור אינו משתנה.
fn convert(src: &str, dst: &str, d: &Value) -> R<Value> {
    let side = d["side"].as_u64().or_else(|| d["side"].as_str().and_then(|s| s.parse().ok())).unwrap_or(0) as u32;
    let q = d["quality"].as_u64().or_else(|| d["quality"].as_str().and_then(|s| s.parse().ok())).unwrap_or(88).clamp(20, 100) as u8;
    let ext = ext_of(dst);
    if ext == "pdf" {
        return crate::pdf::run(src, dst, &json!({"action": "images"}));
    }
    let mut img = crate::extract::open_upright(src)?;
    if side > 0 && img.width().max(img.height()) > side {
        img = img.resize(side, side, image::imageops::FilterType::Lanczos3);
    }
    let bad = |_| "ההמרה נכשלה".to_string();
    match ext.as_str() {
        "jpg" | "jpeg" => {
            let f = std::io::BufWriter::new(fs::File::create(dst).map_err(|e| io_he(&e))?);
            image::codecs::jpeg::JpegEncoder::new_with_quality(f, q).encode_image(&crate::extract::on_white(&img)).map_err(bad)?;
        }
        "png" | "webp" | "gif" => image::DynamicImage::ImageRgba8(img.to_rgba8()).save(dst).map_err(bad)?,
        "bmp" => crate::extract::on_white(&img).save(dst).map_err(bad)?,
        _ => return Err("אפשר להמיר ל-JPG, PNG, WebP, GIF, BMP או PDF".into()),
    }
    Ok(json!({"width": img.width(), "height": img.height()}))
}

/// גיבוי מצטבר: מעתיק רק מה שהשתנה, ושומר גרסה קודמת של כל קובץ שהוחלף.
pub fn backup(app: &App, src: &str, dst: &str, name: Option<&str>) -> R<Value> {
    let nm = name.map(String::from).unwrap_or_else(|| name_of(src));
    let target = if Path::new(src).is_dir() { join(dst, &safe_name(&name_of(src))) } else { dst.to_string() };
    let stamp = local(now()).format("%Y-%m-%d_%H-%M").to_string();
    let (mut n, mut bytes, mut kept, mut errs, mut all) = (0i64, 0i64, 0i64, vec![], 0i64);
    let base = if Path::new(src).is_dir() { src.to_string() } else { parent_of(src) };
    let r = (|| -> R<()> {
        fs::create_dir_all(&target).map_err(|e| format!("יעד הגיבוי אינו זמין: {}", io_he(&e)))?;
        let mut st = vec![src.to_string()];
        while let Some(p) = st.pop() {
            let md = match fs::symlink_metadata(&p) {
                Ok(m) => m,
                Err(e) => {
                    errs.push(format!("{}: {}", name_of(&p), io_he(&e)));
                    continue;
                }
            };
            if md.file_type().is_symlink() || (md.is_dir() && scan::skip_dir(app, &p, &name_of(&p))) {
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
            let rel = &p[dir_prefix(&base).len()..];
            let to = join(&target, rel);
            if let Ok(t) = fs::metadata(&to) {
                if t.len() == md.len() && (mtime_of(&t) - mtime_of(&md)).abs() <= 2 {
                    continue;
                }
                let old = join(&target, &format!(".versions/{stamp}/{rel}"));
                let _ = fs::create_dir_all(parent_of(&old));
                if let Err(e) = fs::rename(&to, &old) {
                    errs.push(format!("{}: {}", name_of(&p), io_he(&e)));
                    continue;
                }
                kept += 1;
            }
            let _ = fs::create_dir_all(parent_of(&to));
            match copy_tree(Path::new(&p), Path::new(&to)) {
                Ok(()) => {
                    n += 1;
                    bytes += md.len() as i64;
                }
                Err(e) => errs.push(format!("{}: {}", name_of(&p), io_he(&e))),
            }
        }
        Ok(())
    })();
    let (st, msg) = match &r {
        Err(e) => ("failed", e.clone()),
        Ok(()) if !errs.is_empty() => ("partial", format!("{} קבצים לא גובו: {}", errs.len(), errs.iter().take(3).cloned().collect::<Vec<_>>().join("; "))),
        Ok(()) => ("ok", format!("{n} קבצים הועתקו, {} ללא שינוי", all - n)),
    };
    app.db.exec("INSERT INTO backups(name,source,dest,created,last_run,status,files,bytes,message) VALUES(?1,?2,?3,?4,?4,?5,?6,?7,?8) ON CONFLICT(source,dest) DO UPDATE SET last_run=excluded.last_run,status=excluded.status,files=excluded.files,bytes=excluded.bytes,message=excluded.message", params![nm, src, dst, now(), st, all, bytes, msg])?;
    r?;
    Ok(json!({"copied": n, "bytes": bytes, "kept_versions": kept, "total": all, "errors": errs.len(), "message": msg}))
}

fn undo_one(app: &Arc<App>, o: &Value) -> R<Vec<String>> {
    let s = |k: &str| o[k].as_str().unwrap_or("").to_string();
    let (src, dst, id, batch) = (s("src"), s("dst"), o["id"].as_i64().unwrap_or(0), o["batch_id"].as_i64().unwrap_or(0));
    let data = &o["data"];
    let back = |a: &str, b: &str| -> R<()> {
        if fs::symlink_metadata(a).is_err() {
            return Err("הקובץ כבר אינו במקום שאליו הועבר".into());
        }
        if fs::symlink_metadata(b).is_ok() && !same_path(a, b) {
            return Err("במיקום המקורי קיים כעת קובץ אחר".into());
        }
        app.touch(&[a.to_string(), b.to_string()]);
        mv(a, b)
    };
    match s("kind").as_str() {
        "move" | "rename" => {
            back(&dst, &src)?;
            index_move(app, &dst, &src);
            // מסיר תיקיות ריקות שנוצרו עבור ההעברה
            let mut d = parent_of(&dst);
            while !is_within(&src, &d) && protected(app, &d).is_none() && fs::remove_dir(&d).is_ok() {
                d = parent_of(&d);
            }
            Ok(vec![src, dst])
        }
        "trash" => {
            back(&dst, &src)?;
            let _ = fs::remove_dir(parent_of(&dst));
            scan::index_paths(app, &[src.clone()])?;
            if data["size"].is_i64() {
                app.db.exec("UPDATE files SET project_id=?1,project_src=?2,project_conf=?3,project_reason=?4,caption=?5 WHERE path=?6", params![data["project_id"].as_i64(), data["project_src"].as_str(), data["project_conf"].as_f64(), data["project_reason"].as_str(), data["caption"].as_str(), src])?;
                if let Some(t) = data["tags"].as_str().filter(|t| !t.is_empty()) {
                    set_tags(app, &src, t)?;
                }
            }
            Ok(vec![src])
        }
        "append" => {
            let (was, added) = (data["was"].as_u64().unwrap_or(0), data["added"].as_u64().unwrap_or(0));
            if fs::metadata(&dst).map(|m| m.len()).map_err(|e| io_he(&e))? != was + added {
                return Err("הקובץ השתנה מאז, ולכן השורות לא הוסרו".into());
            }
            app.touch(&[dst.clone()]);
            if was == 0 {
                to_vault(app, batch, id, &dst)?;
            } else {
                fs::File::options().write(true).open(&dst).and_then(|f| f.set_len(was)).map_err(|e| io_he(&e))?;
            }
            Ok(vec![dst])
        }
        "restore" => {
            app.touch(&[dst.clone()]);
            // קודם מפנים את הקובץ המשוחזר, ואז מחזירים את זה שהוחלף
            if fs::symlink_metadata(&dst).is_ok() {
                mv(&dst, &join(&vault_dir(app, &dst), &format!("{batch}/{id}-undone/{}", name_of(&dst))))?;
            }
            if let Some(v) = data["replaced"].as_str() {
                mv(v, &dst)?;
            }
            Ok(vec![dst])
        }
        "copy" | "write" | "zip" | "unzip" | "pdf" | "convert" => {
            if fs::symlink_metadata(&dst).is_ok() {
                app.touch(&[dst.clone()]);
                to_vault(app, batch, id, &dst)?;
            }
            Ok(vec![dst])
        }
        "mkdir" => {
            if data["existed"] != true && Path::new(&dst).is_dir() {
                fs::remove_dir(&dst).map_err(|_| "התיקייה אינה ריקה ולכן נשארה".to_string())?;
            }
            Ok(vec![])
        }
        "tag" => set_tags(app, &src, data["old"].as_str().unwrap_or("")).map(|_| vec![]),
        "assign" => {
            app.db.exec("UPDATE files SET project_id=?1,project_src=?2,project_conf=?3,project_reason=?4 WHERE path=?5", params![data["project_id"].as_i64(), data["project_src"].as_str(), data["project_conf"].as_f64(), data["project_reason"].as_str(), src])?;
            Ok(vec![])
        }
        "create_project" => projects::delete(app, data["id"].as_i64().unwrap_or(0)).map(|_| vec![]),
        "create_automation" => app.db.exec("DELETE FROM automations WHERE id=?1", [data["id"].as_i64()]).map(|_| vec![]),
        "create_tool" => app.db.exec("DELETE FROM tools WHERE id=?1", [data["id"].as_i64()]).map(|_| vec![]),
        _ => Err("לא ניתן לבטל פעולה זו".into()),
    }
}

/// ביטול קבוצת פעולות, מהאחרונה לראשונה. אפשר לבטל גם פעולה בודדת.
pub fn undo(app: &Arc<App>, batch: i64, only: Option<i64>) -> R<Value> {
    let _g = app.op_lock.lock().unwrap_or_else(|e| e.into_inner());
    let ops = app.db.rows("SELECT * FROM operations WHERE batch_id=?1 AND status='done' AND (?2 IS NULL OR id=?2) ORDER BY id DESC", params![batch, only])?;
    if ops.is_empty() {
        return Err("אין פעולות שניתן לבטל".into());
    }
    let (mut ok, mut errors, mut touched) = (0, vec![], vec![]);
    for o in &ops {
        match undo_one(app, o) {
            Ok(t) => {
                ok += 1;
                touched.extend(t);
                app.db.exec("UPDATE operations SET status='undone' WHERE id=?1", [o["id"].as_i64()])?;
            }
            Err(e) => errors.push(format!("{}: {e}", name_of(o["src"].as_str().filter(|s| !s.is_empty()).unwrap_or(o["dst"].as_str().unwrap_or(""))))),
        }
    }
    let left: i64 = app.db.one("SELECT count(*) FROM operations WHERE batch_id=?1 AND status='done'", [batch])?;
    app.db.exec("UPDATE batches SET undone=?1 WHERE id=?2", params![if left == 0 { 2 } else { 1 }, batch])?;
    after(app, touched);
    Ok(json!({"ok": ok, "errors": errors}))
}

/// תוכן סל השחזור.
pub fn vault(app: &App) -> R<Value> {
    let mut v = app.db.rows("SELECT o.id,o.batch_id,o.src,o.dst,o.ts,o.data,b.title FROM operations o JOIN batches b ON b.id=o.batch_id WHERE o.kind='trash' AND o.status='done' ORDER BY o.id DESC LIMIT 2000", [])?;
    v.retain(|o| fs::symlink_metadata(o["dst"].as_str().unwrap_or("")).is_ok());
    let mut total = 0;
    for o in v.iter_mut() {
        let p = o["dst"].as_str().unwrap_or("").to_string();
        let s = o["data"]["size"].as_i64().unwrap_or_else(|| fs::metadata(&p).map(|m| m.len() as i64).unwrap_or(0));
        o["size"] = s.into();
        o["name"] = name_of(&p).into();
        o.as_object_mut().unwrap().remove("data");
        total += s;
    }
    Ok(json!({"items": v, "bytes": total}))
}

/// מחיקה סופית מהסל – רק לפי בקשה מפורשת של המשתמש בממשק.
pub fn purge(app: &App, ids: Option<Vec<i64>>) -> R<i64> {
    let mut n = 0;
    for o in vault(app)?["items"].as_array().cloned().unwrap_or_default() {
        let id = o["id"].as_i64().unwrap_or(0);
        if ids.as_ref().is_some_and(|l| !l.contains(&id)) {
            continue;
        }
        let p = o["dst"].as_str().unwrap_or("");
        // הגנה: מוחקים רק מתוך סל השחזור
        if !is_within(p, &vault_dir(app, o["src"].as_str().unwrap_or(""))) && !is_within(p, &app.data.join("vault").to_string_lossy()) {
            continue;
        }
        let r = if Path::new(p).is_dir() { fs::remove_dir_all(p) } else { fs::remove_file(p) };
        if r.is_ok() {
            let _ = fs::remove_dir(parent_of(p));
            app.db.exec("UPDATE operations SET status='purged' WHERE id=?1", [id])?;
            n += 1;
        }
    }
    app.emit("ops", json!({}));
    Ok(n)
}
