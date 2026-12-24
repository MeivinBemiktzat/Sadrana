//! מאגר SQLite: סכמה, מאגר חיבורים והגדרות.
use crate::util::*;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Mutex;

pub struct Db {
    path: PathBuf,
    pool: Mutex<Vec<Connection>>,
}

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS roots(id INTEGER PRIMARY KEY, path TEXT UNIQUE NOT NULL, last_scan INTEGER, files INTEGER DEFAULT 0, error TEXT);
CREATE TABLE IF NOT EXISTS files(
  id INTEGER PRIMARY KEY, path TEXT UNIQUE NOT NULL, name TEXT NOT NULL, ext TEXT NOT NULL, dir TEXT NOT NULL,
  size INTEGER NOT NULL, mtime INTEGER NOT NULL, ctime INTEGER NOT NULL, kind TEXT NOT NULL,
  first_seen INTEGER NOT NULL, scan_id INTEGER NOT NULL DEFAULT 0,
  content_state INTEGER NOT NULL DEFAULT 0, content_error TEXT,
  hash TEXT, phash INTEGER, meta TEXT, caption TEXT, tags TEXT NOT NULL DEFAULT '', keywords TEXT NOT NULL DEFAULT '',
  project_id INTEGER, project_src TEXT, project_conf REAL, project_reason TEXT);
