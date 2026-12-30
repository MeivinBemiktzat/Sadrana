//! ליבת סדרנא: כל הלוגיקה, ללא תלות בממשק.
pub mod agent;
pub mod ai;
pub mod api;
pub mod automations;
pub mod backup;
pub mod db;
pub mod dups;
pub mod extract;
pub mod flow;
pub mod i18n;
pub mod kinds;
pub mod local;
pub mod media;
pub mod ops;
pub mod pdf;
pub mod platform;
pub mod projects;
pub mod reports;
pub mod safe;
pub mod scan;
pub mod script;
pub mod search;
pub mod secret;
pub mod sheet;
pub mod tasks;
pub mod text;
pub mod update;
pub mod util;

use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering::Relaxed};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use util::*;

#[derive(Clone, Default, Serialize)]
pub struct IndexStatus {
    pub running: bool,
    pub phase: String,
    pub current: String,
    pub found: i64,
    pub done: i64,
    pub total: i64,
}

pub type Ocr = Box<dyn Fn(&[u8]) -> R<String> + Send + Sync>;
type Notifier = Box<dyn Fn(&str, &str) + Send + Sync>;

pub struct Options {
    pub data: PathBuf,
    pub gemini_base: String,
    /// תיקיות מוכרות חלופיות, לבדיקות
    pub folders: Option<Vec<(String, String, String)>>,
    pub update_url: String,
}

pub struct App {
    pub db: db::Db,
    pub data: PathBuf,
    pub gemini_base: String,
    folders: Vec<(String, String, String)>,
    pub index: Mutex<IndexStatus>,
    pub stopping: AtomicBool,
    pub paused: AtomicBool,
    pub knowledge_dirty: AtomicBool,
    pub rewatch: AtomicBool,
    pub running: Mutex<std::collections::HashSet<&'static str>>,
    pub file_events: Mutex<Vec<(String, String)>>,
    pub dirty: Mutex<HashMap<String, Instant>>,
    pub watch: Mutex<Option<scan::Watch>>,
    pub op_lock: Mutex<()>,
    pub auto_lock: Mutex<()>,
    pub sync_lock: Mutex<()>,
    pub models_lock: Mutex<()>,
    pub qcache: Mutex<Vec<(String, Vec<f32>)>>,
    pub busy: Mutex<HashMap<i64, bool>>,
    touched: Mutex<HashMap<String, Instant>>,
    jobs: Mutex<mpsc::Sender<scan::Job>>,
    events: Mutex<(u64, VecDeque<(u64, String, Value)>)>,
    wake: Condvar,
    ids: AtomicI64,
    pub notifier: Mutex<Option<Notifier>>,
    pub update_url: String,
    /// זיהוי טקסט של מערכת ההפעלה: מקבל תמונת JPEG
    pub ocr: Mutex<Option<Ocr>>,
    pub locked: AtomicBool,
    pub unlock: Mutex<()>,
    pub drives: Mutex<Option<Vec<String>>>,
    /// בקשות מהתפריט הימני שממתינות לחלון
    pub inbox: Mutex<Vec<Value>>,
}

impl App {
    pub fn open(o: Options) -> R<Arc<App>> {
        std::fs::create_dir_all(&o.data).map_err(|e| io_he(&e))?;
        secret::set_dir(&o.data);
        let db = db::Db::open(o.data.join("sadrana.db"))?;
        // פעולות שנקטעו בכיבוי פתאומי
        db.exec("UPDATE operations SET status='failed',error='הפעולה נקטעה' WHERE status='running'", [])?;
        db.exec("UPDATE plans SET status='failed' WHERE status='running'", [])?;
        let (tx, rx) = mpsc::channel();
        let app = Arc::new(App {
            db,
            data: o.data,
            gemini_base: o.gemini_base,
            folders: o.folders.unwrap_or_else(system_folders),
            index: Default::default(),
            stopping: false.into(),
            paused: false.into(),
            knowledge_dirty: false.into(),
            rewatch: false.into(),
            running: Default::default(),
            file_events: Default::default(),
            dirty: Default::default(),
            watch: Default::default(),
            op_lock: Default::default(),
            auto_lock: Default::default(),
            sync_lock: Default::default(),
            models_lock: Default::default(),
            qcache: Default::default(),
            busy: Default::default(),
            touched: Default::default(),
            jobs: Mutex::new(tx),
            events: Default::default(),
            wake: Condvar::new(),
            ids: AtomicI64::new(now() * 1000),
            notifier: Default::default(),
            update_url: o.update_url,
            ocr: Default::default(),
            locked: false.into(),
            unlock: Default::default(),
            drives: Default::default(),
            inbox: Default::default(),
        });
        app.locked.store(safe::has_lock(&app), Relaxed);
        let a = app.clone();
        std::thread::Builder::new().name("index".into()).stack_size(8 << 20).spawn(move || scan::worker(a, rx)).es()?;
        Ok(app)
    }

