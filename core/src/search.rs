//! חיפוש חכם: שפה טבעית, גזעים, נרדפים, תיקון שגיאות ודמיון סמנטי אופציונלי.
use crate::{kinds::*, text, util::*, App};
use rusqlite::types::Value as Sql;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Default, Clone, Deserialize, Serialize, Debug)]
#[serde(default)]
pub struct Query {
    pub text: String,
    pub kinds: Vec<String>,
    pub exts: Vec<String>,
    pub folder: Option<String>,
    pub recursive: Option<bool>,
    pub project_id: Option<i64>,
    pub unassigned: bool,
    pub min_size: Option<i64>,
    pub max_size: Option<i64>,
    /// שינוי אחרון: טווח בשניות Unix
    pub after: Option<i64>,
    pub before: Option<i64>,
    /// נוסף לאינדקס ב-X הימים האחרונים
    pub new_days: Option<i64>,
    pub tag: Option<String>,
    pub sort: Option<String>,
    pub desc: Option<bool>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
    /// לפרש מילים כמו "תמונות מהשבוע" כמסננים
    pub natural: bool,
}

pub const COLS: &str = "f.id,f.path,f.name,f.ext,f.dir,f.size,f.mtime,f.ctime,f.kind,f.first_seen,f.meta,f.caption,f.tags,f.keywords,f.project_id,f.project_src,f.project_conf,f.project_reason,(SELECT name FROM projects p WHERE p.id=f.project_id) AS project";

/// מפרש ביטויים בעברית למסננים, ומחזיר את התיאור של מה שהובן.
pub fn parse_natural(q: &mut Query) -> Vec<String> {
    let mut info = vec![];
    let orig: Vec<String> = q.text.split_whitespace().map(|s| s.trim_matches(|c: char| "?.,!\"״".contains(c)).to_string()).filter(|s| !s.is_empty()).collect();
    let mut keep = vec![];
    let day = 86400;
    let midnight = {
        let l = local(now());
        now() - (l.format("%H").to_string().parse::<i64>().unwrap_or(0) * 3600 + l.format("%M").to_string().parse::<i64>().unwrap_or(0) * 60)
    };
    let bare = |w: &str| -> String { w.trim_start_matches(['ה', 'ב', 'ל', 'מ', 'ש', 'ו']).to_string() };
    let mut i = 0;
    while i < orig.len() {
        let w = orig[i].as_str();
        let next = orig.get(i + 1).map(|s| s.as_str()).unwrap_or("");
        let kind = match w.trim_start_matches(['ה', 'ב', 'ו', 'ל']) {
            "תמונות" | "תמונה" | "צילומים" => Some("image"),
            "מסמכים" | "מסמך" => Some("document"),
            "סרטונים" | "סרטון" | "וידאו" => Some("video"),
            "שירים" | "מוזיקה" => Some("audio"),
            "גיליונות" | "אקסל" | "גיליון" => Some("spreadsheet"),
            "מצגות" | "מצגת" => Some("presentation"),
            "ארכיונים" => Some("archive"),
            _ => None,
        };
        if let (Some(k), true) = (kind, q.kinds.is_empty()) {
            q.kinds = if k == "document" { vec!["document".into(), "spreadsheet".into(), "presentation".into()] } else { vec![k.into()] };
            info.push(format!("סוג: {}", kind_he(k)));
            i += 1;
            continue;
        }
        if ["pdf", "zip", "docx", "xlsx", "mp3", "mp4", "png", "jpg", "psd", "exe"].contains(&w.trim_start_matches('.').to_lowercase().as_str()) && q.exts.is_empty() {
            let e = w.trim_start_matches('.').to_lowercase();
            info.push(format!("סיומת: {e}"));
            q.exts = vec![e];
            i += 1;
            continue;
        }
        let b = bare(w);
        let span = match (b.as_str(), next) {
            ("יום", _) if w == "היום" || w == "מהיום" => Some((midnight, None, 1, "מהיום")),
            ("אתמול", _) => Some((midnight - day, Some(midnight), 1, "מאתמול")),
            ("שבוע", "האחרון") => Some((now() - 7 * day, None, 2, "מהשבוע האחרון")),
            ("חודש", "האחרון") => Some((now() - 30 * day, None, 2, "מהחודש האחרון")),
            ("שנה", "האחרונה") => Some((now() - 365 * day, None, 2, "מהשנה האחרונה")),
            ("שבוע", _) if w == "השבוע" || w == "מהשבוע" => Some((now() - 7 * day, None, 1, "מהשבוע האחרון")),
            ("חודש", _) if w == "החודש" || w == "מהחודש" => Some((now() - 30 * day, None, 1, "מהחודש האחרון")),
            _ => None,
        };
        if let Some((a, bf, n, t)) = span {
            q.after = Some(a);
            q.before = bf;
            info.push(t.into());
            i += n;
            continue;
        }
        if matches!(w, "גדולים" | "גדולות" | "הגדולים" | "כבדים" | "גדול") {
            // "גדולים מ-100 MB"
            let rest = orig[i + 1..].iter().take(3).cloned().collect::<Vec<_>>().join(" ");
            let digits: String = rest.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit() || *c == '.').collect();
            let up = rest.to_uppercase();
            let mul = if up.contains("GB") || rest.contains("גיגה") { 1i64 << 30 } else { 1 << 20 };
            let n: f64 = digits.parse().unwrap_or(0.0);
            q.min_size = Some(if n > 0.0 { (n * mul as f64) as i64 } else { 100 << 20 });
            info.push(format!("גדולים מ־{}", fmt_size(q.min_size.unwrap())));
            q.sort.get_or_insert("size".into());
            i += 1;
            if n > 0.0 {
                while i < orig.len() && (orig[i].chars().any(|c| c.is_ascii_digit()) || matches!(orig[i].to_uppercase().as_str(), "MB" | "GB" | "מ" | "מ-" | "מגה" | "גיגה")) {
                    i += 1;
                }
            }
            continue;
        }
        if !matches!(w, "את" | "כל" | "הקבצים" | "קבצים" | "קובץ" | "הקובץ" | "של" | "לי" | "תמצא" | "מצא" | "חפש" | "תחפש" | "איפה" | "שמרתי" | "עם" | "על" | "שלי" | "הראה" | "תראה" | "אני" | "מחפש" | "רוצה" | "בבקשה" | "שבו" | "בתוך" | "פרויקט" | "הפרויקט") {
            keep.push(orig[i].clone());
        }
        i += 1;
    }
    q.text = keep.join(" ");
    info
}

