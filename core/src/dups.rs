//! כפילויות, תמונות דומות, גרסאות, קבצים מיותרים והשוואת תיקיות.
use crate::{extract, text, util::*, App};
use rusqlite::params;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::Ordering::Relaxed;

/// מחשב טביעות תוכן רק לקבצים בעלי גודל זהה, ובשני שלבים כדי לחסוך קריאות דיסק.
pub fn find(app: &App) -> R<Value> {
    let v: Vec<(i64, String, i64, Option<String>)> = app.db.with(|c| {
        c.prepare("SELECT id,path,size,hash FROM files WHERE size>0 AND size IN (SELECT size FROM files WHERE size>0 GROUP BY size HAVING count(*)>1) ORDER BY size DESC")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect()
    })?;
    let total = v.len();
    let mut groups: HashMap<i64, Vec<(i64, String, Option<String>)>> = HashMap::new();
    for (id, p, s, h) in v {
        groups.entry(s).or_default().push((id, p, h));
    }
    let mut done = 0;
    for (size, g) in groups {
        if app.stopping.load(Relaxed) {
            break;
        }
        let n = g.len();
        let mut quick: HashMap<String, Vec<(i64, String, Option<String>)>> = HashMap::new();
        for x in g {
            if let Ok(q) = extract::quick_hash(&x.1, size) {
                quick.entry(q).or_default().push(x);
            }
        }
        let mut set = vec![];
        for (q, g) in quick.into_iter().filter(|g| g.1.len() > 1) {
            for (id, p, h) in g {
                if h.is_none() {
                    // קובץ קטן: הטביעה המהירה כבר מכסה את כולו
                    if let Ok(h) = if size <= 65536 { Ok(q.clone()) } else { extract::full_hash(&p) } {
                        set.push((id, h));
                    }
                }
            }
        }
        if !set.is_empty() {
            app.db.tx(|c| {
                for (id, h) in &set {
                    c.prepare_cached("UPDATE files SET hash=?1 WHERE id=?2")?.execute(params![h, id])?;
                }
                Ok(())
            })?;
        }
        done += n;
        app.progress("dups", done, total);
    }
    app.db.set("dups_scanned", &now().into())?;
    app.progress("dups", total, total);
    totals(app)
}

pub fn totals(app: &App) -> R<Value> {
    let r = app.db.row("SELECT count(*) groups,coalesce(sum(n-1),0) files,coalesce(sum((n-1)*size),0) bytes FROM (SELECT count(*) n,size FROM files WHERE hash IS NOT NULL GROUP BY hash HAVING n>1)", [])?;
    let mut r = r.unwrap_or_default();
    r["scanned"] = app.db.get("dups_scanned").unwrap_or(Value::Null);
    Ok(r)
}

/// העותק שכדאי לשמור: לא בהורדות, שם נקי, נתיב בפרויקט, ותיק יותר.
fn keep_score(app: &App, f: &Value) -> i64 {
    let p = f["path"].as_str().unwrap_or("");
    let mut s = 0;
    if app.known_folders().iter().any(|k| (k.0 == "downloads" || k.0 == "desktop") && is_within(p, &k.2)) {
        s -= 40;
    }
    let st = stem_of(f["name"].as_str().unwrap_or(""));
    if text::version_base(&st).0 != text::tokens(&st).join(" ") {
        s -= 30;
    }
    if !f["project_id"].is_null() {
        s += 30;
    }
    s - (p.matches(std::path::MAIN_SEPARATOR).count() as i64)
}