    /// מפעיל את רכיבי הרקע: מעקב שינויים, מתזמן ורענון מודלים.
    pub fn start(self: &Arc<App>) {
        scan::start_watch(self);
        self.enqueue(scan::Job::All);
        let a = self.clone();
        std::thread::spawn(move || {
            let mut n = 0u64;
            while !a.stopping.load(Relaxed) {
                std::thread::sleep(Duration::from_secs(1));
                if a.rewatch.swap(false, Relaxed) {
                    scan::start_watch(&a);
                }
                scan::drain_dirty(&a);
                if n % 3 == 2 {
                    automations::tick(&a);
                }
                let idle = !a.index.lock().unwrap().running;
                if n % 10 == 5 {
                    tasks::tick(&a);
                }
                if n % 30 == 11 {
                    local::tick(&a);
                }
                if n % 600 == 45 {
                    let _ = reports::snapshot(&a);
                }
                if idle && n % 5 == 0 && a.knowledge_dirty.swap(false, Relaxed) {
                    // דוחים בנייה מחדש יקרה אם נבנתה לאחרונה
                    let last = a.db.get("knowledge_built").and_then(|v| v.as_i64()).unwrap_or(0);
                    let files: i64 = a.db.one("SELECT count(*) FROM files", []).unwrap_or(0);
                    if now() - last > (files / 200).clamp(5, 1800) {
                        if let Err(e) = projects::build_knowledge(&a) {
                            a.emit("error", json!({"text": e}));
                        }
                        let _ = reports::snapshot(&a);
                    } else {
                        a.knowledge_dirty.store(true, Relaxed);
                    }
                }
                if idle && n % 30 == 20 {
                    let _ = ai::embed_pending(&a, 40);
                }
                // סריקה מלאה יומית משלימה שינויים שהמעקב לא קלט
                if n % 86400 == 86399 {
                    a.enqueue(scan::Job::All);
                }
                n += 1;
            }
        });
        let a = self.clone();
        std::thread::spawn(move || loop {
            update::tick(&a);
            if ai::key(&a).is_some() && now() - a.db.get("models_ts").and_then(|v| v.as_i64()).unwrap_or(0) > 12 * 3600 {
                let _ = ai::sync_models(&a, false);
            }
            for _ in 0..600 {
                if a.stopping.load(Relaxed) {
                    return;
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        });
        // זיהוי טקסט ותמלול בתהליכון נפרד, כדי שלא יעכבו את המתזמן
        let a = self.clone();
        std::thread::spawn(move || {
            while !a.stopping.load(Relaxed) {
                std::thread::sleep(Duration::from_secs(15));
                if !a.index.lock().unwrap().running {
                    media::background(&a);
                }
            }
        });
    }

    pub fn stop(&self) {
        self.stopping.store(true, Relaxed);
        self.enqueue(scan::Job::Stop);
        local::stop();
        self.wake.notify_all();
        // ממתין לסיום פעולה על קבצים שכבר החלה
        let _g = self.op_lock.lock();
    }

    pub fn enqueue(&self, j: scan::Job) {
        let _ = self.jobs.lock().unwrap().send(j);
    }
    pub fn next_id(&self) -> i64 {
        self.ids.fetch_add(1, Relaxed)
    }

    pub fn emit(&self, kind: &str, v: Value) {
        let mut e = self.events.lock().unwrap();
        e.0 += 1;
        let id = e.0;
        // עדכוני מצב תכופים מחליפים זה את זה בתור
        if matches!(kind, "index" | "progress" | "files" | "models" | "ops") {
            let name = v["name"].clone();
            e.1.retain(|x| !(x.1 == kind && x.2["name"] == name));
        }
        e.1.push_back((id, kind.into(), v));
        while e.1.len() > 300 {
            e.1.pop_front();
        }
        self.wake.notify_all();
    }
    pub fn progress(&self, name: &str, done: usize, total: usize) {
        self.emit("progress", json!({"name": name, "done": done, "total": total}));
    }

    /// המתנה ארוכה לאירועים חדשים עבור הממשק.
    pub fn poll(&self, since: u64) -> Value {
        let mut e = self.events.lock().unwrap();
        // מופע חדש של התוכנה מתחיל את המונה מחדש
        let since = if since > e.0 { 0 } else { since };
        let end = Instant::now() + Duration::from_secs(20);
        while e.0 <= since && !self.stopping.load(Relaxed) {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            e = self.wake.wait_timeout(e, left).unwrap().0;
        }
        json!({"last": e.0, "events": e.1.iter().filter(|x| x.0 > since).map(|x| json!({"type": x.1, "data": x.2})).collect::<Vec<_>>()})
    }

    pub fn english(&self) -> bool {
        self.db.get("lang").is_some_and(|v| v == "en")
    }
    pub fn notify(&self, title: &str, text: &str) {
        self.emit("notice", json!({"title": title, "text": text}));
        if self.db.get("notifications").is_none_or(|v| v != false) {
            if let Some(n) = self.notifier.lock().unwrap().as_ref() {
                if self.english() {
                    n(&i18n::en(title), &i18n::en(text));
                } else {
                    n(title, text);
                }
            }
        }
    }

    /// סימון נתיבים שסדרנא עצמה שינתה, כדי שלא יפעילו אוטומציות מחדש.
    pub fn touch(&self, p: &[String]) {
        let mut t = self.touched.lock().unwrap();
        t.retain(|_, i| i.elapsed().as_secs() < 60);
        for x in p {
            t.insert(path_key(x), Instant::now());
        }
    }
    pub fn recently_touched(&self, p: &str) -> bool {
        let k = path_key(p);
        self.touched.lock().unwrap().iter().any(|(x, i)| i.elapsed().as_secs() < 60 && is_within(&k, x))
    }

    pub fn cancelled(&self, conv: i64) -> bool {
        self.busy.lock().unwrap().get(&conv) == Some(&true) || self.stopping.load(Relaxed)
    }

    pub fn setting_list(&self, k: &str) -> Vec<String> {
        self.db.get(k).and_then(|v| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())).unwrap_or_default()
    }
    /// (מזהה, שם בעברית, נתיב)
    pub fn known_folders(&self) -> Vec<(String, String, String)> {
        self.folders.clone()
    }

    pub fn add_root(&self, p: &str) -> R<i64> {
        let p = search::resolve_folder(self, p);
        if !std::path::Path::new(&p).is_dir() {
            return Err(format!("התיקייה {p} לא נמצאה"));
        }
        self.db.exec("INSERT OR IGNORE INTO roots(path) VALUES(?1)", [&p])?;
        let id: i64 = self.db.one("SELECT id FROM roots WHERE path=?1", [&p])?;
        self.emit("roots", json!({}));
        self.rewatch.store(true, Relaxed);
        self.enqueue(scan::Job::Root(id));
        Ok(id)
    }
}

fn system_folders() -> Vec<(String, String, String)> {
    // ב-Linux ייתכן שהתיקיות קיימות אך לא הוגדרו במערכת
    let home = |n: &str| dirs::home_dir().map(|h| h.join(n)).filter(|p| p.is_dir());
    [
        ("downloads", "ההורדות", dirs::download_dir().or_else(|| home("Downloads"))),
        ("documents", "המסמכים", dirs::document_dir().or_else(|| home("Documents"))),
        ("desktop", "שולחן העבודה", dirs::desktop_dir().or_else(|| home("Desktop"))),
        ("pictures", "התמונות", dirs::picture_dir().or_else(|| home("Pictures"))),
        ("music", "המוזיקה", dirs::audio_dir().or_else(|| home("Music"))),
        ("videos", "הסרטונים", dirs::video_dir().or_else(|| home("Videos"))),
    ]
    .into_iter()
    .filter_map(|(a, b, p)| p.map(|p| (a.to_string(), b.to_string(), p.to_string_lossy().to_string())))
    .collect()
}