fn quote(t: &str) -> String {
    format!("\"{}\"", t.replace('"', ""))
}

/// ביטוי FTS למילה: המילה כקידומת, גזעיה ונרדפיה.
fn term_expr(w: &str) -> String {
    let mut v = vec![format!("{}*", quote(w))];
    for s in text::stems(w) {
        v.push(format!("stems:{}", quote(&s)));
    }
    v.push(format!("stems:{}", quote(w)));
    for s in text::synonyms(w).into_iter().take(8) {
        // גם צורת הבסיס של הנרדף, כדי ש-invoice ימצא "חשבוניות"
        if let Some(b) = text::stems(&s).into_iter().min_by_key(|x| x.len()).filter(|x| x.chars().count() >= 4) {
            v.push(format!("stems:{}", quote(&b)));
        }
        v.push(format!("stems:{}", quote(&s)));
    }
    format!("({})", v.join(" OR "))
}

fn filters(app: &App, q: &Query) -> (String, Vec<Sql>) {
    let mut w = vec!["1=1".to_string()];
    let mut p: Vec<Sql> = vec![];
    let list = |p: &mut Vec<Sql>, v: &[String]| -> String {
        v.iter().map(|x| { p.push(x.to_lowercase().trim_start_matches('.').to_string().into()); "?" }).collect::<Vec<_>>().join(",")
    };
    if !q.kinds.is_empty() {
        let l = list(&mut p, &q.kinds);
        w.push(format!("f.kind IN ({l})"));
    }
    if !q.exts.is_empty() {
        let l = list(&mut p, &q.exts);
        w.push(format!("f.ext IN ({l})"));
    }
    if let Some(f) = q.folder.as_ref().filter(|f| !f.trim().is_empty()) {
        let f = resolve_folder(app, f);
        if q.recursive == Some(false) {
            w.push("f.dir=?".into());
            p.push(f.into());
        } else {
            let (lo, hi) = range_of(&f);
            w.push("f.path>=? AND f.path<?".into());
            p.push(lo.into());
            p.push(hi.into());
        }
    }
    for (v, c) in [(q.project_id, "f.project_id=?"), (q.min_size, "f.size>=?"), (q.max_size, "f.size<=?"), (q.after, "f.mtime>=?"), (q.before, "f.mtime<?"), (q.new_days.map(|d| now() - d * 86400), "f.first_seen>=?")] {
        if let Some(v) = v {
            w.push(c.into());
            p.push(v.into());
        }
    }
    if q.unassigned {
        w.push("f.project_id IS NULL".into());
    }
    if let Some(t) = &q.tag {
        w.push("(' '||f.tags||' ') LIKE ?".into());
        p.push(format!("% {} %", t.replace(' ', "_")).into());
    }
    (w.join(" AND "), p)
}