pub fn groups(app: &App, folder: Option<&str>, limit: i64) -> R<Vec<Value>> {
    let hs: Vec<(String, i64, i64)> = app.db.with(|c| {
        c.prepare("SELECT hash,size,count(*) n FROM files WHERE hash IS NOT NULL GROUP BY hash HAVING n>1 ORDER BY (n-1)*size DESC LIMIT ?1")?.query_map([if folder.is_some() { 5000 } else { limit }], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect()
    })?;
    let mut out = vec![];
    for (h, size, n) in hs {
        let mut f = app.db.rows("SELECT id,path,name,dir,ext,kind,size,mtime,project_id FROM files WHERE hash=?1 ORDER BY mtime", [&h])?;
        if let Some(d) = folder {
            if !f.iter().any(|x| is_within(x["path"].as_str().unwrap_or(""), d)) {
                continue;
            }
        }
        let best = (0..f.len()).max_by_key(|i| (keep_score(app, &f[*i]), std::cmp::Reverse(*i))).unwrap_or(0);
        for (i, x) in f.iter_mut().enumerate() {
            x["keep"] = (i == best).into();
        }
        out.push(json!({"size": size, "count": n, "waste": (n - 1) * size, "files": f}));
        if out.len() as i64 >= limit {
            break;
        }
    }
    Ok(out)
}

pub fn similar_images(app: &App) -> R<Vec<Value>> {
    let v: Vec<(i64, u64, Option<String>)> = app.db.with(|c| {
        c.prepare("SELECT id,phash,hash FROM files WHERE phash IS NOT NULL AND phash<>0 ORDER BY mtime DESC LIMIT 20000")?.query_map([], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as u64, r.get(2)?)))?.collect()
    })?;
    let mut used = vec![false; v.len()];
    let mut out = vec![];
    for i in 0..v.len() {
        if used[i] {
            continue;
        }
        let mut g = vec![v[i].0];
        for j in i + 1..v.len() {
            if !used[j] && (v[i].1 ^ v[j].1).count_ones() <= 5 && !(v[i].2.is_some() && v[i].2 == v[j].2) {
                used[j] = true;
                g.push(v[j].0);
            }
        }
        if g.len() > 1 {
            let mut f = by_ids(app, &g)?;
            f.sort_by_key(|x| std::cmp::Reverse(x["size"].as_i64()));
            if let Some(x) = f.first_mut() {
                x["keep"] = true.into();
            }
            out.push(json!({"count": f.len(), "files": f}));
            if out.len() >= 200 {
                break;
            }
        }
    }
    Ok(out)
}

pub fn by_ids(app: &App, ids: &[i64]) -> R<Vec<Value>> {
    let l = ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",");
    app.db.rows(&format!("SELECT {} FROM files f WHERE f.id IN ({l})", crate::search::COLS), [])
}

