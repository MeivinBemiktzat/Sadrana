//! שער הפקודות של הממשק.
use crate::{agent, ai, automations, backup, dups, extract, flow, kinds, local, media, ops, pdf, platform, projects, reports, safe, scan, search, sheet, tasks, update, util::*, App};
use rusqlite::params;
use serde_json::{json, Value};
use std::sync::Arc;

pub trait Shell: Send + Sync {
    fn open(&self, path: &str) -> R<()>;
    fn reveal(&self, path: &str) -> R<()>;
    fn url(&self, url: &str) -> R<()>;
    fn autostart(&self, on: Option<bool>) -> R<bool>;
    /// החלת הגדרה שנוגעת למערכת ההפעלה: קיצור מקשים, תפריט ימני, ערכת צבעים
    fn apply(&self, _key: &str, _value: &Value) -> R<()> {
        Ok(())
    }
    /// הפעלת קובץ התקנה שאומת, וסגירת התוכנה
    fn install(&self, path: &str, silent: bool) -> R<()>;
    /// סגירת חלון החיפוש המהיר, או מעבר ממנו לחלון הראשי
    fn quick(&self, _open_main: bool) {}
    /// מה המעטפת תומכת בו, ומצב ההרשאות שלה
    fn features(&self) -> Value {
        json!({})
    }
    /// פעולה ייחודית למערכת, כמו בקשת הרשאה
    fn command(&self, _name: &str) -> R<Value> {
        Err("הפעולה אינה זמינה במערכת הזו".into())
    }
    /// הקלטה מהמיקרופון. start מתחיל, stop מחזיר את ההקלטה וסוגה, cancel מבטל
    fn record(&self, _op: &str) -> R<Option<(Vec<u8>, String)>> {
        Err("ההקלטה אינה זמינה במערכת הזו".into())
    }
}

pub struct Reply {
    pub status: u16,
    pub mime: String,
    pub body: Vec<u8>,
}

const SETTINGS: &[&str] = &["model", "exclude", "ai_private", "ai_content", "semantic_cloud", "notifications", "automations_paused", "keep_tray", "onboarded", "minimized_notice", "theme", "accent", "font_size", "home_cards", "tour_done", "lang", "ocr_engine", "ocr_auto", "transcribe_auto", "voice", "hotkey", "context_menu", "lock_idle", "limit_day", "limit_month", "sensitive_scan", "update_check", "ai_source", "local_ctx", "local_unload"];
/// הגדרות מראה בלבד, שמותר למסך הנעילה להכיר.
const LOOK: &[&str] = &["theme", "accent", "font_size", "lang"];

pub fn handle(app: &Arc<App>, sh: &dyn Shell, path: &str, body: &[u8]) -> Reply {
    let locked = app.locked.load(std::sync::atomic::Ordering::Relaxed);
    if let Some(q) = path.strip_prefix("/thumb/") {
        if locked {
            return Reply { status: 403, mime: "text/plain".into(), body: vec![] };
        }
        // הנתיב מקודד hex כדי להימנע מבעיות קידוד בכתובת
        let (hex, side) = q.split_once('/').unwrap_or((q, "240"));
        let p = (0..hex.len() / 2).filter_map(|i| u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok()).collect::<Vec<_>>();
        let r = extract::thumbnail(&app.data.join("thumbs"), &String::from_utf8_lossy(&p), side.parse().unwrap_or(240).clamp(48, 1600));
        return match r {
            Ok(b) => Reply { status: 200, mime: "image/jpeg".into(), body: b },
            Err(_) => Reply { status: 404, mime: "text/plain".into(), body: vec![] },
        };
    }
    let r = match path.strip_prefix("/api/") {
        Some(c) => {
            let a: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| if locked { cmd_locked(app, sh, c, &a) } else { cmd(app, sh, c, &a) })).unwrap_or_else(|_| Err("אירעה תקלה פנימית. הפעולה לא הושלמה".into()))
        }
        None => Err("לא נמצא".into()),
    };
    let v = match r {
        Ok(v) => json!({"ok": v}),
        Err(e) => json!({"error": e}),
    };
    Reply { status: 200, mime: "application/json".into(), body: v.to_string().into_bytes() }
}