/// מפענח שם תיקייה מוכר ("הורדות") לנתיב מלא, ומתקן אותיות גדולות/קטנות ב-Windows.
pub fn resolve_folder(app: &App, f: &str) -> String {
    let t = f.trim();
    if !is_abs(t) {
        if let Some(p) = app.known_folders().into_iter().find(|k| k.0 == t || k.1 == t || k.1.trim_start_matches("ה") == t.trim_start_matches("ה") || k.0.eq_ignore_ascii_case(t)) {
            return p.2;
        }
        // תיקייה ידועה + תת־תיקייה, למשל "מסמכים/חשבוניות"
        if let Some((a, b)) = t.split_once(['/', '\\']) {
            if let Some(p) = app.known_folders().into_iter().find(|k| k.0.eq_ignore_ascii_case(a) || k.1 == a) {
                return join(&p.2, b);
            }
        }
    }
    let c = clean_path(t);
    if cfg!(windows) {
        // הנתיב כפי שהוא רשום בדיסק
        if let Ok(x) = std::fs::canonicalize(&c) {
            return clean_path(&x.to_string_lossy());
        }
    }
    c
}

pub fn search(app: &App, q0: &Query) -> R<Value> {
    let mut q = q0.clone();
    let info = if q.natural { parse_natural(&mut q) } else { vec![] };
    let limit = q.limit.unwrap_or(100).clamp(1, 5000);
    let offset = q.offset.unwrap_or(0).max(0);
    let (w, p) = filters(app, &q);
    let order = |def: &str| {
        let col = match q.sort.as_deref() {
            Some("name") => "f.name COLLATE NOCASE",
            Some("size") => "f.size",
            Some("mtime") => "f.mtime",
            Some("first_seen") => "f.first_seen",
            Some("kind") => "f.kind",
            _ => return def.to_string(),
        };
        let desc = q.desc.unwrap_or(!matches!(q.sort.as_deref(), Some("name") | Some("kind")));
        format!("{col} {}", if desc { "DESC" } else { "ASC" })
    };
    let toks: Vec<String> = text::tokens(&q.text).into_iter().filter(|t| !text::is_stop(t) || t.chars().any(|c| c.is_ascii_digit())).take(12).collect();
    let toks = if toks.is_empty() { text::tokens(&q.text) } else { toks };
    if toks.is_empty() {
        let mut p2 = p.clone();
        let (total, bytes): (i64, i64) = app.db.with(|c| c.query_row(&format!("SELECT count(*),coalesce(sum(f.size),0) FROM files f WHERE {w}"), rusqlite::params_from_iter(p.iter()), |r| Ok((r.get(0)?, r.get(1)?))))?;
        p2.push(limit.into());
        p2.push(offset.into());
        let rows = app.db.rows(&format!("SELECT {COLS} FROM files f WHERE {w} ORDER BY {} LIMIT ? OFFSET ?", order("f.mtime DESC")), rusqlite::params_from_iter(p2.iter()))?;
        return Ok(json!({"items": rows, "total": total, "bytes": bytes, "understood": info, "text": ""}));
    }
    let run = |expr: String, lim: i64| -> R<Vec<Value>> {
        let mut a: Vec<Sql> = vec![expr.into()];
        a.extend(p.iter().cloned());
        a.push(lim.into());
        // תוצאות עדכניות מקבלות יתרון קטן
        app.db.rows(
            &format!("SELECT {COLS}, bm25(fts,10.0,3.0,1.0,6.0,2.0) - 1.5/(1.0+(strftime('%s','now')-f.mtime)/2592000.0) AS rank, snippet(fts,2,'\u{2}','\u{3}','…',18) AS snippet FROM fts JOIN files f ON f.id=fts.rowid WHERE fts MATCH ? AND {w} ORDER BY {} LIMIT ?", order("rank")),
            rusqlite::params_from_iter(a.iter()),
        )
    };
    let fetch = (offset + limit).max(400);
    let mut rows = run(toks.iter().map(|t| term_expr(t)).collect::<Vec<_>>().join(" AND "), fetch)?;
    let mut mode = "exact";
    let mut corrected: Option<String> = None;
    if rows.is_empty() {
        // תיקון שגיאות הקלדה לפי המילים שקיימות באינדקס
        let fixed: Vec<String> = toks.iter().map(|t| correct(app, t).unwrap_or_else(|| t.clone())).collect();
        if fixed != toks {
            rows = run(fixed.iter().map(|t| term_expr(t)).collect::<Vec<_>>().join(" AND "), fetch)?;
            if !rows.is_empty() {
                corrected = Some(fixed.join(" "));
            }
        }
    }
    if rows.len() < 5 && toks.len() > 1 {
        let have: std::collections::HashSet<i64> = rows.iter().filter_map(|r| r["id"].as_i64()).collect();
        let more = run(toks.iter().map(|t| term_expr(t)).collect::<Vec<_>>().join(" OR "), 60)?;
        if !more.is_empty() && rows.is_empty() {
            mode = "partial";
        }
        rows.extend(more.into_iter().filter(|r| !have.contains(&r["id"].as_i64().unwrap_or(0))).map(|mut r| {
            r["partial"] = true.into();
            r
        }));
    }
    if q.sort.is_none() {
        if let Ok(sem) = crate::ai::semantic(app, &q.text) {
            rows = fuse(app, rows, sem, &w, &p)?;
        }
    }
    let total = rows.len();
    let bytes: i64 = rows.iter().filter_map(|r| r["size"].as_i64()).sum();
    let items: Vec<Value> = rows.into_iter().skip(offset as usize).take(limit as usize).collect();
    Ok(json!({"items": items, "total": total, "bytes": bytes, "understood": info, "text": q.text, "mode": mode, "corrected": corrected}))
}

