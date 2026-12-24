//! ניהול אוטומציות: הפעלה לפי אירועי קבצים או לוח זמנים.
use crate::{flow, search, util::*, App};
use chrono::{Datelike, Duration, Local, NaiveTime, TimeZone};
use rusqlite::params;
use serde_json::{json, Value};
use std::sync::Arc;

fn folders(spec: &Value) -> Vec<String> {
    let t = &spec["trigger"];
    t["folders"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

/// מועד הריצה הבא של אוטומציה מתוזמנת.
pub fn next_run(spec: &Value, from: i64) -> Option<i64> {
    let t = &spec["trigger"];
    if t["type"] != "schedule" {
        return None;
    }
    let every = t["every"].as_str().unwrap_or("day");
    if every == "hour" {
        return Some(from + 3600 * t["interval"].as_i64().unwrap_or(1).clamp(1, 24));
    }
    let time = NaiveTime::parse_from_str(t["time"].as_str().unwrap_or("09:00"), "%H:%M").unwrap_or(NaiveTime::from_hms_opt(9, 0, 0)?);
    let start = local(from);
    for i in 0..400 {
        let d = (start + Duration::days(i)).date_naive();
        let ok = match every {
            "week" => d.weekday().num_days_from_sunday() as i64 == t["weekday"].as_i64().unwrap_or(0),
            "month" => d.day() as i64 == t["day"].as_i64().unwrap_or(1).clamp(1, 28),
            _ => true,
        };
        if ok {
            // שעה שאינה קיימת בגלל מעבר שעון נדחית ליום הבא
            if let Some(x) = Local.from_local_datetime(&d.and_time(time)).earliest() {
                if x.timestamp() > from {
                    return Some(x.timestamp());
                }
            }
        }
    }
    None
}

pub fn save(app: &App, id: Option<i64>, a: &Value) -> R<i64> {
    let name = a["name"].as_str().unwrap_or("").trim().to_string();
    if name.is_empty() {
        return Err("יש להזין שם לאוטומציה".into());
    }
    let mut spec = a["spec"].clone();
    let ty = spec["trigger"]["type"].as_str().unwrap_or("").to_string();
    if !["new_file", "changed_file", "schedule", "drive", "manual"].contains(&ty.as_str()) {
        return Err("סוג ההפעלה חייב להיות new_file, changed_file, schedule, drive או manual".into());
    }
    flow::validate(&spec["steps"])?;
    flow::check_conds(&spec["conditions"])?;
    flow::check_conds(&spec["exceptions"])?;
    if spec["approval"] != "auto" {
        spec["approval"] = "ask".into();
    }
    if ty.ends_with("_file") {
        let f: Vec<String> = folders(&spec).iter().map(|x| search::resolve_folder(app, x)).collect();
        if f.is_empty() {
            return Err("יש לבחור לפחות תיקייה אחת למעקב".into());
        }
        for x in &f {
            if a["import"] == true {
                continue;
            }
            if !std::path::Path::new(x).is_dir() {
                return Err(format!("התיקייה {x} לא נמצאה"));
            }
            if crate::scan::root_of(app, x).is_none() {
                app.add_root(x)?;
            }
        }
        spec["trigger"]["folders"] = json!(f);
    } else {
        let first = spec["steps"][0]["type"].as_str().unwrap_or("");
        if !["source", "backup", "duplicates", "versions", "missing", "stats", "script", "notify"].contains(&first) {
            return Err("אוטומציה מתוזמנת, ידנית או לפי כונן חייבת להתחיל בשלב source, backup, duplicates, versions, missing, stats או script".into());
        }
    }
    let next = next_run(&spec, now());
    let d = a["description"].as_str().unwrap_or("");
    let id = match id {
        Some(i) => {
            app.db.exec("UPDATE automations SET name=?1,description=?2,spec=?3,next_run=?4 WHERE id=?5", params![name, d, spec.to_string(), next, i])?;
            i
        }
        None => app.db.insert("INSERT INTO automations(name,description,spec,enabled,created,next_run) VALUES(?1,?2,?3,?6,?4,?5)", params![name, d, spec.to_string(), now(), if a["import"] == true { None } else { next }, a["import"] != true])?,
    };
    app.emit("automations", json!({}));
    Ok(id)
}

pub fn list(app: &App) -> R<Vec<Value>> {
    app.db.rows(
        "SELECT a.*,(SELECT count(*) FROM runs r WHERE r.kind='automation' AND r.owner_id=a.id) runs,(SELECT count(*) FROM runs r WHERE r.kind='automation' AND r.owner_id=a.id AND r.status='ok') ok_runs,(SELECT count(*) FROM runs r WHERE r.kind='automation' AND r.owner_id=a.id AND r.status IN ('failed','partial')) bad_runs,(SELECT status FROM runs r WHERE r.kind='automation' AND r.owner_id=a.id ORDER BY r.id DESC LIMIT 1) last_status,(SELECT summary FROM runs r WHERE r.kind='automation' AND r.owner_id=a.id ORDER BY r.id DESC LIMIT 1) last_summary FROM automations a ORDER BY a.id DESC",
        [],
    )
}

/// מפעיל את השלבים בזיכרון; הפעולות עצמן נאספות ואינן מבוצעות כאן.
fn exec(app: &Arc<App>, name: &str, spec: &Value, paths: &[String], drive: Option<&str>) -> (flow::Run, R<()>) {
    let mut r = flow::Run::new(app.clone(), name);
    let ty = spec["trigger"]["type"].as_str().unwrap_or("").to_string();
    let res = (|| {
        let mut steps = spec["steps"].as_array().cloned().unwrap_or_default();
        if ty == "drive" {
            // בהפעלה ידנית: הכונן המתאים שמחובר כעת
            let d = match drive {
                Some(d) => d.to_string(),
                None => search::drives().iter().find(|d| drive_fits(spec, d)).and_then(|d| d["path"].as_str().map(String::from)).ok_or("הכונן אינו מחובר כעת")?,
            };
            steps = flow::subst(&json!(steps), &json!({"drive": d.trim_end_matches(['\\', '/'])})).as_array().cloned().unwrap_or_default();
        }
        if ty.ends_with("_file") {
            if paths.is_empty() {
                // הרצה ידנית: כל מה שנמצא כעת בתיקיות המעקב
                let rec = spec["trigger"]["recursive"] == true;
                for f in folders(spec) {
                    let q = search::Query { folder: Some(search::resolve_folder(app, &f)), recursive: Some(rec), limit: Some(5000), ..Default::default() };
                    let v = search::search(app, &q)?;
                    r.load(&v["items"].as_array().into_iter().flatten().filter_map(|x| x["path"].as_str().map(String::from)).collect::<Vec<_>>())?;
                }
            } else {
                r.load(paths)?;
            }
            r.filter(&spec["conditions"], spec["match"] == "any", false);
            r.filter(&spec["exceptions"], true, true);
            if r.items.is_empty() {
                return Ok(());
            }
            r.steps(&steps)
        } else {
            // תנאים וחריגים חלים מיד לאחר בחירת הקבצים
            for (i, s) in steps.iter().enumerate() {
                r.steps(std::slice::from_ref(s))?;
                if i == 0 && s["type"] == "source" {
                    r.filter(&spec["conditions"], spec["match"] == "any", false);
                    r.filter(&spec["exceptions"], true, true);
                }
            }
            Ok(())
        }
    })();
    (r, res)
}

/// ניסיון: מה האוטומציה הייתה עושה עכשיו, בלי לשנות דבר.
pub fn dry(app: &Arc<App>, a: &Value) -> R<Value> {
    let spec = &a["spec"];
    flow::validate(&spec["steps"])?;
    flow::check_conds(&spec["conditions"])?;
    flow::check_conds(&spec["exceptions"])?;
    let (r, res) = exec(app, a["name"].as_str().unwrap_or(""), spec, &[], None);
    Ok(flow::dry(r, res))
}

pub fn toggle(app: &App, id: i64, on: bool) -> R<()> {
    let a = app.db.row("SELECT spec FROM automations WHERE id=?1", [id])?.ok_or("האוטומציה לא נמצאה")?;
    let spec = &a["spec"];
    if on && spec["trigger"]["type"].as_str().unwrap_or("").ends_with("_file") {
        for x in folders(spec) {
            if !std::path::Path::new(&x).is_dir() {
                return Err(format!("התיקייה {x} לא נמצאה. יש לערוך את האוטומציה ולבחור תיקייה"));
            }
            if crate::scan::root_of(app, &x).is_none() {
                app.add_root(&x)?;
            }
        }
    }
    app.db.exec("UPDATE automations SET enabled=?1,next_run=?2 WHERE id=?3", params![on, next_run(spec, now()), id])?;
    app.emit("automations", json!({}));
    Ok(())
}

fn drive_fits(spec: &Value, d: &Value) -> bool {
    let want = spec["trigger"]["drive"].as_str().unwrap_or("").trim().to_lowercase();
    if want.is_empty() {
        return d["place"] == "usb";
    }
    let (n, p) = (d["name"].as_str().unwrap_or("").to_lowercase(), d["path"].as_str().unwrap_or("").to_lowercase());
    n.contains(&want) || p.trim_end_matches(['\\', '/']) == want.trim_end_matches(['\\', '/'])
}

fn check_drives(app: &Arc<App>, autos: &[Value]) {
    let is = search::drive_letters();
    let was = app.drives.lock().unwrap().replace(is.clone());
    let Some(was) = was else { return };
    let new: Vec<&String> = is.iter().filter(|d| !was.contains(d)).collect();
    if new.is_empty() || !autos.iter().any(|a| a["spec"]["trigger"]["type"] == "drive") {
        return;
    }
    // Windows זקוק לרגע עד ששם הכונן זמין
    std::thread::sleep(std::time::Duration::from_secs(2));
    for d in search::drives().iter().filter(|d| new.iter().any(|n| d["path"] == n.as_str())) {
        for a in autos.iter().filter(|a| a["spec"]["trigger"]["type"] == "drive" && drive_fits(&a["spec"], d)) {
            if let Err(e) = run_with(app, a["id"].as_i64().unwrap_or(0), &format!("חובר {}", d["name"].as_str().unwrap_or("כונן")), &[], d["path"].as_str(), None) {
                app.emit("error", json!({"text": e}));
            }
        }
    }
}

/* ---------- ייצוא וייבוא ---------- */
/// נתיבים אישיים מוחלפים בשמות כלליים, כדי שהקובץ יתאים גם למחשב אחר.
fn general(app: &App, v: &Value) -> Value {
    match v {
        Value::String(s) if is_abs(s) => app.known_folders().iter().find(|k| is_within(s, &k.2)).map(|k| format!("{}{}", k.0, s[k.2.len()..].replace('\\', "/"))).unwrap_or(s.clone()).into(),
        Value::Array(a) => a.iter().map(|x| general(app, x)).collect::<Vec<_>>().into(),
        Value::Object(o) => o.iter().map(|(k, x)| (k.clone(), if k == "code" { x.clone() } else { general(app, x) })).collect::<serde_json::Map<_, _>>().into(),
        v => v.clone(),
    }
}
pub fn pack(app: &App, autos: &[i64], tools: &[i64]) -> R<String> {
    let mut l = vec![];
    for (t, ids) in [("automations", autos), ("tools", tools)] {
        for i in ids {
            let mut r = app.db.row(&format!("SELECT * FROM {t} WHERE id=?1"), [i])?.ok_or("הפריט לא נמצא")?;
            let mut o = json!({"type": if t == "tools" { "tool" } else { "automation" }});
            for k in ["name", "description", "mode", "spec"] {
                if !r[k].is_null() {
                    o[k] = general(app, &r[k].take());
                }
            }
            l.push(o);
        }
    }
    if l.is_empty() {
        return Err("לא נבחר מה לייצא".into());
    }
    serde_json::to_string_pretty(&json!({"sadrana": 1, "items": l})).es()
}
pub fn unpack(app: &App, path: &str, pick: Option<&[usize]>) -> R<Value> {
    if std::fs::metadata(path).map_err(|e| io_he(&e))?.len() > 5 << 20 {
        return Err("הקובץ גדול מדי".into());
    }
    let v: Value = serde_json::from_slice(&std::fs::read(path).map_err(|e| io_he(&e))?).map_err(|_| "זה אינו קובץ אוטומציות של סדרנא".to_string())?;
    if v["sadrana"] != 1 {
        return Err("זה אינו קובץ אוטומציות של סדרנא".into());
    }
    let items = v["items"].as_array().cloned().unwrap_or_default();
    let Some(pick) = pick else { return Ok(json!({"items": items})) };
    let (mut n, mut errors) = (0, vec![]);
    for (i, x) in items.iter().enumerate().filter(|x| pick.contains(&x.0)) {
        let _ = i;
        let mut x = x.clone();
        x["import"] = true.into();
        // אישור מראש אינו עובר עם הקובץ: כל פעולה תוצג תחילה לאישור
        if x["type"] == "automation" {
            x["spec"]["approval"] = "ask".into();
            x["spec"]["allow_delete"] = false.into();
        }
        match if x["type"] == "tool" { flow::save_tool(app, None, &x) } else { save(app, None, &x) } {
            Ok(_) => n += 1,
            Err(e) => errors.push(format!("{}: {e}", x["name"].as_str().unwrap_or(""))),
        }
    }
    app.emit("automations", json!({}));
    app.emit("tools", json!({}));
    Ok(json!({"added": n, "errors": errors}))
}

pub fn run(app: &Arc<App>, id: i64, trigger: &str, paths: &[String], conv: Option<i64>) -> R<flow::Done> {
    run_with(app, id, trigger, paths, None, conv)
}
fn run_with(app: &Arc<App>, id: i64, trigger: &str, paths: &[String], drive: Option<&str>, conv: Option<i64>) -> R<flow::Done> {
    let _g = app.auto_lock.lock().unwrap_or_else(|e| e.into_inner());
    let a = app.db.row("SELECT * FROM automations WHERE id=?1", [id])?.ok_or("האוטומציה לא נמצאה")?;
    let spec = &a["spec"];
    let (ts, t0) = (now(), std::time::Instant::now());
    let (r, res) = exec(app, a["name"].as_str().unwrap_or(""), spec, paths, drive);
    let deletes = r.ops.iter().any(|o| o.op == "trash");
    let auto = spec["approval"] == "auto" && (!deletes || spec["allow_delete"] == true);
    app.db.exec("UPDATE automations SET last_run=?1,next_run=?2 WHERE id=?3", params![ts, next_run(spec, now()), id])?;
    flow::finish(r, res, "automation", id, trigger, ts, t0.elapsed().as_millis() as i64, auto, conv)
}

/// פעימת המתזמן: אירועי קבצים, לוחות זמנים ומשימות תקופתיות.
pub fn tick(app: &Arc<App>) {
    let ev = std::mem::take(&mut *app.file_events.lock().unwrap());
    let paused = app.db.get("automations_paused").is_some_and(|v| v == true);
    if paused {
        return;
    }
    let autos = app.db.rows("SELECT id,spec,next_run FROM automations WHERE enabled=1", []).unwrap_or_default();
    check_drives(app, &autos);
    if !ev.is_empty() {
        for a in &autos {
            let (id, spec) = (a["id"].as_i64().unwrap_or(0), &a["spec"]);
            let ty = spec["trigger"]["type"].as_str().unwrap_or("");
            let dirs = folders(spec);
            let rec = spec["trigger"]["recursive"] == true;
            let mut p: Vec<String> = ev
                .iter()
                .filter(|(k, p)| (k == "new" && ty.ends_with("_file") || k == "changed" && ty == "changed_file") && dirs.iter().any(|d| if rec { is_within(p, d) } else { same_path(&parent_of(p), d) }))
                .map(|x| x.1.clone())
                .collect();
            p.sort();
            p.dedup();
            // כל גרסה של קובץ מטופלת פעם אחת בלבד
            p.retain(|x| {
                let Ok(md) = std::fs::metadata(x) else { return false };
                app.db.exec("INSERT INTO seen(automation_id,path,mtime) VALUES(?1,?2,?3) ON CONFLICT(automation_id,path) DO UPDATE SET mtime=excluded.mtime WHERE mtime<>excluded.mtime", params![id, x, mtime_of(&md)]).unwrap_or(0) > 0
            });
            if !p.is_empty() {
                let t = if p.len() == 1 { format!("קובץ חדש: {}", name_of(&p[0])) } else { format!("{} קבצים חדשים", p.len()) };
                if let Err(e) = run(app, id, &t, &p, None) {
                    app.emit("error", json!({"text": e}));
                }
            }
        }
    }
    for a in &autos {
        if let Some(n) = a["next_run"].as_i64() {
            if n <= now() {
                let late = now() - n > 3600;
                if let Err(e) = run(app, a["id"].as_i64().unwrap_or(0), if late { "מתוזמן (הושלם לאחר שהמחשב היה כבוי)" } else { "מתוזמן" }, &[], None) {
                    app.emit("error", json!({"text": e}));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn schedule() {
        let f = Local.with_ymd_and_hms(2026, 12, 23, 10, 0, 0).unwrap().timestamp();
        let n = |t: Value| local(next_run(&json!({"trigger": t}), f).unwrap()).format("%Y-%m-%d %H:%M").to_string();
        assert_eq!(n(json!({"type": "schedule", "every": "day", "time": "09:30"})), "2026-12-24 09:30");
        assert_eq!(n(json!({"type": "schedule", "every": "day", "time": "11:00"})), "2026-12-23 11:00");
        assert_eq!(n(json!({"type": "schedule", "every": "week", "weekday": 0, "time": "08:00"})), "2026-12-27 08:00");
        assert_eq!(n(json!({"type": "schedule", "every": "month", "day": 1, "time": "08:00"})), "2027-01-01 08:00");
        assert!(next_run(&json!({"trigger": {"type": "new_file"}}), f).is_none());
    }
}