fn bg(app: &Arc<App>, name: &'static str, f: impl FnOnce(&Arc<App>) -> R<Value> + Send + 'static) -> R<Value> {
    if !app.running.lock().unwrap().insert(name) {
        return Err("הפעולה כבר מתבצעת".into());
    }
    let a = app.clone();
    std::thread::spawn(move || {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&a))).unwrap_or_else(|_| Err("אירעה תקלה פנימית".into()));
        a.running.lock().unwrap().remove(name);
        a.emit("job", match r {
            Ok(v) => json!({"name": name, "result": v}),
            Err(e) => json!({"name": name, "error": e}),
        });
    });
    Ok(json!({"started": true}))
}

/// כל עוד סדרנא נעולה, הממשק מקבל רק את מסך הסיסמה.
fn cmd_locked(app: &Arc<App>, sh: &dyn Shell, c: &str, a: &Value) -> R<Value> {
    match c {
        "poll" => {
            let mut v = app.poll(a["since"].as_u64().unwrap_or(0));
            if let Some(e) = v["events"].as_array_mut() {
                e.retain(|e| e["type"] == "settings" || e["type"] == "lock");
            }
            Ok(v)
        }
        "boot" => Ok(json!({"locked": true, "version": env!("CARGO_PKG_VERSION"), "settings": LOOK.iter().map(|k| (k.to_string(), app.db.get(k).unwrap_or(Value::Null))).collect::<serde_json::Map<_, _>>()})),
        "unlock" => safe::unlock(app, a["password"].as_str().unwrap_or("")).map(|_| json!({})),
        "quick_close" => {
            sh.quick(false);
            Ok(json!({}))
        }
        _ => Err("סדרנא נעולה".into()),
    }
}