/// מיזוג דירוג מילולי וסמנטי (Reciprocal Rank Fusion).
fn fuse(app: &App, rows: Vec<Value>, sem: Vec<(i64, f32)>, w: &str, p: &[Sql]) -> R<Vec<Value>> {
    if sem.is_empty() {
        return Ok(rows);
    }
    let mut score: HashMap<i64, f64> = HashMap::new();
    let mut by: HashMap<i64, Value> = HashMap::new();
    for (i, r) in rows.into_iter().enumerate() {
        let id = r["id"].as_i64().unwrap_or(0);
        score.insert(id, 1.0 / (20.0 + i as f64));
        by.insert(id, r);
    }
    for (i, (id, sim)) in sem.into_iter().take(40).enumerate() {
        if !by.contains_key(&id) {
            let mut a: Vec<Sql> = vec![id.into()];
            a.extend(p.iter().cloned());
            if let Some(mut r) = app.db.rows(&format!("SELECT {COLS} FROM files f WHERE f.id=? AND {w}"), rusqlite::params_from_iter(a.iter()))?.pop() {
                r["semantic"] = json!((sim * 100.0).round() / 100.0);
                by.insert(id, r);
            } else {
                continue;
            }
        }
        *score.entry(id).or_default() += 1.0 / (20.0 + i as f64);
    }
    let mut v: Vec<_> = by.into_iter().collect();
    v.sort_by(|a, b| score[&b.0].total_cmp(&score[&a.0]));
    Ok(v.into_iter().map(|x| x.1).collect())
}