/// משפחות גרסאות: אותו בסיס שם ואותה סיומת, עם סימן גרסה אחד לפחות.
pub fn versions(app: &App, folder: Option<&str>) -> R<Vec<Value>> {
    let (lo, hi) = folder.map(range_of).unwrap_or((String::new(), "\u{10FFFF}".into()));
    let v: Vec<(i64, String, String, String)> = app.db.with(|c| {
        c.prepare("SELECT id,name,ext,dir FROM files WHERE path>=?1 AND path<?2 AND kind IN ('document','spreadsheet','presentation','image','design','archive','video')")?.query_map([lo, hi], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect()
    })?;
    let mut m: HashMap<(String, String), Vec<(i64, i64, bool)>> = HashMap::new();
    for (id, name, ext, _) in v {
        let st = stem_of(&name);
        let (b, n) = text::version_base(&st);
        if b.chars().count() >= 3 {
            let marked = b != text::tokens(&st).join(" ");
            m.entry((b, ext)).or_default().push((id, n, marked));
        }
    }
    let mut out = vec![];
    for ((base, ext), g) in m {
        if g.len() < 2 || !g.iter().any(|x| x.2) {
            continue;
        }
        let ids: Vec<i64> = g.iter().take(60).map(|x| x.0).collect();
        let mut f = by_ids(app, &ids)?;
        f.sort_by_key(|x| std::cmp::Reverse(x["mtime"].as_i64()));
        if let Some(x) = f.first_mut() {
            x["latest"] = true.into();
            x["keep"] = true.into();
        }
        let last = f[0]["mtime"].as_i64().unwrap_or(0);
        out.push(json!({"base": base, "ext": ext, "count": f.len(), "last": last, "files": f}));
    }
    out.sort_by_key(|g| std::cmp::Reverse(g["last"].as_i64()));
    out.truncate(300);
    Ok(out)
}

/// מועמדים לפינוי, כל אחד עם נימוק.
pub fn unneeded(app: &App) -> R<Vec<Value>> {
    let old = now() - 60 * 86400;
    let mut out = vec![];
    let dl = app.known_folders().into_iter().find(|k| k.0 == "downloads").map(|k| k.2).unwrap_or_default();
    let (lo, hi) = range_of(&dl);
    let c = "id,path,name,dir,ext,kind,size,mtime";
    for (why, sql) in [
        ("קובץ התקנה ישן בתיקיית ההורדות", format!("SELECT {c} FROM files WHERE path>=?1 AND path<?2 AND ext IN ('exe','msi','msix','appx') AND mtime<?3 ORDER BY size DESC LIMIT 200")),
        ("קובץ ריק", format!("SELECT {c} FROM files WHERE size=0 AND name NOT LIKE '.%' AND name NOT LIKE '\\_\\_%' ESCAPE '\\' AND kind<>'code' AND ?1=?1 AND ?2=?2 AND ?3=?3 LIMIT 200")),
        ("קובץ גיבוי או זמני של תוכנה", format!("SELECT {c} FROM files WHERE ext IN ('bak','old','dmp','chk','gid') AND mtime<?3 AND ?1=?1 AND ?2=?2 ORDER BY size DESC LIMIT 200")),
    ] {
        for mut r in app.db.rows(&sql, params![lo, hi, old])? {
            r["why"] = why.into();
            out.push(r);
        }
    }
    // ארכיון שכבר חולץ: תיקייה באותו שם לצידו
    for mut r in app.db.rows(&format!("SELECT {c} FROM files WHERE ext IN ('zip','rar','7z') ORDER BY size DESC LIMIT 1000"), [])? {
        let p = r["path"].as_str().unwrap_or("");
        if std::path::Path::new(&join(&parent_of(p), &stem_of(&name_of(p)))).is_dir() {
            r["why"] = "ארכיון שכבר חולץ לתיקייה לצידו".into();
            out.push(r);
        }
    }
    Ok(out)
}

fn tree(root: &str) -> R<HashMap<String, (i64, i64, String)>> {
    let mut m = HashMap::new();
    let mut st = vec![root.to_string()];
    std::fs::read_dir(root).map_err(|e| format!("{root}: {}", io_he(&e)))?;
    while let Some(d) = st.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let Ok(md) = e.metadata() else { continue };
            let p = e.path().to_string_lossy().to_string();
            if md.file_type().is_symlink() {
                continue;
            }
            if md.is_dir() {
                st.push(p);
            } else {
                let rel = p[dir_prefix(root).len()..].to_string();
                m.insert(path_key(&rel), (md.len() as i64, mtime_of(&md), p));
            }
            if m.len() > 200_000 {
                return Err("התיקייה גדולה מדי להשוואה (מעל 200,000 קבצים)".into());
            }
        }
    }
    Ok(m)
}

pub fn compare(app: &App, a: &str, b: &str) -> R<Value> {
    let (a, b) = (crate::search::resolve_folder(app, a), crate::search::resolve_folder(app, b));
    if same_path(&a, &b) {
        return Err("נבחרה אותה תיקייה פעמיים".into());
    }
    let (ta, tb) = (tree(&a)?, tree(&b)?);
    let (mut only_a, mut only_b, mut diff, mut same) = (vec![], vec![], vec![], 0);
    let rel = |p: &str, r: &str| p[dir_prefix(r).len()..].to_string();
    for (k, (s, m, p)) in &ta {
        match tb.get(k) {
            None => only_a.push(json!({"rel": rel(p, &a), "path": p, "size": s, "mtime": m, "name": name_of(p)})),
            Some((s2, m2, p2)) => {
                let eq = s == s2 && (m == m2 || extract::full_hash(p).ok() == extract::full_hash(p2).ok());
                if eq {
                    same += 1;
                } else {
                    diff.push(json!({"rel": rel(p, &a), "path": p, "other": p2, "size": s, "size_b": s2, "mtime": m, "mtime_b": m2, "newer": if m > m2 { "a" } else { "b" }, "name": name_of(p)}));
                }
            }
        }
    }
    for (k, (s, m, p)) in &tb {
        if !ta.contains_key(k) {
            only_b.push(json!({"rel": rel(p, &b), "path": p, "size": s, "mtime": m, "name": name_of(p)}));
        }
    }
    for v in [&mut only_a, &mut only_b, &mut diff] {
        v.sort_by_key(|x| x["rel"].as_str().unwrap_or("").to_lowercase());
    }
    Ok(json!({"a": a, "b": b, "only_a": only_a, "only_b": only_b, "different": diff, "same": same}))
}
