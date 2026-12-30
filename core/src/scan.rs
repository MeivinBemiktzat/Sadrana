//! סריקה, אינדוקס, מעקב שינויים וחילוץ תוכן ברקע.
use crate::{extract, kinds::*, text, util::*, App};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;

pub enum Job {
    Root(i64),
    All,
    Paths(Vec<String>),
    Content,
    Stop,
}

/// תיקיות שלא נסרקות: תיקיות מערכת, מטמונים ותלויות קוד.
const SKIP_DIRS: &[&str] = &[
    "node_modules", ".git", ".svn", ".hg", "__pycache__", ".venv", "venv", ".cache", ".gradle", ".idea", ".vs", "target", "bower_components", ".next", ".nuget",
    "$recycle.bin", "system volume information", "windows", "program files", "program files (x86)", "programdata", "appdata", "$windows.~bt", "$windows.~ws", "windows.old", "recovery", "perflogs", "msocache",
    ".sadrana-vault", ".trash", ".trashes", ".spotlight-v100", ".fseventsd", ".documentrevisions-v100", ".temporaryitems", "lost+found", ".thumbnails",
];
/// תיקיות מערכת שמזוהות לפי המיקום המלא.
#[cfg(target_os = "macos")]
const SKIP_PATHS: &[&str] = &["/System", "/Library", "/Applications", "/private", "/usr", "/bin", "/sbin", "/dev", "/cores", "/opt", "/Volumes"];
#[cfg(target_os = "linux")]
const SKIP_PATHS: &[&str] = &["/proc", "/sys", "/dev", "/run", "/usr", "/bin", "/sbin", "/lib", "/lib64", "/boot", "/etc", "/var", "/snap", "/tmp", "/opt"];
#[cfg(target_os = "android")]
const SKIP_PATHS: &[&str] = &["/system", "/vendor", "/product", "/apex", "/data", "/proc", "/sys", "/dev"];
#[cfg(not(windows))]
fn skip_path(path: &str) -> bool {
    // תיקייה שנבחרה במפורש, כמו כונן תחת run או Volumes, אינה נחסמת בגלל התיקייה שמעליה
    SKIP_PATHS.contains(&path) || dirs::home_dir().is_some_and(|h| ["Library", ".config", ".local", ".var", ".npm", ".cargo", ".rustup", ".mozilla", ".ssh", ".gnupg"].iter().any(|x| path == format!("{}/{x}", h.display()))) || cfg!(target_os = "android") && path.ends_with("/Android") && path.matches('/').count() <= 4
}
#[cfg(windows)]
fn skip_path(_: &str) -> bool {
    false
}

pub fn skip_dir(app: &App, path: &str, name: &str) -> bool {
    let n = name.to_lowercase();
    SKIP_DIRS.contains(&n.as_str()) || skip_path(path) || is_within(path, &app.data.to_string_lossy()) || app.setting_list("exclude").iter().any(|e| is_within(path, e))
}

/// האם נתיב נמצא כולו מחוץ לתיקיות המוחרגות.
pub fn indexable(app: &App, root: &str, path: &str) -> bool {
    let mut p = parent_of(path);
    while is_within(&p, root) && !same_path(&p, root) {
        if skip_dir(app, &p, &name_of(&p)) {
            return false;
        }
        p = parent_of(&p);
    }
    let n = name_of(path);
    !is_temp(&n) && !is_system_file(&n)
}

pub fn root_of(app: &App, path: &str) -> Option<String> {
    let mut v: Vec<String> = app.db.with(|c| c.prepare("SELECT path FROM roots")?.query_map([], |r| r.get(0))?.collect()).unwrap_or_default();
    v.retain(|r| is_within(path, r));
    v.into_iter().max_by_key(|r| r.len())
}

fn set_status(app: &App, f: impl FnOnce(&mut crate::IndexStatus)) {
    let mut s = app.index.lock().unwrap();
    f(&mut s);
    let v = serde_json::to_value(&*s).unwrap_or_default();
    drop(s);
    app.emit("index", v);
}

struct Entry {
    path: String,
    name: String,
    dir: String,
    size: i64,
    mtime: i64,
    ctime: i64,
}