fn correct(app: &App, t: &str) -> Option<String> {
    let n = t.chars().count();
    if n < 4 {
        return None;
    }
    if app.db.one::<i64>("SELECT count(*) FROM vocab WHERE term=?1", [t]).unwrap_or(0) > 0 {
        return None;
    }
    let first: String = t.chars().take(1).collect();
    let end = format!("{first}\u{10FFFF}");
    let v: Vec<(String, i64)> = app
        .db
        .with(|c| c.prepare("SELECT term,doc FROM vocab WHERE term>=?1 AND term<?2 AND length(term) BETWEEN ?3 AND ?4")?.query_map(rusqlite::params![first, end, n as i64 - 1, n as i64 + 1], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
        .ok()?;
    let max = if n > 6 { 2 } else { 1 };
    v.into_iter().map(|(w, d)| (text::levenshtein(&w, t), std::cmp::Reverse(d), w)).filter(|x| x.0 <= max).min().map(|x| x.2)
}

/// תוכן תיקייה ישירות מהדיסק, עם העשרה מהאינדקס.
pub fn list_dir(app: &App, path: &str) -> R<Value> {
    if path.is_empty() {
        return Ok(json!({"path": "", "parent": null, "dirs": places(app), "files": []}));
    }
    let path = resolve_folder(app, path);
    let rd = std::fs::read_dir(&path).map_err(|e| io_he(&e))?;
    let known: HashMap<String, Value> = app.db.rows(&format!("SELECT {COLS} FROM files f WHERE f.dir=?1"), [&path])?.into_iter().map(|r| (path_key(r["path"].as_str().unwrap_or("")), r)).collect();
    let (mut dirs, mut files) = (vec![], vec![]);
    for e in rd.flatten() {
        let Ok(md) = std::fs::metadata(e.path()) else { continue };
        let name = e.file_name().to_string_lossy().to_string();
        let p = e.path().to_string_lossy().to_string();
        if is_system_file(&name) || name == ".sadrana-vault" || hidden(&e, &name) {
            continue;
        }
        if md.is_dir() {
            dirs.push(json!({"path": p, "name": name, "mtime": mtime_of(&md), "dir": true}));
        } else {
            let ext = ext_of(&name);
            files.push(known.get(&path_key(&p)).cloned().unwrap_or_else(|| json!({"path": p, "name": name, "ext": ext, "kind": kind_of(&ext), "size": md.len(), "mtime": mtime_of(&md), "dir": path})));
        }
    }
    let key = |v: &Value| v["name"].as_str().unwrap_or("").to_lowercase();
    dirs.sort_by_key(key);
    files.sort_by_key(key);
    let par = parent_of(&path);
    let indexed = crate::scan::root_of(app, &path).is_some();
    // נפח מצטבר של תתי־תיקיות, מתוך האינדקס
    if indexed && dirs.len() < 400 {
        for d in dirs.iter_mut() {
            let (lo, hi) = range_of(d["path"].as_str().unwrap_or(""));
            if let Ok(r) = app.db.with(|c| c.prepare_cached("SELECT count(*),coalesce(sum(size),0) FROM files WHERE path>=?1 AND path<?2")?.query_row([lo, hi], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))) {
                d["files"] = r.0.into();
                d["size"] = r.1.into();
            }
        }
    }
    Ok(json!({"path": path, "parent": if par.is_empty() { Value::Null } else { par.into() }, "dirs": dirs, "files": files, "indexed": indexed}))
}

#[cfg(windows)]
fn hidden(e: &std::fs::DirEntry, _: &str) -> bool {
    use std::os::windows::fs::MetadataExt;
    e.metadata().map(|m| m.file_attributes() & 2 != 0).unwrap_or(false)
}
#[cfg(not(windows))]
fn hidden(_: &std::fs::DirEntry, n: &str) -> bool {
    n.starts_with('.')
}

/// כונן רשת מנותק עלול לעכב את Windows חצי דקה ויותר, ולכן הבדיקה רצה בצד והממשק מקבל את התוצאה האחרונה הידועה.
pub fn places(app: &App) -> Vec<Value> {
    use std::sync::Mutex;
    static LAST: Mutex<Option<Vec<Value>>> = Mutex::new(None);
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let known: Vec<Value> = app.known_folders().into_iter().map(|k| json!({"path": k.2, "name": k.1, "place": k.0, "dir": true})).collect();
    if !BUSY.swap(true, std::sync::atomic::Ordering::SeqCst) {
        let (tx, rx) = std::sync::mpsc::channel();
        let k = known.clone();
        std::thread::spawn(move || {
            let v = scan_places(k);
            *LAST.lock().unwrap() = Some(v);
            BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
            let _ = tx.send(());
        });
        let _ = rx.recv_timeout(std::time::Duration::from_millis(1200));
    }
    LAST.lock().unwrap().clone().unwrap_or(known)
}
fn scan_places(known: Vec<Value>) -> Vec<Value> {
    let mut v: Vec<Value> = known.into_iter().filter(|k| std::path::Path::new(k["path"].as_str().unwrap_or("")).is_dir()).collect();
    v.extend(drives());
    v
}

#[cfg(windows)]
pub fn drives() -> Vec<Value> {
    use windows_sys::Win32::Storage::FileSystem::*;
    let mask = unsafe { GetLogicalDrives() };
    (0..26)
        .filter(|i| mask >> i & 1 == 1)
        .filter_map(|i| {
            let root = format!("{}:\\", (b'A' + i as u8) as char);
            let w = wide(&root);
            let ty = unsafe { GetDriveTypeW(w.as_ptr()) };
            let (mut free, mut total) = (0u64, 0u64);
            if unsafe { GetDiskFreeSpaceExW(w.as_ptr(), std::ptr::null_mut(), &mut total, &mut free) } == 0 {
                return None;
            }
            let mut label = [0u16; 261];
            unsafe { GetVolumeInformationW(w.as_ptr(), label.as_mut_ptr(), 261, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), 0) };
            let l = String::from_utf16_lossy(&label[..label.iter().position(|c| *c == 0).unwrap_or(0)]);
            let d = match ty { 2 => "כונן נייד", 4 => "כונן רשת", 5 => "כונן תקליטורים", _ => "כונן מקומי" };
            Some(json!({"path": root, "name": format!("{} ({}:)", if l.is_empty() { d.to_string() } else { l }, (b'A' + i as u8) as char), "place": if ty == 2 { "usb" } else { "drive" }, "dir": true, "total": total, "free": free}))
        })
        .collect()
}
#[cfg(not(windows))]
pub fn drives() -> Vec<Value> {
    crate::platform::volumes().into_iter().map(|(p, n, usb)| {
        let (free, total) = crate::platform::space(&p).unzip();
        json!({"path": p, "name": n, "place": if usb { "usb" } else { "drive" }, "dir": true, "total": total, "free": free})
    }).collect()
}