CREATE INDEX IF NOT EXISTS files_dir ON files(dir);
CREATE INDEX IF NOT EXISTS files_size ON files(size);
CREATE INDEX IF NOT EXISTS files_kind ON files(kind);
CREATE INDEX IF NOT EXISTS files_mtime ON files(mtime);
CREATE INDEX IF NOT EXISTS files_seen ON files(first_seen);
CREATE INDEX IF NOT EXISTS files_hash ON files(hash) WHERE hash IS NOT NULL;
CREATE INDEX IF NOT EXISTS files_proj ON files(project_id) WHERE project_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS files_pending ON files(content_state) WHERE content_state=0;
CREATE VIRTUAL TABLE IF NOT EXISTS fts USING fts5(name, path, body, tags, stems, tokenize='unicode61 remove_diacritics 2', prefix='2 3');
CREATE VIRTUAL TABLE IF NOT EXISTS vocab USING fts5vocab(fts, 'row');
CREATE TABLE IF NOT EXISTS embeds(file_id INTEGER PRIMARY KEY, model TEXT NOT NULL, mtime INTEGER NOT NULL, vec BLOB NOT NULL);
CREATE TABLE IF NOT EXISTS changes(id INTEGER PRIMARY KEY, ts INTEGER NOT NULL, kind TEXT NOT NULL, path TEXT NOT NULL, old_path TEXT, file_id INTEGER, size INTEGER);
CREATE INDEX IF NOT EXISTS changes_ts ON changes(ts);
CREATE INDEX IF NOT EXISTS changes_file ON changes(file_id);
CREATE TABLE IF NOT EXISTS projects(id INTEGER PRIMARY KEY, name TEXT UNIQUE NOT NULL, description TEXT NOT NULL DEFAULT '', roots TEXT NOT NULL DEFAULT '[]', keywords TEXT NOT NULL DEFAULT '[]', required TEXT NOT NULL DEFAULT '[]', color INTEGER NOT NULL DEFAULT 0, created INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS ignored_suggestions(path TEXT PRIMARY KEY);
CREATE TABLE IF NOT EXISTS edges(a INTEGER NOT NULL, b INTEGER NOT NULL, type TEXT NOT NULL, weight REAL NOT NULL, reason TEXT NOT NULL, PRIMARY KEY(a,b,type)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS edges_b ON edges(b);
CREATE TABLE IF NOT EXISTS plans(id INTEGER PRIMARY KEY, title TEXT NOT NULL, reason TEXT NOT NULL DEFAULT '', origin TEXT NOT NULL, origin_id INTEGER, conv_id INTEGER, ops TEXT NOT NULL, status TEXT NOT NULL, created INTEGER NOT NULL, decided INTEGER, batch_id INTEGER);
CREATE TABLE IF NOT EXISTS batches(id INTEGER PRIMARY KEY, title TEXT NOT NULL, reason TEXT NOT NULL DEFAULT '', origin TEXT NOT NULL, origin_id INTEGER, ts INTEGER NOT NULL, ok INTEGER NOT NULL DEFAULT 0, failed INTEGER NOT NULL DEFAULT 0, undone INTEGER NOT NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS operations(id INTEGER PRIMARY KEY, batch_id INTEGER NOT NULL, kind TEXT NOT NULL, src TEXT, dst TEXT, reason TEXT, data TEXT, status TEXT NOT NULL, error TEXT, ts INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS operations_batch ON operations(batch_id);
CREATE TABLE IF NOT EXISTS automations(id INTEGER PRIMARY KEY, name TEXT NOT NULL, description TEXT NOT NULL DEFAULT '', spec TEXT NOT NULL, enabled INTEGER NOT NULL DEFAULT 1, created INTEGER NOT NULL, last_run INTEGER, next_run INTEGER);
CREATE TABLE IF NOT EXISTS runs(id INTEGER PRIMARY KEY, kind TEXT NOT NULL, owner_id INTEGER NOT NULL, ts INTEGER NOT NULL, ms INTEGER NOT NULL DEFAULT 0, status TEXT NOT NULL, trigger TEXT NOT NULL DEFAULT '', items INTEGER NOT NULL DEFAULT 0, summary TEXT NOT NULL DEFAULT '', log TEXT NOT NULL DEFAULT '[]', output TEXT NOT NULL DEFAULT '[]', plan_id INTEGER, batch_id INTEGER);
CREATE INDEX IF NOT EXISTS runs_owner ON runs(kind, owner_id, ts);
CREATE TABLE IF NOT EXISTS seen(automation_id INTEGER NOT NULL, path TEXT NOT NULL, mtime INTEGER NOT NULL, PRIMARY KEY(automation_id, path)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS tools(id INTEGER PRIMARY KEY, name TEXT NOT NULL, description TEXT NOT NULL DEFAULT '', mode TEXT NOT NULL, spec TEXT NOT NULL, created INTEGER NOT NULL, updated INTEGER NOT NULL, runs INTEGER NOT NULL DEFAULT 0, last_run INTEGER);
CREATE TABLE IF NOT EXISTS conversations(id INTEGER PRIMARY KEY, title TEXT NOT NULL, created INTEGER NOT NULL, updated INTEGER NOT NULL, steps TEXT NOT NULL DEFAULT '[]');
CREATE TABLE IF NOT EXISTS messages(id INTEGER PRIMARY KEY, conv_id INTEGER NOT NULL, role TEXT NOT NULL, text TEXT NOT NULL, data TEXT NOT NULL DEFAULT '{}', ts INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS messages_conv ON messages(conv_id);
CREATE TABLE IF NOT EXISTS memory(id INTEGER PRIMARY KEY, text TEXT NOT NULL, ts INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS ai_log(id INTEGER PRIMARY KEY, ts INTEGER NOT NULL, purpose TEXT NOT NULL, model TEXT NOT NULL, tokens_in INTEGER NOT NULL DEFAULT 0, tokens_out INTEGER NOT NULL DEFAULT 0, ms INTEGER NOT NULL DEFAULT 0, ok INTEGER NOT NULL, error TEXT, shared TEXT NOT NULL DEFAULT '[]', bytes INTEGER NOT NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS backups(id INTEGER PRIMARY KEY, name TEXT NOT NULL, source TEXT NOT NULL, dest TEXT NOT NULL, created INTEGER NOT NULL, last_run INTEGER, status TEXT, files INTEGER NOT NULL DEFAULT 0, bytes INTEGER NOT NULL DEFAULT 0, message TEXT, UNIQUE(source,dest));
CREATE TABLE IF NOT EXISTS snapshots(day TEXT PRIMARY KEY, files INTEGER NOT NULL, bytes INTEGER NOT NULL, dup_files INTEGER NOT NULL, dup_bytes INTEGER NOT NULL, unassigned INTEGER NOT NULL, kinds TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS extra(file_id INTEGER PRIMARY KEY, mtime INTEGER NOT NULL, engine TEXT NOT NULL, text TEXT NOT NULL, ts INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS sensitive(file_id INTEGER PRIMARY KEY, kinds TEXT NOT NULL, found INTEGER NOT NULL, private INTEGER NOT NULL DEFAULT 0, ignored INTEGER NOT NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS saved(id INTEGER PRIMARY KEY, kind TEXT NOT NULL, name TEXT NOT NULL, data TEXT NOT NULL, created INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS tasks(id INTEGER PRIMARY KEY, project_id INTEGER, title TEXT NOT NULL, note TEXT NOT NULL DEFAULT '', due INTEGER, remind INTEGER, reminded INTEGER NOT NULL DEFAULT 0, done INTEGER, created INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS tasks_open ON tasks(done, due);
"#;

impl Db {
    pub fn open(path: PathBuf) -> R<Db> {
        let db = Db { path, pool: Mutex::new(vec![]) };
        db.with(|c| c.execute_batch(SCHEMA))?;
        Ok(db)
    }

    fn connect(&self) -> rusqlite::Result<Connection> {
        let c = Connection::open(&self.path)?;
        c.busy_timeout(std::time::Duration::from_secs(20))?;
        c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA cache_size=-8000; PRAGMA temp_store=MEMORY;")?;
        Ok(c)
    }

    /// מריץ פעולה על חיבור מהמאגר. קריאות מקוננות מקבלות חיבור נפרד.
    pub fn with<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> R<T> {
        let c = self.pool.lock().unwrap().pop();
        let c = match c {
            Some(c) => c,
            None => self.connect().es()?,
        };
        let r = f(&c);
        let mut p = self.pool.lock().unwrap();
        if p.len() < 6 && c.is_autocommit() {
            p.push(c);
        }
        r.map_err(|e| format!("שגיאת מאגר נתונים: {e}"))
    }

    /// עסקת כתיבה. אין לקרוא מתוכה ל-with נוסף שכותב.
    pub fn tx<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> R<T> {
        self.with(|c| {
            c.execute_batch("BEGIN IMMEDIATE")?;
            match f(c) {
                Ok(v) => {
                    c.execute_batch("COMMIT")?;
                    Ok(v)
                }
                Err(e) => {
                    let _ = c.execute_batch("ROLLBACK");
                    Err(e)
                }
            }
        })
    }

    pub fn get(&self, key: &str) -> Option<Value> {
        self.with(|c| c.query_row("SELECT value FROM settings WHERE key=?1", [key], |r| r.get::<_, String>(0)).optional())
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
    }
    pub fn set(&self, key: &str, v: &Value) -> R<()> {
        self.with(|c| c.execute("INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![key, v.to_string()]))
            .map(|_| ())
    }
    pub fn one<T: rusqlite::types::FromSql>(&self, sql: &str, p: impl rusqlite::Params) -> R<T> {
        self.with(|c| c.query_row(sql, p, |r| r.get(0)))
    }
    pub fn exec(&self, sql: &str, p: impl rusqlite::Params) -> R<usize> {
        self.with(|c| c.execute(sql, p))
    }
    pub fn insert(&self, sql: &str, p: impl rusqlite::Params) -> R<i64> {
        self.with(|c| {
            c.execute(sql, p)?;
            Ok(c.last_insert_rowid())
        })
    }
    /// שורות כאובייקטי JSON לפי שמות העמודות.
    pub fn rows(&self, sql: &str, p: impl rusqlite::Params) -> R<Vec<Value>> {
        self.with(|c| json_rows(c, sql, p))
    }
    pub fn row(&self, sql: &str, p: impl rusqlite::Params) -> R<Option<Value>> {
        Ok(self.rows(sql, p)?.into_iter().next())
    }
}

/// עמודות שתוכנן JSON ומפוענחות אוטומטית.
const JSON_COLS: &[&str] = &["meta", "roots", "keywords_list", "required", "ops", "spec", "log", "output", "data", "shared", "kinds", "project_keywords"];

pub fn json_rows(c: &Connection, sql: &str, p: impl rusqlite::Params) -> rusqlite::Result<Vec<Value>> {
    let mut st = c.prepare_cached(sql)?;
    let cols: Vec<String> = st.column_names().iter().map(|s| s.to_string()).collect();
    let mut rows = st.query(p)?;
    let mut out = vec![];
    while let Some(r) = rows.next()? {
        let mut m = serde_json::Map::new();
        for (i, n) in cols.iter().enumerate() {
            use rusqlite::types::ValueRef::*;
            let v = match r.get_ref(i)? {
                Null => Value::Null,
                Integer(x) => x.into(),
                Real(x) => x.into(),
                Text(t) => {
                    let s = String::from_utf8_lossy(t);
                    if JSON_COLS.contains(&n.as_str()) { serde_json::from_str(&s).unwrap_or(Value::Null) } else { s.to_string().into() }
                }
                Blob(_) => Value::Null,
            };
            m.insert(n.clone(), v);
        }
        out.push(Value::Object(m));
    }
    Ok(out)
}