#[cfg(windows)]
fn is_reparse(md: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    // קישורים סימבוליים וצמתים; קובצי ענן (OneDrive) אינם קישורים ולכן נבדק התג שם
    md.file_type().is_symlink() || (md.is_dir() && md.file_attributes() & 0x400 != 0 && md.file_attributes() & 0x440000 == 0)
}
#[cfg(not(windows))]
fn is_reparse(md: &std::fs::Metadata) -> bool {
    md.file_type().is_symlink()
}

/// קובץ ענן שטרם הורד – קריאת תוכנו תגרום להורדה, ולכן מאונדקס לפי שם בלבד.
#[cfg(windows)]
fn cloud_only(path: &str) -> bool {
    use std::os::windows::fs::MetadataExt;
    std::fs::symlink_metadata(path).map(|m| m.file_attributes() & (0x400000 | 0x40000 | 0x1000) != 0).unwrap_or(false)
}
#[cfg(not(windows))]
fn cloud_only(_: &str) -> bool {
    false
}

fn upsert(c: &Connection, e: &Entry, scan: i64, log: bool) -> rusqlite::Result<Option<(i64, &'static str)>> {
    let old: Option<(i64, i64, i64)> = c.prepare_cached("SELECT id,size,mtime FROM files WHERE path=?1")?.query_row([&e.path], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
    match old {
        Some((id, s, m)) if s == e.size && m == e.mtime => {
            c.prepare_cached("UPDATE files SET scan_id=?1 WHERE id=?2")?.execute([scan, id])?;
            Ok(None)
        }
        Some((id, ..)) => {
            c.prepare_cached("UPDATE files SET size=?1,mtime=?2,scan_id=?3,content_state=0,hash=NULL,phash=NULL WHERE id=?4")?.execute([e.size, e.mtime, scan, id])?;
            if log {
                change(c, "modified", &e.path, None, id, e.size)?;
            }
            Ok(Some((id, "changed")))
        }
        None => {
            let ext = ext_of(&e.name);
            // בסריקה הראשונה הקבצים אינם חדשים: מועד ההוספה הוא מועד היצירה שלהם
            c.prepare_cached("INSERT INTO files(path,name,ext,dir,size,mtime,ctime,kind,first_seen,scan_id) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)")?
                .execute(params![e.path, e.name, ext, e.dir, e.size, e.mtime, e.ctime, kind_of(&ext), if log { now() } else { e.ctime.clamp(0, now()) }, scan])?;
            let id = c.last_insert_rowid();
            c.prepare_cached("INSERT INTO fts(rowid,name,path,body,tags,stems) VALUES(?1,?2,?3,'','',?4)")?.execute(params![id, e.name, e.dir, text::stem_column(&e.name, &e.dir, "")])?;
            if log {
                change(c, "new", &e.path, None, id, e.size)?;
            }
            Ok(Some((id, "new")))
        }
    }
}

pub fn change(c: &Connection, kind: &str, path: &str, old: Option<&str>, id: i64, size: i64) -> rusqlite::Result<()> {
    c.prepare_cached("INSERT INTO changes(ts,kind,path,old_path,file_id,size) VALUES(?1,?2,?3,?4,?5,?6)")?.execute(params![now(), kind, path, old, id, size])?;
    Ok(())
}

pub fn delete_rows(c: &Connection, ids: &[i64]) -> rusqlite::Result<()> {
    for id in ids {
        for s in ["DELETE FROM fts WHERE rowid=?1", "DELETE FROM embeds WHERE file_id=?1", "DELETE FROM extra WHERE file_id=?1", "DELETE FROM sensitive WHERE file_id=?1", "DELETE FROM edges WHERE a=?1", "DELETE FROM edges WHERE b=?1", "DELETE FROM files WHERE id=?1"] {
            c.prepare_cached(s)?.execute([id])?;
        }
    }
    Ok(())
}

/// מעדכן נתיב של קובץ מאונדקס בלי לאבד שיוך, תגיות והיסטוריה.
pub fn repath(c: &Connection, id: i64, new: &str, log: bool) -> rusqlite::Result<()> {
    let (old, size): (String, i64) = c.query_row("SELECT path,size FROM files WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let dup: Option<i64> = c.query_row("SELECT id FROM files WHERE path=?1 AND id<>?2", params![new, id], |r| r.get(0)).optional()?;
    if let Some(d) = dup {
        delete_rows(c, &[d])?;
    }
    let (name, dir) = (name_of(new), parent_of(new));
    let ext = ext_of(&name);
    c.execute("UPDATE files SET path=?1,name=?2,dir=?3,ext=?4,kind=?5 WHERE id=?6", params![new, name, dir, ext, kind_of(&ext), id])?;
    let body: String = c.query_row("SELECT body FROM fts WHERE rowid=?1", [id], |r| r.get(0)).optional()?.unwrap_or_default();
    c.execute("UPDATE fts SET name=?1,path=?2,stems=?3 WHERE rowid=?4", params![name, dir, text::stem_column(&name, &dir, &body), id])?;
    if log {
        change(c, "moved", new, Some(&old), id, size)?;
    }
    Ok(())
}

fn flush(app: &App, buf: &mut Vec<Entry>, scan: i64, log: bool, fresh: &mut Vec<(i64, &'static str, String)>) -> R<()> {
    if buf.is_empty() {
        return Ok(());
    }
    app.db.tx(|c| {
        for e in buf.iter() {
            if let Some((id, k)) = upsert(c, e, scan, log)? {
                if log {
                    fresh.push((id, k, e.path.clone()));
                }
            }
        }
        Ok(())
    })?;
    buf.clear();
    Ok(())
}

pub fn scan_root(app: &Arc<App>, id: i64) -> R<()> {
    let Some(root) = app.db.row("SELECT path,last_scan FROM roots WHERE id=?1", [id])? else { return Ok(()) };
    let path = root["path"].as_str().unwrap_or("").to_string();
    let baseline = root["last_scan"].is_null();
    let scan = app.next_id();
    if std::fs::read_dir(&path).is_err() {
        // כונן מנותק: לא מוחקים את האינדקס, רק מסמנים
        app.db.exec("UPDATE roots SET error='התיקייה אינה זמינה כרגע (ייתכן שהכונן מנותק)' WHERE id=?1", [id])?;
        return Ok(());
    }
    set_status(app, |s| {
        s.running = true;
        s.phase = "scan".into();
        s.current = path.clone();
        s.found = 0;
    });
    let mut stack = vec![path.clone()];
    let mut buf = vec![];
    let mut fresh = vec![];
    let mut unreadable: Vec<String> = vec![];
    let mut n = 0i64;
    while let Some(d) = stack.pop() {
        if app.stopping.load(Relaxed) {
            return Ok(());
        }
        let Ok(rd) = std::fs::read_dir(&d) else {
            unreadable.push(d);
            continue;
        };
        for e in rd.flatten() {
            let Ok(md) = e.metadata() else { continue };
            if is_reparse(&md) {
                continue;
            }
            let p = e.path().to_string_lossy().to_string();
            let name = e.file_name().to_string_lossy().to_string();
            if md.is_dir() {
                if !skip_dir(app, &p, &name) {
                    stack.push(p);
                }
            } else if md.is_file() && !is_temp(&name) && !is_system_file(&name) {
                buf.push(Entry { path: p, name, dir: d.clone(), size: md.len() as i64, mtime: mtime_of(&md), ctime: ctime_of(&md) });
                n += 1;
                if buf.len() >= 500 {
                    flush(app, &mut buf, scan, !baseline, &mut fresh)?;
                    set_status(app, |s| {
                        s.found = n;
                        s.current = d.clone();
                    });
                }
            }
        }
    }
    flush(app, &mut buf, scan, !baseline, &mut fresh)?;
    reconcile(app, &path, scan, &unreadable, &mut fresh)?;
    app.db.exec("UPDATE roots SET last_scan=?1,files=?2,error=NULL WHERE id=?3", params![now(), n, id])?;
    notify_fresh(app, fresh);
    app.emit("files", json!({}));
    Ok(())
}

/// קבצים שלא נמצאו בסריקה: מזהה העברות, והשאר נרשמים כמחוקים.
fn reconcile(app: &App, root: &str, scan: i64, unreadable: &[String], fresh: &mut Vec<(i64, &'static str, String)>) -> R<()> {
    let (lo, hi) = range_of(root);
    let mut gone: Vec<(i64, String, i64, i64, String)> = app.db.with(|c| {
        c.prepare("SELECT id,path,size,mtime,name FROM files WHERE path>=?1 AND path<?2 AND scan_id<>?3")?
            .query_map(params![lo, hi, scan], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
            .collect()
    })?;
    // קובץ עשוי להשתייך לשורש פנימי שסורק בנפרד, או לתיקייה שלא נקראה
    gone.retain(|g| !unreadable.iter().any(|u| is_within(&g.1, u)) && !std::path::Path::new(&g.1).exists());
    handle_gone(app, gone, fresh)
}

fn handle_gone(app: &App, gone: Vec<(i64, String, i64, i64, String)>, fresh: &mut Vec<(i64, &'static str, String)>) -> R<()> {
    if gone.is_empty() {
        return Ok(());
    }
    let mut merged: HashSet<i64> = HashSet::new();
    app.db.tx(|c| {
        for (id, path, size, mtime, name) in &gone {
            let cand = fresh.iter().filter(|f| f.1 == "new" && !merged.contains(&f.0)).find_map(|f| {
                let r: Option<(i64, i64)> = c.query_row("SELECT size,mtime FROM files WHERE id=?1", [f.0], |r| Ok((r.get(0)?, r.get(1)?))).optional().ok()?;
                let same_name = name_of(&f.2) == *name;
                let renamed = parent_of(&f.2) == parent_of(path) && ext_of(&f.2) == ext_of(name);
                r.filter(|x| x.0 == *size && x.1 == *mtime && *size > 0 && (same_name || renamed)).map(|_| (f.0, f.2.clone()))
            });
            if let Some((nid, npath)) = cand {
                merged.insert(nid);
                c.execute("DELETE FROM changes WHERE file_id=?1 AND kind='new'", [nid])?;
                delete_rows(c, &[nid])?;
                repath(c, *id, &npath, true)?;
            } else {
                change(c, "removed", path, None, *id, *size)?;
                delete_rows(c, &[*id])?;
            }
        }
        Ok(())
    })?;
    fresh.retain(|f| !merged.contains(&f.0));
    Ok(())
}

fn notify_fresh(app: &App, fresh: Vec<(i64, &'static str, String)>) {
    if fresh.is_empty() {
        return;
    }
    let mut q = app.file_events.lock().unwrap();
    for (_, k, p) in fresh {
        if !app.recently_touched(&p) {
            q.push((k.to_string(), p));
        }
    }
}

/// עדכון נקודתי של נתיבים (ממעקב השינויים או לאחר פעולה).
pub fn index_paths(app: &Arc<App>, paths: &[String]) -> R<()> {
    let mut fresh = vec![];
    let mut gone = vec![];
    let mut entries = vec![];
    for p in paths {
        let Some(root) = root_of(app, p) else { continue };
        match std::fs::symlink_metadata(p) {
            Ok(md) if is_reparse(&md) => {}
            Ok(md) if md.is_file() => {
                if indexable(app, &root, p) {
                    entries.push(Entry { path: p.clone(), name: name_of(p), dir: parent_of(p), size: md.len() as i64, mtime: mtime_of(&md), ctime: ctime_of(&md) });
                }
            }
            Ok(_) => {
                // תיקייה חדשה או שהועברה: סורק את תוכנה
                if indexable(app, &root, p) && !skip_dir(app, p, &name_of(p)) {
                    let mut st = vec![p.clone()];
                    while let Some(d) = st.pop() {
                        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                            let (Ok(md), n) = (e.metadata(), e.file_name().to_string_lossy().to_string()) else { continue };
                            let q = e.path().to_string_lossy().to_string();
                            if is_reparse(&md) {
                                continue;
                            }
                            if md.is_dir() {
                                if !skip_dir(app, &q, &n) {
                                    st.push(q);
                                }
                            } else if !is_temp(&n) && !is_system_file(&n) {
                                entries.push(Entry { path: q, name: n, dir: d.clone(), size: md.len() as i64, mtime: mtime_of(&md), ctime: ctime_of(&md) });
                            }
                        }
                    }
                }
            }
            Err(_) => {
                let (lo, hi) = range_of(p);
                let v: Vec<(i64, String, i64, i64, String)> = app.db.with(|c| {
                    c.prepare("SELECT id,path,size,mtime,name FROM files WHERE path=?1 OR (path>=?2 AND path<?3)")?
                        .query_map(params![p, lo, hi], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
                        .collect()
                })?;
                gone.extend(v);
            }
        }
    }
    let any = !entries.is_empty() || !gone.is_empty();
    for ch in entries.chunks(500) {
        app.db.tx(|c| {
            for e in ch {
                if let Some((id, k)) = upsert(c, e, 0, true)? {
                    fresh.push((id, k, e.path.clone()));
                }
            }
            Ok(())
        })?;
    }
    gone.sort_by_key(|g| g.0);
    gone.dedup_by_key(|g| g.0);
    handle_gone(app, gone, &mut fresh)?;
    // תוכן הקבצים החדשים זמין לפני שהאוטומציות רצות עליהם
    if fresh.len() <= 200 {
        for f in &fresh {
            let _ = content_one(app, f.0);
        }
    }
    notify_fresh(app, fresh);
    if any {
        app.emit("files", json!({}));
    }
    Ok(())
}

/// חילוץ תוכן לקובץ יחיד ושמירתו באינדקס.
pub fn content_one(app: &App, id: i64) -> R<()> {
    let Some(f) = app.db.row("SELECT path,name,dir,ext,kind,size,caption,tags FROM files WHERE id=?1", [id])? else { return Ok(()) };
    let s = |k: &str| f[k].as_str().unwrap_or("").to_string();
    let path = s("path");
    let r = if cloud_only(&path) { Err("קובץ ענן שלא הורד למחשב".to_string()) } else { extract::extract(&path, &s("ext"), &s("kind"), f["size"].as_i64().unwrap_or(0)) };
    let (x, err) = match r {
        Ok(x) => (x, None),
        Err(e) => (Default::default(), Some(e)),
    };
    let mut x = x;
    // טקסט שזוהה בתמונה או תומלל נשמר כל עוד הקובץ לא השתנה
    if let Some(e) = app.db.row("SELECT e.text FROM extra e JOIN files f ON f.id=e.file_id AND f.mtime=e.mtime WHERE e.file_id=?1", [id])? {
        x.text = format!("{}\n{}", x.text, e["text"].as_str().unwrap_or("")).trim().to_string();
    }
    if app.db.get("sensitive_scan").is_some_and(|v| v == true) && s("kind") != "archive" {
        crate::safe::check_file(app, id, &x.text)?;
    }
    let mut meta = x.meta;
    if !x.tags.is_empty() {
        meta.insert("colors".into(), json!(x.tags));
    }
    let tagcol = format!("{} {} {}", s("tags"), x.tags.join(" "), s("caption"));
    let stems = text::stem_column(&s("name"), &s("dir"), &format!("{tagcol} {}", x.text));
    app.db.tx(|c| {
        c.execute("UPDATE files SET content_state=?1,content_error=?2,meta=?3,phash=?4 WHERE id=?5", params![if err.is_some() { 2 } else { 1 }, err, Value::Object(meta).to_string(), x.phash, id])?;
        c.execute("UPDATE fts SET body=?1,tags=?2,stems=?3 WHERE rowid=?4", params![x.text, tagcol, stems, id])?;
        Ok(())
    })
}

fn content_pass(app: &Arc<App>) -> R<bool> {
    let ids: Vec<i64> = app.db.with(|c| c.prepare_cached("SELECT id FROM files WHERE content_state=0 ORDER BY mtime DESC LIMIT 64")?.query_map([], |r| r.get(0))?.collect())?;
    if ids.is_empty() {
        return Ok(false);
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..2 {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Relaxed);
                if i >= ids.len() || app.stopping.load(Relaxed) {
                    break;
                }
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| content_one(app, ids[i])));
                if !matches!(r, Ok(Ok(()))) {
                    let _ = app.db.exec("UPDATE files SET content_state=2,content_error='לא ניתן לנתח את הקובץ' WHERE id=?1", [ids[i]]);
                }
            });
        }
    });
    Ok(true)
}

pub fn worker(app: Arc<App>, rx: std::sync::mpsc::Receiver<Job>) {
    loop {
        let Ok(mut job) = rx.recv() else { return };
        loop {
            let r = match job {
                Job::Stop => return,
                Job::Root(id) => scan_root(&app, id),
                Job::All => {
                    let ids: Vec<i64> = app.db.with(|c| c.prepare("SELECT id FROM roots")?.query_map([], |r| r.get(0))?.collect()).unwrap_or_default();
                    ids.into_iter().try_for_each(|i| scan_root(&app, i))
                }
                Job::Paths(p) => index_paths(&app, &p),
                Job::Content => Ok(()),
            };
            if let Err(e) = r {
                app.emit("error", json!({"text": format!("הסריקה נתקלה בבעיה: {e}")}));
            }
            // חילוץ תוכן בין משימות; משימה חדשה קודמת לו
            let mut started = false;
            let next = loop {
                if app.stopping.load(Relaxed) {
                    return;
                }
                if let Ok(j) = rx.try_recv() {
                    break Some(j);
                }
                if app.paused.load(Relaxed) {
                    break None;
                }
                match content_pass(&app) {
                    Ok(true) => {
                        started = true;
                        let left: i64 = app.db.one("SELECT count(*) FROM files WHERE content_state=0", []).unwrap_or(0);
                        let total: i64 = app.db.one("SELECT count(*) FROM files", []).unwrap_or(0);
                        set_status(&app, |s| {
                            s.running = true;
                            s.phase = "content".into();
                            s.current = String::new();
                            s.done = total - left;
                            s.total = total;
                        });
                    }
                    _ => break None,
                }
            };
            if let Some(j) = next {
                job = j;
                continue;
            }
            if started {
                app.knowledge_dirty.store(true, Relaxed);
            }
            set_status(&app, |s| {
                s.running = false;
                s.phase = "idle".into();
                s.current = String::new();
            });
            break;
        }
    }
}

/// מעקב שינויים חי על כל התיקיות המאונדקסות.
pub struct Watch {
    _w: notify::RecommendedWatcher,
}

pub fn start_watch(app: &Arc<App>) {
    use notify::{EventKind, RecursiveMode, Watcher};
    let a = Arc::downgrade(app);
    let w = notify::recommended_watcher(move |r: notify::Result<notify::Event>| {
        let Some(app) = a.upgrade() else { return };
        match r {
            Ok(e) => {
                if matches!(e.kind, EventKind::Access(_)) {
                    return;
                }
                if e.need_rescan() {
                    app.enqueue(Job::All);
                    return;
                }
                let mut d = app.dirty.lock().unwrap();
                for p in e.paths {
                    d.insert(p.to_string_lossy().to_string(), std::time::Instant::now());
                }
            }
            Err(_) => app.enqueue(Job::All),
        }
    });
    let Ok(mut w) = w else { return };
    let roots: Vec<String> = app.db.with(|c| c.prepare("SELECT path FROM roots")?.query_map([], |r| r.get(0))?.collect()).unwrap_or_default();
    for r in &roots {
        // שורש שמוכל באחר כבר מכוסה
        if roots.iter().any(|o| o != r && is_within(r, o)) {
            continue;
        }
        let _ = w.watch(std::path::Path::new(r), RecursiveMode::Recursive);
    }
    *app.watch.lock().unwrap() = Some(Watch { _w: w });
}

/// מוציא מהתור נתיבים שנרגעו (סיום הורדה/שמירה) ושולח לאינדוקס.
pub fn drain_dirty(app: &Arc<App>) {
    let mut ready = vec![];
    {
        let mut d = app.dirty.lock().unwrap();
        if d.is_empty() {
            return;
        }
        let mut keep: HashMap<String, std::time::Instant> = HashMap::new();
        for (p, t) in d.drain() {
            if t.elapsed().as_millis() < 2500 {
                keep.insert(p, t);
            } else {
                ready.push(p);
            }
        }
        *d = keep;
    }
    ready.retain(|p| {
        let n = name_of(p);
        // סינון מוקדם של רעש ממערכת ההפעלה
        !is_temp(&n) && !is_system_file(&n) && root_of(app, p).is_some_and(|r| indexable(app, &r, p))
    });
    // קובץ שעדיין ננעל לכתיבה יחזור לתור
    #[cfg(windows)]
    ready.retain(|p| {
        let locked = std::fs::File::open(p).err().is_some_and(|e| matches!(e.raw_os_error(), Some(32) | Some(33)));
        if locked {
            app.dirty.lock().unwrap().insert(p.clone(), std::time::Instant::now());
        }
        !locked
    });
    if !ready.is_empty() {
        app.enqueue(Job::Paths(ready));
    }
}