pub fn folder_summary(app: &App, path: &str) -> R<Value> {
    let path = resolve_folder(app, path);
    let (lo, hi) = range_of(&path);
    let p = || [lo.clone(), hi.clone()];
    let t = app.db.row("SELECT count(*) files,coalesce(sum(size),0) bytes,max(mtime) last_change,min(mtime) first_change FROM files WHERE path>=?1 AND path<?2", p())?;
    let kinds = app.db.rows("SELECT kind,count(*) files,sum(size) bytes FROM files WHERE path>=?1 AND path<?2 GROUP BY kind ORDER BY bytes DESC", p())?;
    let big = app.db.rows("SELECT path,name,kind,size,mtime FROM files WHERE path>=?1 AND path<?2 ORDER BY size DESC LIMIT 8", p())?;
    let recent = app.db.rows("SELECT path,name,kind,size,mtime FROM files WHERE path>=?1 AND path<?2 ORDER BY mtime DESC LIMIT 8", p())?;
    let kw: Vec<String> = app.db.with(|c| c.prepare("SELECT keywords FROM files WHERE path>=?1 AND path<?2 AND keywords<>'' LIMIT 3000")?.query_map(p(), |r| r.get(0))?.collect())?;
    let mut n: HashMap<&str, usize> = HashMap::new();
    for k in &kw {
        for w in k.split(' ') {
            *n.entry(w).or_default() += 1;
        }
    }
    let mut top: Vec<_> = n.into_iter().filter(|x| x.1 > 1 || kw.len() < 6).collect();
    top.sort_by_key(|x| std::cmp::Reverse(x.1));
    let projects = app.db.rows("SELECT p.id,p.name,count(*) files FROM files f JOIN projects p ON p.id=f.project_id WHERE f.path>=?1 AND f.path<?2 GROUP BY p.id ORDER BY files DESC LIMIT 6", p())?;
    let dup: i64 = app.db.one("SELECT count(*) FROM files f WHERE f.path>=?1 AND f.path<?2 AND f.hash IS NOT NULL AND EXISTS(SELECT 1 FROM files g WHERE g.hash=f.hash AND g.id<>f.id)", p())?;
    Ok(json!({"path": path, "indexed": crate::scan::root_of(app, &path).is_some(), "totals": t, "kinds": kinds, "biggest": big, "recent": recent, "topics": top.into_iter().take(12).map(|x| x.0).collect::<Vec<_>>(), "projects": projects, "duplicates": dup}))
}

/// אותיות הכוננים המחוברים; שליפה מהירה שאינה פונה לכוננים עצמם.
#[cfg(windows)]
pub fn drive_letters() -> Vec<String> {
    let m = unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() };
    (0..26).filter(|i| m >> i & 1 == 1).map(|i| format!("{}:\\", (b'A' + i as u8) as char)).collect()
}
#[cfg(not(windows))]
pub fn drive_letters() -> Vec<String> {
    crate::platform::volumes().into_iter().map(|v| v.0).collect()
}
