//! פרויקטים, שיוך אוטומטי, מרכז ידע וגרף קשרים.
use crate::{kinds::kind_he, text, util::*, App};
use rusqlite::params;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

const MARKERS: &[&str] = &["package.json", "cargo.toml", "pyproject.toml", "requirements.txt", "go.mod", "pom.xml", "build.gradle", "composer.json", "gemfile", "cmakelists.txt", "makefile", "project.godot", "pubspec.yaml"];
const GENERIC: &[&str] = &["src", "bin", "docs", "images", "img", "assets", "תמונות", "מסמכים", "new folder", "תיקיה חדשה", "תיקייה חדשה", "zoom", "custom office templates", "whatsapp", "screenshots", "camera roll", "saved pictures", "my games"];

fn strs(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

pub fn list(app: &App) -> R<Vec<Value>> {
    let mut v = app.db.rows(
        "SELECT p.id,p.name,p.description,p.roots,p.keywords AS project_keywords,p.required,p.color,p.created,count(f.id) files,coalesce(sum(f.size),0) bytes,max(f.mtime) last_change,sum(f.first_seen>?1) new_files,count(DISTINCT f.dir) dirs FROM projects p LEFT JOIN files f ON f.project_id=p.id GROUP BY p.id ORDER BY last_change DESC",
        [now() - 7 * 86400],
    )?;
    for p in v.iter_mut() {
        p["kinds"] = app.db.rows("SELECT kind,count(*) files,sum(size) bytes FROM files WHERE project_id=?1 GROUP BY kind ORDER BY files DESC", [p["id"].as_i64()])?.into();
    }
    Ok(v)
}

pub fn get(app: &App, id: i64) -> R<Value> {
    list(app)?.into_iter().find(|p| p["id"] == id).ok_or("הפרויקט לא נמצא".into())
}

pub fn find_by_name(app: &App, name: &str) -> Option<Value> {
    let v = list(app).ok()?;
    let n = name.trim().to_lowercase();
    if let Some(p) = v.iter().find(|p| p["name"].as_str().unwrap_or("").to_lowercase() == n) {
        return Some(p.clone());
    }
    let t: HashSet<String> = text::tokens(name).into_iter().collect();
    v.into_iter().find(|p| {
        let q: HashSet<String> = text::tokens(p["name"].as_str().unwrap_or("")).into_iter().collect();
        !q.is_empty() && (q.is_subset(&t) || (!t.is_empty() && t.is_subset(&q)))
    })
}

pub fn detail(app: &App, id: i64) -> R<Value> {
    let mut p = get(app, id)?;
    p["recent"] = app.db.rows("SELECT id,path,name,ext,kind,size,mtime,project_reason FROM files WHERE project_id=?1 ORDER BY mtime DESC LIMIT 12", [id])?.into();
    p["locations"] = app.db.rows("SELECT dir,count(*) files,sum(size) bytes FROM files WHERE project_id=?1 GROUP BY dir ORDER BY files DESC LIMIT 30", [id])?.into();
    p["sources"] = app.db.rows("SELECT project_src src,count(*) files FROM files WHERE project_id=?1 GROUP BY project_src", [id])?.into();
    p["changes"] = app.db.rows("SELECT c.ts,c.kind,c.path,c.old_path FROM changes c JOIN files f ON f.id=c.file_id WHERE f.project_id=?1 ORDER BY c.id DESC LIMIT 30", [id])?.into();
    p["topics"] = json!(topics(app, "WHERE project_id=?1", id, 14)?);
    p["missing"] = missing(app, id)?;
    p["summary"] = app.db.get(&format!("project_summary_{id}")).unwrap_or(Value::Null);
    p["tasks"] = crate::tasks::list(app, Some(id))?.into();
    Ok(p)
}

fn topics(app: &App, wh: &str, id: i64, n: usize) -> R<Vec<(String, usize)>> {
    let kw: Vec<String> = app.db.with(|c| c.prepare(&format!("SELECT keywords FROM files {wh} AND keywords<>''"))?.query_map([id], |r| r.get(0))?.collect())?;
    let mut m: HashMap<String, usize> = HashMap::new();
    for k in kw {
        for w in k.split(' ') {
            *m.entry(w.to_string()).or_default() += 1;
        }
    }
    let mut v: Vec<_> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v.truncate(n);
    Ok(v)
}

/// הצעות לפרויקטים: תיקיות עם סימני פרויקט, או תיקיות עבודה גדולות במסמכים ובשולחן העבודה.
pub fn suggestions(app: &App) -> R<Vec<Value>> {
    let ignored: HashSet<String> = app.db.with(|c| c.prepare("SELECT path FROM ignored_suggestions")?.query_map([], |r| r.get::<_, String>(0))?.collect::<Result<_, _>>())?;
    let existing: Vec<String> = list(app)?.iter().flat_map(|p| strs(&p["roots"])).collect();
    let marks = MARKERS.iter().map(|m| format!("'{m}'")).collect::<Vec<_>>().join(",");
    let mut c: Vec<(String, String)> = app.db.with(|c| c.prepare(&format!("SELECT DISTINCT dir FROM files WHERE lower(name) IN ({marks}) OR ext IN ('sln','csproj','uproject','unity','code-workspace','aep','prproj')"))?.query_map([], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>())?.into_iter().map(|d| (d, "נמצאו בה קובצי פרויקט".to_string())).collect();
    let mut bases: Vec<String> = app.known_folders().into_iter().filter(|k| ["documents", "desktop", "pictures", "videos"].contains(&k.0.as_str())).map(|k| k.2).collect();
    bases.extend(app.db.with(|c| c.prepare("SELECT path FROM roots")?.query_map([], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>())?);
    bases.sort();
    bases.dedup();
    let known: Vec<String> = app.known_folders().into_iter().map(|k| k.2).collect();
    for b in &bases {
        let (lo, hi) = range_of(b);
        let dirs: Vec<String> = app.db.with(|c| c.prepare("SELECT DISTINCT dir FROM files WHERE dir>=?1 AND dir<?2")?.query_map([lo.clone(), hi], |r| r.get(0))?.collect())?;
        let mut tops: Vec<String> = dirs.iter().filter_map(|d| d[lo.len()..].split(std::path::MAIN_SEPARATOR).next().map(|n| format!("{lo}{n}"))).collect();
        tops.sort();
        tops.dedup();
        for t in tops {
            if !known.contains(&t) && !bases.contains(&t) {
                c.push((t, "תיקיית עבודה עצמאית עם תוכן מגוון".into()));
            }
        }
    }
    let mut out: Vec<Value> = vec![];
    c.sort_by_key(|x| x.0.len());
    for (d, why) in c {
        let name = name_of(&d);
        if ignored.contains(&d) || GENERIC.contains(&name.to_lowercase().as_str()) || known.contains(&d) || existing.iter().any(|e| is_within(&d, e)) || out.iter().any(|o| is_within(&d, o["path"].as_str().unwrap_or(""))) {
            continue;
        }
        let (lo, hi) = range_of(&d);
        let (n, b, last): (i64, i64, i64) = app.db.with(|c| c.query_row("SELECT count(*),coalesce(sum(size),0),coalesce(max(mtime),0) FROM files WHERE path>=?1 AND path<?2", [lo, hi], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))))?;
        if n >= 4 {
            out.push(json!({"path": d, "name": name, "files": n, "bytes": b, "last_change": last, "reason": why}));
        }
    }
    out.sort_by_key(|o| std::cmp::Reverse(o["last_change"].as_i64()));
    out.truncate(24);
    Ok(out)
}

pub fn save(app: &App, id: Option<i64>, a: &Value) -> R<i64> {
    let name = a["name"].as_str().unwrap_or("").trim().to_string();
    if name.is_empty() {
        return Err("יש להזין שם לפרויקט".into());
    }
    let arr = |k: &str| -> Vec<String> { strs(&a[k]).into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect() };
    let roots: Vec<String> = arr("roots").iter().map(|p| crate::search::resolve_folder(app, p)).collect();
    let kw = json!(arr("keywords")).to_string();
    let (roots_j, req) = (json!(roots).to_string(), json!(arr("required")).to_string());
    let desc = a["description"].as_str().unwrap_or("");
    let taken: i64 = app.db.one("SELECT count(*) FROM projects WHERE name=?1 AND id<>?2", params![name, id.unwrap_or(0)])?;
    if taken > 0 {
        return Err(format!("כבר קיים פרויקט בשם \"{name}\""));
    }
    let id = match id {
        Some(i) => {
            app.db.exec("UPDATE projects SET name=?1,description=?2,roots=?3,keywords=?4,required=?5 WHERE id=?6", params![name, desc, roots_j, kw, req, i])?;
            // שיוכים אוטומטיים מחושבים מחדש לפי ההגדרות המעודכנות
            app.db.exec("UPDATE files SET project_id=NULL,project_src=NULL,project_conf=NULL,project_reason=NULL WHERE project_id=?1 AND project_src='auto'", [i])?;
            i
        }
        None => {
            let color: i64 = app.db.one("SELECT count(*)%8 FROM projects", [])?;
            app.db.insert("INSERT INTO projects(name,description,roots,keywords,required,color,created) VALUES(?1,?2,?3,?4,?5,?6,?7)", params![name, desc, roots_j, kw, req, color, now()])?
        }
    };
    for r in &roots {
        if crate::scan::root_of(app, r).is_none() && std::path::Path::new(r).is_dir() {
            app.add_root(r)?;
        }
    }
    associate(app)?;
    Ok(id)
}

pub fn delete(app: &App, id: i64) -> R<()> {
    app.db.tx(|c| {
        c.execute("UPDATE files SET project_id=NULL,project_src=NULL,project_conf=NULL,project_reason=NULL WHERE project_id=?1", [id])?;
        c.execute("DELETE FROM projects WHERE id=?1", [id])?;
        c.execute("DELETE FROM settings WHERE key=?1", [format!("project_summary_{id}")])?;
        c.execute("UPDATE tasks SET project_id=NULL WHERE project_id=?1", [id])?;
        Ok(())
    })
}

pub fn assign(app: &App, path: &str, project: Option<i64>, src: &str, conf: f64, reason: &str) -> R<()> {
    let (lo, hi) = range_of(path);
    app.db.exec("UPDATE files SET project_id=?1,project_src=?2,project_conf=?3,project_reason=?4 WHERE path=?5 OR (path>=?6 AND path<?7)", params![project, src, conf, reason, path, lo, hi]).map(|_| ())
}

pub struct Matcher {
    projects: Vec<P>,
}
struct P {
    id: i64,
    name: String,
    roots: Vec<String>,
    /// ביטויים (שם הפרויקט ומילות מפתח), כל אחד כרשימת מילים
    phrases: Vec<(String, Vec<String>, bool)>,
    topics: HashMap<String, f64>,
}
pub struct Match {
    pub id: i64,
    pub name: String,
    pub conf: f64,
    pub reason: String,
}

fn forms(s: &str) -> HashSet<String> {
    let mut h = HashSet::new();
    for t in text::tokens(s) {
        h.extend(text::stems(&t));
        h.insert(t);
    }
    h
}
fn has_phrase(set: &HashSet<String>, ph: &[String]) -> bool {
    !ph.is_empty() && ph.iter().all(|w| set.contains(w) || text::stems(w).iter().any(|s| s.chars().count() >= 3 && set.contains(s)))
}

impl Matcher {
    pub fn new(app: &App) -> R<Matcher> {
        let mut projects = vec![];
        for p in app.db.rows("SELECT id,name,roots,keywords AS project_keywords FROM projects", [])? {
            let id = p["id"].as_i64().unwrap_or(0);
            let name = p["name"].as_str().unwrap_or("").to_string();
            let mut phrases = vec![];
            for (s, is_name) in std::iter::once((name.clone(), true)).chain(strs(&p["project_keywords"]).into_iter().map(|k| (k, false))) {
                let t: Vec<String> = text::tokens(&s).into_iter().filter(|w| !text::is_stop(w)).collect();
                // שם קצר מדי ("א") יתאים לכל דבר
                if t.iter().map(|w| w.chars().count()).sum::<usize>() >= 3 {
                    phrases.push((s, t, is_name));
                }
            }
            let tp = topics(app, "WHERE project_id=?1 AND project_src<>'auto-topic'", id, 25)?;
            let max = tp.first().map(|x| x.1 as f64).unwrap_or(1.0);
            projects.push(P { id, name, roots: strs(&p["roots"]), phrases, topics: tp.into_iter().filter(|x| x.1 > 1).map(|(w, n)| (w, n as f64 / max)).collect() });
        }
        // נושא שמשותף לרוב הפרויקטים אינו מבחין ביניהם
        let mut df: HashMap<String, usize> = HashMap::new();
        for p in &projects {
            for w in p.topics.keys() {
                *df.entry(w.clone()).or_default() += 1;
            }
        }
        for p in projects.iter_mut() {
            p.topics.retain(|w, _| df[w] == 1);
        }
        Ok(Matcher { projects })
    }

    pub fn best(&self, path: &str, keywords: &str, body: &str, tags: &str) -> Option<Match> {
        let near = forms(&format!("{} {}", path, tags));
        let mut body_set: Option<HashSet<String>> = None;
        let mut best: Option<Match> = None;
        for p in &self.projects {
            let mut c = 0.0;
            let mut r = String::new();
            if let Some(root) = p.roots.iter().find(|x| is_within(path, x)) {
                c = 1.0;
                r = format!("נמצא בתיקיית הפרויקט {}", name_of(root));
            } else {
                for (s, ph, is_name) in &p.phrases {
                    if has_phrase(&near, ph) {
                        let v = if *is_name { 0.9 } else { 0.82 };
                        if v > c {
                            c = v;
                            r = format!("השם או המיקום כוללים את \"{s}\"");
                        }
                    } else if c < 0.75 && !body.is_empty() {
                        let set = body_set.get_or_insert_with(|| forms(body));
                        if has_phrase(set, ph) && (ph.len() > 1 || body.matches(s.as_str()).count() >= 2) {
                            c = if *is_name { 0.75 } else { 0.68 };
                            r = format!("התוכן מזכיר את \"{s}\"");
                        }
                    }
                }
                if c < 0.6 && !keywords.is_empty() {
                    let hit: Vec<&str> = keywords.split(' ').filter(|w| p.topics.contains_key(*w)).collect();
                    let v = hit.iter().map(|w| p.topics[*w]).sum::<f64>();
                    if hit.len() >= 3 && v >= 1.0 {
                        let x = (0.5 + v * 0.05).min(0.65);
                        if x > c {
                            c = x;
                            r = format!("נושאים משותפים: {}", hit.join(", "));
                        }
                    }
                }
            }
            if c > 0.0 && best.as_ref().is_none_or(|b| c > b.conf) {
                best = Some(Match { id: p.id, name: p.name.clone(), conf: c, reason: r });
            }
        }
        best
    }

    pub fn of_file(&self, app: &App, path: &str) -> Option<Match> {
        let f = app.db.row("SELECT f.keywords,f.tags,f.caption,t.body FROM files f JOIN fts t ON t.rowid=f.id WHERE f.path=?1", [path]).ok()?;
        let f = f.unwrap_or_default();
        let s = |k: &str| f[k].as_str().unwrap_or("").to_string();
        self.best(path, &s("keywords"), &s("body"), &format!("{} {}", s("tags"), s("caption")))
    }
}

/// משייך קבצים שלא שויכו ידנית.
pub fn associate(app: &App) -> R<usize> {
    let m = Matcher::new(app)?;
    if m.projects.is_empty() {
        return Ok(0);
    }
    let mut last = 0i64;
    let mut n = 0;
    loop {
        let rows: Vec<(i64, String, String, String, String, String, Option<i64>)> = app.db.with(|c| {
            c.prepare_cached("SELECT f.id,f.path,f.keywords,f.tags,coalesce(f.caption,''),t.body,f.project_id FROM files f JOIN fts t ON t.rowid=f.id WHERE f.id>?1 AND (f.project_src IS NULL OR f.project_src='auto') ORDER BY f.id LIMIT 1000")?
                .query_map([last], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?
                .collect()
        })?;
        let Some(l) = rows.last() else { break };
        last = l.0;
        let up: Vec<(i64, Option<Match>, Option<i64>)> = rows.iter().map(|r| (r.0, m.best(&r.1, &r.2, &r.5, &format!("{} {}", r.3, r.4)), r.6)).collect();
        app.db.tx(|c| {
            for (id, b, was) in &up {
                match b {
                    Some(b) => {
                        n += 1;
                        c.prepare_cached("UPDATE files SET project_id=?1,project_src='auto',project_conf=?2,project_reason=?3 WHERE id=?4")?.execute(params![b.id, b.conf, b.reason, id])?;
                    }
                    None if was.is_some() => {
                        c.prepare_cached("UPDATE files SET project_id=NULL,project_src=NULL,project_conf=NULL,project_reason=NULL WHERE id=?1")?.execute([id])?;
                    }
                    _ => {}
                }
            }
            Ok(())
        })?;
    }
    Ok(n)
}

pub fn glob(pat: &str, s: &str) -> bool {
    let (p, s): (Vec<char>, Vec<char>) = (pat.to_lowercase().chars().collect(), s.to_lowercase().chars().collect());
    let (mut i, mut j, mut star, mut mark) = (0, 0, usize::MAX, 0);
    while j < s.len() {
        if i < p.len() && (p[i] == '?' || p[i] == s[j]) && p[i] != '*' {
            i += 1;
            j += 1;
        } else if i < p.len() && p[i] == '*' {
            star = i;
            mark = j;
            i += 1;
        } else if star != usize::MAX {
            i = star + 1;
            mark += 1;
            j = mark;
        } else {
            return false;
        }
    }
    p[i..].iter().all(|c| *c == '*')
}

/// קבצים חסרים: דרישות שהוגדרו, רצפים מקוטעים, קבצים שנעלמו והפניות שבורות.
pub fn missing(app: &App, id: i64) -> R<Value> {
    let p = app.db.row("SELECT required,roots FROM projects WHERE id=?1", [id])?.ok_or("הפרויקט לא נמצא")?;
    let files = app.db.rows("SELECT id,name,dir,path,ext FROM files WHERE project_id=?1", [id])?;
    let names: Vec<&str> = files.iter().filter_map(|f| f["name"].as_str()).collect();
    let req: Vec<Value> = strs(&p["required"]).into_iter().map(|r| {
        let pat = if r.contains(['*', '?', '.']) { r.clone() } else { format!("*{r}*") };
        json!({"pattern": r, "ok": names.iter().any(|n| glob(&pat, n))})
    }).collect();
    let mut seq: HashMap<(String, String, String), HashSet<i64>> = HashMap::new();
    for f in &files {
        let st = stem_of(f["name"].as_str().unwrap_or(""));
        let d: String = st.chars().rev().take_while(|c| c.is_ascii_digit()).collect::<String>().chars().rev().collect();
        if !d.is_empty() && d.len() <= 4 {
            if let Ok(n) = d.parse() {
                seq.entry((f["dir"].as_str().unwrap_or("").into(), st[..st.len() - d.len()].into(), f["ext"].as_str().unwrap_or("").into())).or_default().insert(n);
            }
        }
    }
    let mut gaps = vec![];
    for ((dir, base, ext), s) in seq {
        let (lo, hi) = (*s.iter().min().unwrap(), *s.iter().max().unwrap());
        // רצף אמיתי: לפחות 4 פריטים ורובם קיימים
        if s.len() >= 4 && hi - lo < s.len() as i64 * 2 {
            let g: Vec<i64> = (lo..=hi).filter(|n| !s.contains(n)).collect();
            if !g.is_empty() {
                gaps.push(json!({"dir": dir, "base": base, "ext": ext, "from": lo, "to": hi, "missing": g}));
            }
        }
    }
    let mut removed = vec![];
    for r in strs(&p["roots"]) {
        let (lo, hi) = range_of(&r);
        removed.extend(app.db.rows("SELECT path,max(ts) ts FROM changes WHERE kind='removed' AND path>=?1 AND path<?2 AND path NOT IN (SELECT path FROM files) GROUP BY path ORDER BY ts DESC LIMIT 50", [lo, hi])?);
    }
    let mut broken = vec![];
    for r in app.db.rows("SELECT f.path,t.body FROM files f JOIN fts t ON t.rowid=f.id WHERE f.project_id=?1 AND f.kind IN ('document','presentation') AND t.body LIKE '%.%' LIMIT 500", [id])? {
        for n in file_refs(r["body"].as_str().unwrap_or("")) {
            if broken.len() < 50 && app.db.one::<i64>("SELECT count(*) FROM files WHERE name=?1 COLLATE NOCASE OR substr(name,-length(?1)-1)=' '||?1", [&n]).unwrap_or(1) == 0 {
                broken.push(json!({"name": n, "in": r["path"]}));
            }
        }
    }
    let count = req.iter().filter(|r| r["ok"] == false).count() + gaps.len() + broken.len();
    Ok(json!({"required": req, "gaps": gaps, "removed": removed, "broken": broken, "count": count}))
}

/// שמות קבצים שמוזכרים בטקסט.
fn file_refs(body: &str) -> HashSet<String> {
    let mut h = HashSet::new();
    for w in body.split(|c: char| c.is_whitespace() || "\"'()[]<>,;|״".contains(c)) {
        let w = w.rsplit(['/', '\\']).next().unwrap_or("").trim_matches(|c: char| ".:!?*".contains(c));
        if w.len() < 160 && !w.contains('@') {
            if let Some((s, e)) = w.rsplit_once('.') {
                if s.chars().count() >= 3 && ["pdf", "docx", "xlsx", "pptx", "png", "jpg", "jpeg", "mp4", "mp3", "zip", "psd", "csv", "doc", "xls"].contains(&e.to_lowercase().as_str()) {
                    h.insert(w.to_string());
                }
            }
        }
    }
    h
}

/// בניית מרכז הידע: מילות נושא לכל מסמך, קשרים בין קבצים ושיוך לפרויקטים.
pub fn build_knowledge(app: &App) -> R<()> {
    struct D {
        id: i64,
        tf: Vec<(u32, f32)>,
    }
    let mut dict: HashMap<String, u32> = HashMap::new();
    let mut words: Vec<String> = vec![];
    let mut df: Vec<u32> = vec![];
    let mut docs: Vec<D> = vec![];
    let mut refs: Vec<(i64, String)> = vec![];
    let total: i64 = app.db.one("SELECT count(*) FROM files", [])?;
    let mut last = 0i64;
    loop {
        let rows: Vec<(i64, String, String, String)> = app.db.with(|c| {
            c.prepare_cached("SELECT f.id,f.name,t.body||' '||coalesce(f.caption,'')||' '||f.tags,f.kind FROM files f JOIN fts t ON t.rowid=f.id WHERE f.id>?1 AND f.kind NOT IN ('app','font') ORDER BY f.id LIMIT 500")?.query_map([last], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect()
        })?;
        let Some(l) = rows.last() else { break };
        last = l.0;
        for (id, name, body, kind) in rows {
            if kind == "archive" {
                for l in body.lines().take(400) {
                    let b = l.rsplit('/').next().unwrap_or("").trim();
                    if b.chars().count() > 5 && b.contains('.') {
                        refs.push((id, format!("\u{1}{b}")));
                    }
                }
            } else if kind != "code" {
                refs.extend(file_refs(&body).into_iter().map(|r| (id, r)));
            }
            let mut m: HashMap<u32, f32> = HashMap::new();
            for (t, w) in text::terms(&stem_of(&name), 20).into_iter().map(|t| (t, 3.0)).chain(text::terms(&body, 3000).into_iter().map(|t| (t, 1.0))) {
                let i = *dict.entry(t).or_insert_with_key(|k| {
                    words.push(k.clone());
                    df.push(0);
                    df.len() as u32 - 1
                });
                *m.entry(i).or_default() += w;
            }
            for i in m.keys() {
                df[*i as usize] += 1;
            }
            let mut tf: Vec<_> = m.into_iter().collect();
            tf.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            tf.truncate(150);
            docs.push(D { id, tf });
        }
        app.progress("knowledge", docs.len(), total as usize);
        if app.stopping.load(std::sync::atomic::Ordering::Relaxed) {
            return Ok(());
        }
    }
    let n = docs.len() as f32;
    for d in docs.iter_mut() {
        for x in d.tf.iter_mut() {
            x.1 = (1.0 + x.1.ln()) * ((n + 1.0) / (df[x.0 as usize] as f32 + 0.5)).ln().max(0.0);
        }
        d.tf.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        d.tf.truncate(20);
        let norm = d.tf.iter().map(|x| x.1 * x.1).sum::<f32>().sqrt().max(1e-6);
        d.tf.iter_mut().for_each(|x| x.1 /= norm);
    }
    app.db.tx(|c| {
        let mut st = c.prepare("UPDATE files SET keywords=?1 WHERE id=?2 AND keywords<>?1")?;
        for d in &docs {
            // מילה שמופיעה במסמך יחיד אינה נושא, אלא אם המאגר קטן
            let k: Vec<&str> = d.tf.iter().filter(|x| df[x.0 as usize] > 1 || n < 30.0).take(8).map(|x| words[x.0 as usize].as_str()).collect();
            st.execute(params![k.join(" "), d.id])?;
        }
        Ok(())
    })?;
    let mut inv: HashMap<u32, Vec<(usize, f32)>> = HashMap::new();
    for (i, d) in docs.iter().enumerate() {
        for (t, w) in &d.tf {
            if df[*t as usize] > 1 && df[*t as usize] <= 60 {
                inv.entry(*t).or_default().push((i, *w));
            }
        }
    }
    let mut edges: HashMap<(i64, i64, &str), (f64, String)> = HashMap::new();
    let mut add = |a: i64, b: i64, t: &'static str, w: f64, r: String| {
        if a != b {
            edges.entry((a.min(b), a.max(b), t)).or_insert((w, r));
        }
    };
    for (i, d) in docs.iter().enumerate() {
        let mut s: HashMap<usize, f32> = HashMap::new();
        for (t, w) in &d.tf {
            for (j, v) in inv.get(t).into_iter().flatten() {
                if *j != i {
                    *s.entry(*j).or_default() += w * v;
                }
            }
        }
        let mut v: Vec<_> = s.into_iter().filter(|x| x.1 > 0.28).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        for (j, w) in v.into_iter().take(5) {
            let shared: Vec<&str> = d.tf.iter().filter(|x| docs[j].tf.iter().any(|y| y.0 == x.0)).take(3).map(|x| words[x.0 as usize].as_str()).collect();
            add(d.id, docs[j].id, "similar", w as f64, format!("נושאים משותפים: {}", shared.join(", ")));
        }
    }
    let by_name: HashMap<String, i64> = app.db.with(|c| c.prepare("SELECT lower(name),min(id) FROM files GROUP BY lower(name) HAVING count(*)<=3")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())?;
    for (id, r) in refs {
        let (arch, key) = match r.strip_prefix('\u{1}') {
            Some(k) => (true, k),
            None => (false, r.as_str()),
        };
        if let Some(b) = by_name.get(&key.to_lowercase()) {
            add(id, *b, if arch { "contains" } else { "mention" }, 0.9, if arch { format!("הארכיון מכיל את {key}") } else { format!("המסמך מזכיר את {key}") });
        }
    }
    let same: Vec<(i64, i64)> = app.db.with(|c| c.prepare("SELECT a.id,b.id FROM files a JOIN files b ON a.hash=b.hash AND a.id<b.id WHERE a.hash IS NOT NULL LIMIT 20000")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())?;
    for (a, b) in same {
        add(a, b, "same", 1.0, "תוכן זהה לחלוטין".into());
    }
    for g in crate::dups::versions(app, None)? {
        let f = g["files"].as_array().cloned().unwrap_or_default();
        for x in f.iter().skip(1) {
            add(f[0]["id"].as_i64().unwrap_or(0), x["id"].as_i64().unwrap_or(0), "version", 0.8, "גרסאות של אותו קובץ".into());
        }
    }
    app.db.tx(|c| {
        c.execute("DELETE FROM edges", [])?;
        let mut st = c.prepare("INSERT OR IGNORE INTO edges SELECT ?1,?2,?3,?4,?5 WHERE EXISTS(SELECT 1 FROM files WHERE id=?1) AND EXISTS(SELECT 1 FROM files WHERE id=?2)")?;
        for ((a, b, t), (w, r)) in &edges {
            st.execute(params![a, b, t, w, r])?;
        }
        Ok(())
    })?;
    associate(app)?;
    app.db.set("knowledge_built", &now().into())?;
    app.progress("knowledge", 1, 1);
    app.emit("files", json!({}));
    Ok(())
}

pub fn graph(app: &App, project: Option<i64>, file: Option<i64>) -> R<Value> {
    let mut nodes: Vec<Value> = vec![];
    let mut links: Vec<Value> = vec![];
    let mut ids: Vec<i64> = vec![];
    if let Some(f) = file {
        ids.push(f);
        for lvl in 0..2 {
            for i in ids.clone() {
                let v: Vec<i64> = app.db.with(|c| c.prepare_cached("SELECT CASE WHEN a=?1 THEN b ELSE a END FROM edges WHERE a=?1 OR b=?1 ORDER BY weight DESC LIMIT ?2")?.query_map([i, if lvl == 0 { 25 } else { 4 }], |r| r.get(0))?.collect())?;
                for x in v {
                    if !ids.contains(&x) && ids.len() < 80 {
                        ids.push(x);
                    }
                }
            }
        }
    } else if let Some(p) = project {
        let pr = get(app, p)?;
        nodes.push(json!({"id": format!("p{p}"), "type": "project", "label": pr["name"], "color": pr["color"], "ref": p}));
        ids = app.db.with(|c| c.prepare("SELECT f.id FROM files f WHERE f.project_id=?1 ORDER BY (SELECT count(*) FROM edges WHERE a=f.id OR b=f.id) DESC, f.mtime DESC LIMIT 90")?.query_map([p], |r| r.get(0))?.collect())?;
        for (w, n) in topics(app, "WHERE project_id=?1", p, 8)? {
            nodes.push(json!({"id": format!("t{w}"), "type": "topic", "label": w, "count": n}));
        }
    } else {
        for p in list(app)?.into_iter().take(24) {
            let id = p["id"].as_i64().unwrap_or(0);
            nodes.push(json!({"id": format!("p{id}"), "type": "project", "label": p["name"], "color": p["color"], "ref": id, "count": p["files"]}));
            for (w, n) in topics(app, "WHERE project_id=?1", id, 5)? {
                let tid = format!("t{w}");
                if !nodes.iter().any(|x| x["id"] == tid.as_str()) {
                    nodes.push(json!({"id": tid, "type": "topic", "label": w, "count": n}));
                }
                links.push(json!({"a": format!("p{id}"), "b": tid, "type": "topic", "reason": format!("נושא מרכזי ב־{n} קבצים")}));
            }
            let top: Vec<i64> = app.db.with(|c| c.prepare("SELECT f.id FROM files f WHERE f.project_id=?1 ORDER BY (SELECT count(*) FROM edges WHERE a=f.id OR b=f.id) DESC LIMIT 5")?.query_map([id], |r| r.get(0))?.collect())?;
            ids.extend(top);
        }
        for r in app.db.rows("SELECT x.project_id a,y.project_id b,count(*) n FROM edges e JOIN files x ON x.id=e.a JOIN files y ON y.id=e.b WHERE x.project_id<y.project_id OR x.project_id>y.project_id GROUP BY min(x.project_id,y.project_id),max(x.project_id,y.project_id)", [])? {
            links.push(json!({"a": format!("p{}", r["a"]), "b": format!("p{}", r["b"]), "type": "cross", "reason": if r["n"] == 1 { "קשר אחד בין קבצי הפרויקטים".to_string() } else { format!("{} קשרים בין קבצי הפרויקטים", r["n"]) }}));
        }
        if ids.is_empty() {
            ids = app.db.with(|c| c.prepare("SELECT id FROM files f WHERE id IN (SELECT a FROM edges UNION SELECT b FROM edges) ORDER BY (SELECT count(*) FROM edges WHERE a=f.id OR b=f.id) DESC LIMIT 60")?.query_map([], |r| r.get(0))?.collect())?;
        }
    }
    let topic_ids: Vec<String> = nodes.iter().filter(|n| n["type"] == "topic").filter_map(|n| n["label"].as_str().map(String::from)).collect();
    for f in crate::dups::by_ids(app, &ids)? {
        let id = f["id"].as_i64().unwrap_or(0);
        nodes.push(json!({"id": format!("f{id}"), "type": "file", "label": f["name"], "kind": f["kind"], "ext": f["ext"], "path": f["path"], "ref": id, "project": f["project"]}));
        if let (Some(p), true) = (f["project_id"].as_i64(), file.is_none()) {
            links.push(json!({"a": format!("p{p}"), "b": format!("f{id}"), "type": "member", "reason": f["project_reason"]}));
        }
        for w in f["keywords"].as_str().unwrap_or("").split(' ').filter(|w| topic_ids.iter().any(|t| t == w)).take(2) {
            links.push(json!({"a": format!("f{id}"), "b": format!("t{w}"), "type": "topic", "reason": format!("עוסק ב\"{w}\"")}));
        }
    }
    let l = ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",");
    for e in app.db.rows(&format!("SELECT a,b,type,weight,reason FROM edges WHERE a IN ({l}) AND b IN ({l}) ORDER BY weight DESC LIMIT 400"), [])? {
        links.push(json!({"a": format!("f{}", e["a"]), "b": format!("f{}", e["b"]), "type": e["type"], "weight": e["weight"], "reason": e["reason"]}));
    }
    Ok(json!({"nodes": nodes, "links": links, "built": app.db.get("knowledge_built")}))
}

pub fn related(app: &App, id: i64) -> R<Vec<Value>> {
    app.db.rows("SELECT f.id,f.path,f.name,f.ext,f.kind,f.size,f.mtime,e.type,e.weight,e.reason FROM edges e JOIN files f ON f.id=CASE WHEN e.a=?1 THEN e.b ELSE e.a END WHERE e.a=?1 OR e.b=?1 ORDER BY e.weight DESC LIMIT 30", [id])
}

pub fn overview(app: &App) -> R<Value> {
    Ok(json!({
        "types": app.db.rows("SELECT type,count(*) n FROM edges GROUP BY type", [])?,
        "topics": topics(app, "WHERE ?1=0", 0, 40)?,
        "described": app.db.one::<i64>("SELECT count(*) FROM files WHERE caption IS NOT NULL", [])?,
        "content": app.db.one::<i64>("SELECT count(*) FROM files WHERE content_state=1", [])?,
        "errors": app.db.rows("SELECT content_error reason,count(*) n FROM files WHERE content_state=2 GROUP BY content_error ORDER BY n DESC LIMIT 6", [])?,
        "built": app.db.get("knowledge_built"),
        "memory": app.db.rows("SELECT id,text,ts FROM memory ORDER BY id DESC", [])?,
    }))
}

pub fn describe_line(p: &Value) -> String {
    let k = p["kinds"].as_array().map(|a| a.iter().take(4).map(|x| format!("{} {}", x["files"], kind_he(x["kind"].as_str().unwrap_or("")))).collect::<Vec<_>>().join(", ")).unwrap_or_default();
    format!("{} (מזהה {}): {} קבצים, {} – {}", p["name"].as_str().unwrap_or(""), p["id"], p["files"], fmt_size(p["bytes"].as_i64().unwrap_or(0)), k)
}