fn cmd(app: &Arc<App>, sh: &dyn Shell, c: &str, a: &Value) -> R<Value> {
    let s = |k: &str| a[k].as_str().unwrap_or("").to_string();
    let id = || a["id"].as_i64().ok_or("חסר מזהה".to_string());
    let oid = a["id"].as_i64();
    let ok = Ok(json!({}));
    let paths = || -> Vec<String> { a["paths"].as_array().map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default() };
    match c {
        "poll" => Ok(app.poll(a["since"].as_u64().unwrap_or(0))),
        "boot" => {
            let mut set = serde_json::Map::new();
            for k in SETTINGS {
                set.insert(k.to_string(), app.db.get(k).unwrap_or(Value::Null));
            }
            Ok(json!({
                "version": env!("CARGO_PKG_VERSION"), "settings": set, "has_key": ai::key(app).is_some(), "os": platform::OS, "os_name": platform::NAME, "features": sh.features(), "local": local::view(app), "ai_ready": ai::ready(app), "models": ai::models_view(app),
                "kinds": kinds::KINDS.iter().map(|k| json!({"id": k.0, "label": k.1})).chain([json!({"id": "other", "label": "אחר"})]).collect::<Vec<_>>(),
                "steps": flow::STEPS.iter().map(|x| x.0).collect::<Vec<_>>(), "places": search::places(app), "roots": app.db.rows("SELECT * FROM roots ORDER BY path", [])?,
                "index": &*app.index.lock().unwrap(), "pending": app.db.one::<i64>("SELECT count(*) FROM plans WHERE status='pending'", [])?, "sep": std::path::MAIN_SEPARATOR.to_string(),
                "usage": ai::usage(app), "update": update::state(app), "has_lock": safe::has_lock(app), "ocr_local": app.ocr.lock().unwrap().is_some(), "saved": app.db.rows("SELECT id,kind,name,data FROM saved ORDER BY id", [])?,
                "autostart": sh.autostart(None).unwrap_or(false), "data": app.data.to_string_lossy(), "db_size": std::fs::metadata(app.data.join("sadrana.db")).map(|m| m.len()).unwrap_or(0),
            }))
        }
        "home" => {
            let mut v = reports::summary(app)?;
            v["recent"] = app.db.rows("SELECT id,path,name,ext,kind,size,mtime,first_seen FROM files WHERE kind NOT IN ('other','code','font') ORDER BY max(mtime,first_seen) DESC LIMIT 8", [])?.into();
            v["project_list"] = projects::list(app)?.into_iter().take(6).collect::<Vec<_>>().into();
            v["runs"] = app.db.rows("SELECT r.id,r.ts,r.status,r.summary,r.owner_id,a.name FROM runs r JOIN automations a ON a.id=r.owner_id WHERE r.kind='automation' ORDER BY r.id DESC LIMIT 6", [])?.into();
            v["plans"] = app.db.rows("SELECT id,title,reason,origin,created FROM plans WHERE status='pending' ORDER BY id DESC LIMIT 6", [])?.into();
            v["tasks"] = tasks::list(app, None)?.into_iter().filter(|t| t["done"].is_null()).take(8).collect::<Vec<_>>().into();
            v["trend"] = app.db.rows("SELECT day,files,bytes FROM snapshots ORDER BY day DESC LIMIT 30", [])?.into();
            Ok(v)
        }
        "setting" => {
            let k = s("key");
            if !SETTINGS.contains(&k.as_str()) {
                return Err("הגדרה לא מוכרת".into());
            }
            let v = if matches!(k.as_str(), "exclude" | "ai_private") { json!(a["value"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).map(|p| search::resolve_folder(app, p)).collect::<Vec<_>>()) } else { a["value"].clone() };
            // הגדרה שמערכת ההפעלה סירבה לה אינה נשמרת כאילו הצליחה
            sh.apply(&k, &v)?;
            if k == "ai_source" && v == "local" && !local::ready(app) {
                return Err("יש לבחור קודם קובץ מודל מקומי".into());
            }
            app.db.set(&k, &v)?;
            if k == "ai_source" || k == "local_ctx" {
                std::thread::spawn(local::stop);
            }
            if k == "sensitive_scan" && v == true {
                let _ = bg(app, "sensitive", |app| safe::scan(app));
            }
            if k == "exclude" {
                app.enqueue(scan::Job::All);
            }
            if k == "ai_private" {
                // תיקייה שהפכה לפרטית: הטמעות שכבר נוצרו ממנה נמחקות
                for p in app.setting_list("ai_private") {
                    let (lo, hi) = range_of(&p);
                    app.db.exec("DELETE FROM embeds WHERE file_id IN (SELECT id FROM files WHERE path>=?1 AND path<?2)", [lo, hi])?;
                }
            }
            app.emit("settings", json!({}));
            Ok(v)
        }
        "autostart" => Ok(sh.autostart(a["on"].as_bool())?.into()),
        // מודלים
        "set_key" => {
            let r = ai::set_key(app, &s("key"))?;
            if ai::key(app).is_some() {
                let _ = bg(app, "models", |app| ai::sync_models(app, true).map(|_| Value::Null).map_err(|e| e.text));
            }
            Ok(r)
        }
        "local_choose" => local::choose(app, &s("path")),
        "local_test" => bg(app, "local_test", |app| local::test(app)),
        "local_stop" => {
            local::stop();
            Ok(local::view(app))
        }
        "shell" => sh.command(&s("name")),
        "record" => {
            let r = sh.record(&s("op"))?;
            match r {
                Some((b, mime)) => {
                    let t = media::voice(app, &base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b), &mime)?;
                    Ok(json!({"text": t}))
                }
                None => ok,
            }
        }
        "models" => Ok(ai::models_view(app)),
        "models_refresh" => bg(app, "models", |app| ai::sync_models(app, true).map(|_| Value::Null).map_err(|e| e.text)),
        "model_probe" => ai::probe(app, &s("model")).map(|_| json!({})).map_err(|e| e.text),
        // אינדקס
        "roots" => Ok(json!(app.db.rows("SELECT * FROM roots ORDER BY path", [])?)),
        "root_add" => {
            let i = app.add_root(&s("path"))?;
            Ok(json!({"id": i}))
        }
        "root_remove" => {
            let p: String = app.db.one("SELECT path FROM roots WHERE id=?1", [id()?])?;
            app.db.exec("DELETE FROM roots WHERE id=?1", [id()?])?;
            // קבצים שמכוסים על ידי תיקייה אחרת נשארים
            let others: Vec<Value> = app.db.rows("SELECT path FROM roots", [])?;
            let (lo, hi) = range_of(&p);
            let v: Vec<(i64, String)> = app.db.with(|c| c.prepare("SELECT id,path FROM files WHERE path>=?1 AND path<?2")?.query_map([lo, hi], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())?;
            let ids: Vec<i64> = v.into_iter().filter(|f| !others.iter().any(|o| is_within(&f.1, o["path"].as_str().unwrap_or("")))).map(|f| f.0).collect();
            for ch in ids.chunks(500) {
                app.db.tx(|c| scan::delete_rows(c, ch))?;
            }
            app.rewatch.store(true, std::sync::atomic::Ordering::Relaxed);
            app.emit("roots", json!({}));
            ok
        }
        "rescan" => {
            app.paused.store(false, std::sync::atomic::Ordering::Relaxed);
            app.enqueue(oid.map(scan::Job::Root).unwrap_or(scan::Job::All));
            ok
        }
        "pause_index" => {
            let on = a["on"] == true;
            app.paused.store(on, std::sync::atomic::Ordering::Relaxed);
            if !on {
                app.enqueue(scan::Job::Content);
            }
            ok
        }
        // קבצים
        "list" => search::list_dir(app, &s("path")),
        "search" => search::search(app, &serde_json::from_value(a.clone()).es()?),
        "folder" => search::folder_summary(app, &s("path")),
        "file" => {
            let p = clean_path(&s("path"));
            let mut f = app.db.rows(&format!("SELECT {},f.content_error,f.hash FROM files f WHERE f.path=?1", search::COLS), [&p])?.pop().unwrap_or_else(|| json!({"path": p, "name": name_of(&p), "ext": ext_of(&p), "kind": kinds::kind_of(&ext_of(&p)), "not_indexed": true}));
            if let Some(i) = f["id"].as_i64() {
                f["private"] = ai::private(app, &p).into();
                f["read"] = app.db.row("SELECT e.engine,e.ts FROM extra e WHERE e.file_id=?1 AND e.text<>''", [i])?.unwrap_or_default();
                f["related"] = projects::related(app, i)?.into();
                f["history"] = app.db.rows("SELECT ts,kind,path,old_path FROM changes WHERE file_id=?1 ORDER BY id DESC LIMIT 20", [i])?.into();
            }
            if a["preview"] != false {
                f["preview"] = extract::preview(&p)?;
                if let Some(e) = app.db.row("SELECT e.text FROM extra e JOIN files f ON f.id=e.file_id WHERE f.path=?1 AND e.text<>''", [&p])? {
                    let t = format!("{}\n{}", f["preview"]["text"].as_str().unwrap_or(""), e["text"].as_str().unwrap_or(""));
                    f["preview"]["text"] = cut(t.trim(), 12000).into();
                }
            }
            Ok(f)
        }
        "open" => {
            let p = clean_path(&s("path"));
            if std::fs::symlink_metadata(&p).is_err() {
                return Err("הקובץ כבר אינו במקום הזה".into());
            }
            sh.open(&p).map(|_| json!({}))
        }
        "reveal" => sh.reveal(&clean_path(&s("path"))).map(|_| json!({})),
        "url" => {
            let u = s("url");
            if !u.starts_with("https://") || u.contains(['"', ' ']) {
                return Err("כתובת לא מורשית".into());
            }
            sh.url(&u).map(|_| json!({}))
        }
        "tags" => ops::set_tags(app, &s("path"), &s("tags").split([',', ' ']).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ")).map(|_| json!({})),
        "dups_scan" => bg(app, "dups", |app| dups::find(app)),
        "dups" => Ok(json!({"totals": dups::totals(app)?, "groups": dups::groups(app, None, 200)?})),
        "similar_images" => Ok(json!(dups::similar_images(app)?)),
        "versions" => Ok(json!(dups::versions(app, None)?)),
        "unneeded" => Ok(json!(dups::unneeded(app)?)),
        "compare" => dups::compare(app, &s("a"), &s("b")),
        "describe" => {
            let p = paths();
            bg(app, "images", move |app| ai::describe_images(app, &p))
        }
        // פעולות: תמיד דרך תוכנית
        "propose" => {
            let o: Vec<ops::Op> = serde_json::from_value(a["ops"].clone()).es()?;
            let i = ops::propose(app, &s("title"), &s("reason"), "manual", None, None, o)?;
            ops::plan(app, i)
        }
        "plan" => ops::plan(app, id()?),
        "plans" => Ok(json!(app.db.rows("SELECT id,title,reason,origin,origin_id,conv_id,status,created,json_array_length(ops) total FROM plans WHERE status='pending' ORDER BY id DESC", [])?)),
        "decide" => {
            let skip: Vec<usize> = a["skip"].as_array().map(|v| v.iter().filter_map(|x| x.as_u64().map(|x| x as usize)).collect()).unwrap_or_default();
            let p = ops::decide(app, id()?, a["approve"] == true, &skip)?;
            agent::after_decision(app, &p);
            Ok(p)
        }
        "history" => Ok(json!(app.db.rows("SELECT * FROM batches ORDER BY id DESC LIMIT 300", [])?)),
        "batch" => Ok(json!(app.db.rows("SELECT id,kind,src,dst,reason,status,error,ts FROM operations WHERE batch_id=?1 ORDER BY id LIMIT 5000", [id()?])?)),
        "undo" => ops::undo(app, id()?, a["op"].as_i64()),
        "vault" => ops::vault(app),
        "purge" => Ok(ops::purge(app, a["ids"].as_array().map(|v| v.iter().filter_map(|x| x.as_i64()).collect()))?.into()),
        "changes" => Ok(json!(app.db.rows("SELECT ts,kind,path,old_path,size FROM changes ORDER BY id DESC LIMIT 500", [])?)),
        // פרויקטים וידע
        "projects" => Ok(json!({"projects": projects::list(app)?, "suggestions": projects::suggestions(app)?, "unassigned": app.db.one::<i64>("SELECT count(*) FROM files WHERE project_id IS NULL", [])?})),
        "project" => projects::detail(app, id()?),
        "project_save" => Ok(json!({"id": projects::save(app, oid, a)?})),
        "project_delete" => projects::delete(app, id()?).map(|_| json!({})),
        "suggestion_ignore" => app.db.exec("INSERT OR IGNORE INTO ignored_suggestions VALUES(?1)", [s("path")]).map(|_| json!({})),
        "assign" => {
            for p in paths() {
                projects::assign(app, &p, a["project"].as_i64(), "manual", 1.0, "שויך ידנית")?;
            }
            app.emit("files", json!({}));
            ok
        }
        "knowledge" => projects::overview(app),
        "knowledge_build" => bg(app, "knowledge", |app| projects::build_knowledge(app).map(|_| Value::Null)),
        "graph" => projects::graph(app, a["project"].as_i64(), a["file"].as_i64()),
        "memory_add" => app.db.insert("INSERT INTO memory(text,ts) VALUES(?1,?2)", params![cut(&s("text"), 500), now()]).map(|i| json!({"id": i})),
        "memory_delete" => app.db.exec("DELETE FROM memory WHERE id=?1", [id()?]).map(|_| json!({})),
        // אוטומציות וכלים
        "automations" => Ok(json!(automations::list(app)?)),
        "automation_save" => Ok(json!({"id": automations::save(app, oid, a)?})),
        "automation_toggle" => automations::toggle(app, id()?, a["on"] == true).map(|_| json!({})),
        "automation_dry" => {
            let a = a.clone();
            bg(app, "dry", move |app| automations::dry(app, &a))
        }
        "tool_dry" => {
            let a = a.clone();
            bg(app, "dry", move |app| {
                if a["mode"] == "code" { crate::script::check(a["spec"]["code"].as_str().unwrap_or(""))? } else { flow::validate(&a["spec"]["steps"])? }
                flow::dry_tool(app, &a, &a["inputs"])
            })
        }
        "pack_export" => {
            let ids = |k: &str| a[k].as_array().into_iter().flatten().filter_map(|x| x.as_i64()).collect::<Vec<_>>();
            let t = automations::pack(app, &ids("automations"), &ids("tools"))?;
            save_file(app, "ייצוא אוטומציות וכלים", "סדרנא – אוטומציות וכלים", "json", json!({"text": t}))
        }
        "pack_read" => automations::unpack(app, &clean_path(&s("path")), None),
        "pack_import" => automations::unpack(app, &clean_path(&s("path")), Some(&a["pick"].as_array().into_iter().flatten().filter_map(|x| x.as_u64().map(|x| x as usize)).collect::<Vec<_>>())),
        "automation_delete" => {
            app.db.exec("DELETE FROM automations WHERE id=?1", [id()?])?;
            app.db.exec("DELETE FROM runs WHERE kind='automation' AND owner_id=?1", [id()?])?;
            app.db.exec("DELETE FROM seen WHERE automation_id=?1", [id()?])?;
            app.db.exec("UPDATE plans SET status='rejected' WHERE origin='automation' AND origin_id=?1 AND status='pending'", [id()?]).map(|_| json!({}))
        }
        "automation_run" => {
            let d = automations::run(app, id()?, "הפעלה ידנית", &[], None)?;
            Ok(json!({"run": d.run_id, "plan": d.plan}))
        }
        "tools" => Ok(json!(app.db.rows("SELECT * FROM tools ORDER BY updated DESC", [])?)),
        "tool_save" => {
            let id = flow::save_tool(app, oid, a)?;
            app.emit("tools", json!({}));
            Ok(json!({"id": id}))
        }
        "tool_delete" => {
            app.db.exec("DELETE FROM runs WHERE kind='tool' AND owner_id=?1", [id()?])?;
            app.db.exec("DELETE FROM tools WHERE id=?1", [id()?])?;
            app.emit("tools", json!({}));
            Ok(json!({}))
        }
        "tool_run" => {
            let d = flow::run_tool(app, id()?, &a["inputs"], None)?;
            Ok(json!({"run": d.run_id, "plan": d.plan}))
        }
        "runs" => Ok(json!(app.db.rows("SELECT id,kind,owner_id,ts,ms,status,trigger,items,summary,plan_id,batch_id FROM runs WHERE kind=?1 AND (?2 IS NULL OR owner_id=?2) ORDER BY id DESC LIMIT 200", params![s("kind"), oid])?)),
        "run" => app.db.row("SELECT * FROM runs WHERE id=?1", [id()?])?.ok_or("הריצה לא נמצאה".into()),
        "export" => {
            let r = app.db.row("SELECT output FROM runs WHERE id=?1", [id()?])?.ok_or("הריצה לא נמצאה")?;
            save_report(app, &s("title"), r["output"].as_array().map(|x| x.as_slice()).unwrap_or(&[]), &s("format"))
        }
        // דוחות
        "report" => reports::full(app, a["days"].as_i64().unwrap_or(30)),
        "report_export" => {
            let r = reports::full(app, 30)?;
            let g = |k: &str, cols: Value, f: &dyn Fn(&Value) -> Value, t: &str| json!({"type": "table", "title": t, "columns": cols, "rows": r[k].as_array().into_iter().flatten().map(f).collect::<Vec<_>>()});
            let sz = |v: &Value| Value::String(fmt_size(v.as_i64().unwrap_or(0)));
            let out = vec![
                json!({"type": "text", "title": "סיכום", "text": reports::text(&r)}),
                g("kinds", json!(["סוג", "קבצים", "נפח"]), &|k| json!([k["label"], k["files"], sz(&k["bytes"])]), "נפח לפי סוג"),
                g("top_projects", json!(["פרויקט", "קבצים", "נפח"]), &|k| json!([k["name"], k["files"], sz(&k["bytes"])]), "נפח לפי פרויקט"),
                g("top_folders", json!(["תיקייה", "קבצים", "נפח"]), &|k| json!([k["dir"], k["files"], sz(&k["bytes"])]), "תיקיות גדולות"),
                g("biggest", json!(["קובץ", "נתיב", "גודל"]), &|k| json!([k["name"], k["path"], sz(&k["size"])]), "הקבצים הגדולים"),
            ];
            save_report(app, "דוח מצב המחשב", &out, &s("format"))
        }
        // שיחות
        "chats" => Ok(json!(app.db.rows("SELECT id,title,created,updated FROM conversations ORDER BY updated DESC LIMIT 200", [])?)),
        "chat" => Ok(json!({"messages": app.db.rows("SELECT id,role,text,data,ts FROM messages WHERE conv_id=?1 ORDER BY id", [id()?])?, "busy": app.busy.lock().unwrap().contains_key(&id()?)})),
        "chat_send" => agent::send(app, oid, &s("text"), a["context"].as_str()),
        "chat_stop" => {
            if let Some(x) = app.busy.lock().unwrap().get_mut(&id()?) {
                *x = true;
            }
            ok
        }
        "chat_rename" => app.db.exec("UPDATE conversations SET title=?1 WHERE id=?2", params![cut(&s("title"), 80), id()?]).map(|_| json!({})),
        "chat_delete" => {
            app.db.exec("DELETE FROM messages WHERE conv_id=?1", [id()?])?;
            app.db.exec("DELETE FROM conversations WHERE id=?1", [id()?]).map(|_| json!({}))
        }
        "voice" => Ok(json!({"text": media::voice(app, a["audio"].as_str().unwrap_or(""), "audio/wav")?})),
        // תוכן: זיהוי טקסט, שמות וטבלאות
        "read_text" => {
            let p = paths();
            bg(app, "read_text", move |app| media::read_text(app, &p))
        }
        "smart_rename" => {
            let (p, st) = (paths(), s("style"));
            bg(app, "smart_rename", move |app| {
                let v = media::smart_names(app, &p, &st)?;
                if v.is_empty() {
                    return Err("השמות הקיימים כבר מתאימים לתוכן, ואין מה לשנות".into());
                }
                let o = v.into_iter().map(|(p, n, w)| ops::Op::new("rename", &p, &n, &w)).collect();
                Ok(json!({"plan": ops::propose(app, "שמות לפי תוכן הקבצים", "הצעה של Gemini", "manual", None, None, o)?}))
            })
        }
        "table" => {
            let p = paths();
            let f: Vec<String> = a["fields"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
            bg(app, "table", move |app| {
                let rows: Vec<Value> = media::table(app, &p, &f, "")?.into_iter().map(|(p, v)| { let mut r = vec![name_of(&p).into()]; r.extend(v); Value::Array(r) }).collect();
                let mut head = vec!["קובץ".to_string()];
                head.extend(f);
                Ok(json!({"type": "table", "title": "נתונים שחולצו", "columns": head, "rows": rows, "skipped": p.len() - rows.len()}))
            })
        }
        "table_save" => save_report(app, &s("title"), std::slice::from_ref(&a["table"]), &s("format")),
        "pdf_pages" => Ok(json!({"pages": pdf::count(&clean_path(&s("path")))?})),
        // כלי קבצים שיוצרים קובץ חדש ליד המקור: מבוצעים בלחיצה, וניתנים לביטול
        "make" => {
            let o: Vec<ops::Op> = serde_json::from_value(a["ops"].clone()).es()?;
            if o.is_empty() || o.iter().any(|o| !["pdf", "convert", "zip", "unzip"].contains(&o.op.as_str())) {
                return Err("פעולה לא מורשית".into());
            }
            let t = s("title");
            bg(app, "make", move |app| {
                let mut o = o;
                for x in o.iter_mut().filter(|x| x.op == "pdf" && x.dst.is_empty()) {
                    let f = pdf::files_of(&x.src, &x.data).first().cloned().unwrap_or_default();
                    x.dst = flow::pdf_name(&parent_of(&f), &f, x.data["action"].as_str().unwrap_or(""));
                }
                ops::normalize(app, &mut o);
                let r = ops::execute(app, &t, "", "manual", None, &o)?;
                let out = app.db.rows("SELECT dst path,data FROM operations WHERE batch_id=?1 AND status='done'", [r.batch])?;
                Ok(json!({"batch": r.batch, "ok": r.ok, "errors": r.errors, "files": out}))
            })
        }
        "saved_add" => {
            let i = app.db.insert("INSERT INTO saved(kind,name,data,created) VALUES(?1,?2,?3,?4)", params![s("kind"), cut(&s("name"), 80), a["data"].to_string(), now()])?;
            app.emit("saved", json!({}));
            Ok(json!({"id": i}))
        }
        "saved_delete" => {
            app.db.exec("DELETE FROM saved WHERE id=?1", [id()?])?;
            app.emit("saved", json!({}));
            ok
        }
        // משימות, סיכום, ציר זמן ומפת גודל
        "tasks" => Ok(json!(tasks::list(app, a["project"].as_i64())?)),
        "task_save" => Ok(json!({"id": tasks::save(app, oid, a)?})),
        "task_done" => tasks::done(app, id()?, a["on"] != false).map(|_| json!({})),
        "task_delete" => {
            app.db.exec("DELETE FROM tasks WHERE id=?1", [id()?])?;
            app.emit("tasks", json!({}));
            ok
        }
        "project_summary" => {
            let i = id()?;
            bg(app, "summary", move |app| tasks::summary(app, i))
        }
        "timeline" => Ok(json!(tasks::timeline(app, id()?, a["days"].as_i64().unwrap_or(90))?)),
        "size_map" => tasks::size_map(app, &s("path")),
        // גיבויים
        "backups" => Ok(json!(backup::list(app)?)),
        "backup_run" => {
            let (src, dst, pass, enc) = (search::resolve_folder(app, &s("source")), search::resolve_folder(app, &s("dest")), s("password"), a["encrypted"] == true);
            let o = ops::Op { data: json!({"name": name_of(&src), "encrypted": enc}), ..ops::Op::new("backup", &src, &dst, "גיבוי מצטבר") };
            if let Some(e) = ops::check(app, &o) {
                return Err(e);
            }
            bg(app, "backup", move |app| {
                if enc && !pass.is_empty() {
                    backup::setup(app, &src, &dst, &pass)?;
                }
                let r = ops::execute(app, &format!("גיבוי {}", name_of(&src)), "", "manual", None, &[o])?;
                match r.errors.first() {
                    Some(e) => Err(e.clone()),
                    None => Ok(app.db.row("SELECT message,status FROM backups WHERE source=?1 AND dest=?2", [&src, &dst])?.unwrap_or_default()),
                }
            })
        }
        "backup_open" => backup::open(app, &clean_path(&s("path")), &s("password")).map(|_| json!({})),
        "backup_browse" => backup::browse(app, id()?, &s("path"), &s("q")),
        "backup_versions" => Ok(json!(backup::versions(app, id()?, &s("rel"))?)),
        "backup_restore" => {
            let to = if s("to").is_empty() { String::new() } else { search::resolve_folder(app, &s("to")) };
            let o = backup::restore(app, id()?, a["items"].as_array().map(|x| x.as_slice()).unwrap_or(&[]), &to)?;
            let i = ops::propose(app, "שחזור מגיבוי", if to.is_empty() { "למקום המקורי" } else { "לתיקייה שנבחרה" }, "manual", None, None, o)?;
            ops::plan(app, i)
        }
        "backup_forget" => backup::forget(app, id()?).map(|_| json!({})),
        // אבטחה
        "unlock" => ok,
        "lock_now" => {
            safe::lock_now(app);
            ok
        }
        "lock_set" => safe::set_lock(app, &s("old"), &s("password")).map(|_| json!({})),
        "sensitive" => safe::list(app),
        "sensitive_scan" => bg(app, "sensitive", |app| safe::scan(app)),
        "private" => safe::set_private(app, &paths(), a["on"] != false).map(|_| json!({})),
        "sensitive_ignore" => {
            for p in paths() {
                app.db.exec("UPDATE sensitive SET ignored=?1 WHERE file_id IN (SELECT id FROM files WHERE path=?2)", params![a["on"] != false, p])?;
            }
            ok
        }
        // עדכון
        "update_check" => bg(app, "update_check", |app| update::check(app)),
        "update_get" => bg(app, "update", |app| update::download(app).map(|p| json!({"path": p}))),
        "update_install" => {
            // רק קובץ שהורד ואומת כאן
            let p = clean_path(&s("path"));
            if !is_within(&p, &app.data.join("updates").to_string_lossy()) || !["exe", "dmg", "deb", "rpm", "appimage", "apk"].contains(&ext_of(&p).as_str()) {
                return Err("קובץ ההתקנה אינו מוכר".into());
            }
            sh.install(&p, a["silent"] == true).map(|_| json!({}))
        }
        "inbox" => Ok(json!(std::mem::take(&mut *app.inbox.lock().unwrap()))),
        "quick_close" => {
            sh.quick(a["main"] == true);
            if a["go"].is_string() {
                app.inbox.lock().unwrap().push(json!({"verb": "go", "hash": a["go"]}));
                app.emit("do", json!({}));
            }
            ok
        }
        "ai_log_clear" => app.db.exec("DELETE FROM ai_log", []).map(|_| json!({})),
        _ => Err(format!("פקודה לא מוכרת: {c}")),
    }
}

/// שמירת דוח לתיקיית המסמכים, לפי לחיצה של המשתמש.
fn save_report(app: &Arc<App>, title: &str, out: &[Value], format: &str) -> R<Value> {
    let (ext, data) = match format {
        "xlsx" => ("xlsx", json!({"b64": base64::Engine::encode(&base64::engine::general_purpose::STANDARD, sheet::xlsx(out)?)})),
        "csv" => ("csv", json!({"text": reports::export(title, out, true)})),
        _ => ("html", json!({"text": reports::export(title, out, false)})),
    };
    save_file(app, &format!("שמירת דוח: {title}"), title, ext, data)
}
fn save_file(app: &Arc<App>, what: &str, title: &str, ext: &str, data: Value) -> R<Value> {
    let base = app.known_folders().into_iter().find(|k| k.0 == "documents").map(|k| k.2).ok_or("תיקיית המסמכים לא נמצאה")?;
    let d = join(&base, &format!("דוחות סדרנא/{} {}.{ext}", safe_name(title), day_key(now())));
    let o = ops::execute(app, what, "", "manual", None, &[ops::Op { data, ..ops::Op::new("write", "", &d, "") }])?;
    if let Some(e) = o.errors.first() {
        return Err(e.clone());
    }
    Ok(json!({"path": app.db.one::<String>("SELECT dst FROM operations WHERE batch_id=?1", [o.batch])?}))
}
