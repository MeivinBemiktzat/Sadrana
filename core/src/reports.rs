//! סטטיסטיקות, מגמות וייצוא דוחות.
use crate::{dups, kinds::*, util::*, App};
use rusqlite::params;
use serde_json::{json, Value};

pub fn summary(app: &App) -> R<Value> {
    let d = &app.db;
    let week = now() - 7 * 86400;
    let mut t = d.row("SELECT count(*) files,coalesce(sum(size),0) bytes,sum(first_seen>?1) new_week,sum(mtime>?1) changed_week,sum(project_id IS NULL) unassigned,sum(content_state=1) understood FROM files", [week])?.unwrap_or_default();
    for k in ["new_week", "changed_week", "unassigned", "understood"] {
        if t[k].is_null() {
            t[k] = 0.into();
        }
    }
    Ok(json!({
        "totals": t,
        "kinds": d.rows("SELECT kind,count(*) files,sum(size) bytes FROM files GROUP BY kind ORDER BY bytes DESC", [])?.into_iter().map(|mut k| { k["label"] = kind_he(k["kind"].as_str().unwrap_or("")).into(); k }).collect::<Vec<_>>(),
        "duplicates": dups::totals(app)?,
        "projects": d.row("SELECT count(*) n FROM projects", [])?.unwrap_or_default()["n"],
        "automations": d.row("SELECT count(*) total,coalesce(sum(enabled),0) enabled,min(CASE WHEN enabled=1 THEN next_run END) next_run FROM automations", [])?,
        "pending": d.one::<i64>("SELECT count(*) FROM plans WHERE status='pending'", [])?,
        "drives": crate::search::drives(),
        "roots": d.rows("SELECT * FROM roots ORDER BY path", [])?,
        "backups": d.rows("SELECT * FROM backups ORDER BY last_run DESC", [])?,
    }))
}

pub fn full(app: &App, days: i64) -> R<Value> {
    let d = &app.db;
    let from = now() - days.clamp(1, 3650) * 86400;
    let mut s = summary(app)?;
    s["top_projects"] = d.rows("SELECT p.id,p.name,p.color,count(f.id) files,coalesce(sum(f.size),0) bytes FROM projects p LEFT JOIN files f ON f.project_id=p.id GROUP BY p.id ORDER BY bytes DESC LIMIT 12", [])?.into();
    s["top_folders"] = d.rows("SELECT dir,count(*) files,sum(size) bytes FROM files GROUP BY dir ORDER BY bytes DESC LIMIT 12", [])?.into();
    s["biggest"] = d.rows("SELECT id,path,name,ext,kind,size,mtime FROM files ORDER BY size DESC LIMIT 20", [])?.into();
    s["recent"] = d.rows("SELECT ts,kind,path,old_path,size FROM changes ORDER BY id DESC LIMIT 60", [])?.into();
    s["trend"] = d.rows("SELECT day,files,bytes,dup_bytes,unassigned FROM snapshots WHERE day>=?1 ORDER BY day", [day_key(from)])?.into();
    s["activity"] = d.rows("SELECT strftime('%Y-%m-%d',ts,'unixepoch','localtime') day,sum(kind='new') added,sum(kind='modified') modified,sum(kind='removed') removed,sum(kind='moved') moved FROM changes WHERE ts>=?1 GROUP BY day ORDER BY day", [from])?.into();
    s["runs"] = d.rows("SELECT strftime('%Y-%m-%d',ts,'unixepoch','localtime') day,sum(status='ok') ok,sum(status IN ('failed','partial')) failed,sum(status IN ('waiting','rejected')) waiting FROM runs WHERE kind='automation' AND ts>=?1 GROUP BY day ORDER BY day", [from])?.into();
    s["run_totals"] = d.row("SELECT count(*) total,coalesce(sum(status='ok'),0) ok,coalesce(sum(status IN ('failed','partial')),0) failed,coalesce(sum(items),0) items FROM runs WHERE kind='automation' AND ts>=?1", [from])?.unwrap_or_default();
    s["ops"] = d.rows("SELECT kind,count(*) n,sum(status='undone') undone,sum(status='failed') failed FROM operations WHERE ts>=?1 GROUP BY kind ORDER BY n DESC", [from])?.into();
    s["ai"] = json!({
        "totals": d.row("SELECT count(*) calls,coalesce(sum(tokens_in),0) tokens_in,coalesce(sum(tokens_out),0) tokens_out,coalesce(sum(ok=0),0) failed,coalesce(sum(bytes),0) bytes FROM ai_log WHERE ts>=?1", [from])?,
        "purposes": d.rows("SELECT purpose,count(*) n,sum(tokens_in+tokens_out) tokens FROM ai_log WHERE ts>=?1 GROUP BY purpose ORDER BY n DESC", [from])?,
        "days": d.rows("SELECT strftime('%Y-%m-%d',ts,'unixepoch','localtime') day,sum(tokens_in+tokens_out) tokens,count(*) calls FROM ai_log WHERE ts>=?1 GROUP BY day ORDER BY day", [from])?,
        "log": d.rows("SELECT ts,purpose,model,tokens_in,tokens_out,ms,ok,error,shared,bytes FROM ai_log ORDER BY id DESC LIMIT 60", [])?,
    });
    s["unassigned"] = d.rows("SELECT id,path,name,ext,kind,size,mtime FROM files WHERE project_id IS NULL AND kind NOT IN ('app','font','other') ORDER BY mtime DESC LIMIT 40", [])?.into();
    Ok(s)
}

pub fn snapshot(app: &App) -> R<()> {
    let s = summary(app)?;
    if s["totals"]["files"] == 0 {
        return Ok(());
    }
    let i = |v: &Value| v.as_i64().unwrap_or(0);
    app.db.exec(
        "INSERT OR REPLACE INTO snapshots VALUES(?1,?2,?3,?4,?5,?6,?7)",
        params![day_key(now()), i(&s["totals"]["files"]), i(&s["totals"]["bytes"]), i(&s["duplicates"]["files"]), i(&s["duplicates"]["bytes"]), i(&s["totals"]["unassigned"]), s["kinds"].to_string()],
    )?;
    app.db.exec("DELETE FROM changes WHERE ts<?1", [now() - 365 * 86400])?;
    app.db.exec("DELETE FROM ai_log WHERE ts<?1", [now() - 365 * 86400])?;
    Ok(())
}

pub fn text(s: &Value) -> String {
    let t = &s["totals"];
    let n = |v: &Value| v.as_i64().unwrap_or(0);
    let mut o = format!(
        "- סך הכול **{}** קבצים בנפח **{}**\n- **{}** קבצים חדשים ו־**{}** שינויים בשבוע האחרון\n- **{}** קבצים טרם שויכו לפרויקט\n- **{}** עותקים כפולים בנפח {}\n- **{}** פעולות ממתינות לאישור\n\n**נפח לפי סוג**\n",
        n(&t["files"]), fmt_size(n(&t["bytes"])), n(&t["new_week"]), n(&t["changed_week"]), n(&t["unassigned"]), n(&s["duplicates"]["files"]), fmt_size(n(&s["duplicates"]["bytes"])), n(&s["pending"])
    );
    for k in s["kinds"].as_array().into_iter().flatten().take(8) {
        o.push_str(&format!("- {}: {} קבצים, {}\n", k["label"].as_str().unwrap_or(""), n(&k["files"]), fmt_size(n(&k["bytes"]))));
    }
    o
}

pub fn cell(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(cell).collect::<Vec<_>>().join(", "),
        v => v.to_string(),
    }
}

pub fn csv_row(r: &Value) -> String {
    let q = |v: &Value| {
        let mut c = cell(v);
        // מניעת פירוש כנוסחה
        if c.starts_with(['=', '+', '@', '\t']) || (c.starts_with('-') && c.parse::<f64>().is_err()) {
            c.insert(0, '\'');
        }
        format!("\"{}\"", c.replace('"', "\"\""))
    };
    r.as_array().map(|a| a.iter().map(q).collect::<Vec<_>>().join(",")).unwrap_or_default() + "\r\n"
}

/// ייצוא פלט של כלי/דוח לקובץ HTML עצמאי או CSV שנפתח נכון ב-Excel.
pub fn export(title: &str, out: &[Value], csv: bool) -> String {
    if csv {
        let mut s = String::from("\u{FEFF}");
        for o in out.iter().filter(|o| o["type"] == "table") {
            for r in std::iter::once(&o["columns"]).chain(o["rows"].as_array().into_iter().flatten()) {
                s.push_str(&csv_row(r));
            }
            s.push_str("\r\n");
        }
        return s;
    }
    let mut b = String::new();
    for o in out {
        if let Some(t) = o["title"].as_str().filter(|t| !t.is_empty()) {
            b.push_str(&format!("<h2>{}</h2>", esc_html(t)));
        }
        if o["type"] == "table" {
            let row = |r: &Value, tag: &str| format!("<tr>{}</tr>", r.as_array().into_iter().flatten().map(|c| format!("<{tag}>{}</{tag}>", esc_html(&cell(c)))).collect::<String>());
            b.push_str(&format!("<table><thead>{}</thead><tbody>{}</tbody></table>", row(&o["columns"], "th"), o["rows"].as_array().into_iter().flatten().map(|r| row(r, "td")).collect::<String>()));
        } else {
            b.push_str(&format!("<pre>{}</pre>", esc_html(&cell(&o["text"]).replace("**", ""))));
        }
    }
    format!("<!doctype html><html lang=\"he\" dir=\"rtl\"><meta charset=\"utf-8\"><title>{t}</title><style>body{{font:15px/1.6 'Segoe UI',Arial,sans-serif;color:#17262b;max-width:1100px;margin:40px auto;padding:0 24px}}h1{{font-size:26px;margin:0}}h2{{font-size:18px;margin:32px 0 10px}}p{{color:#5b6b70;margin:4px 0 24px}}table{{border-collapse:collapse;width:100%}}th,td{{text-align:right;padding:8px 10px;border-bottom:1px solid #e3e8e7;vertical-align:top;overflow-wrap:anywhere}}th{{color:#5b6b70;font-weight:600}}pre{{white-space:pre-wrap;font:inherit}}</style><h1>{t}</h1><p>הופק על ידי סדרנא, {d}</p>{b}</html>", t = esc_html(title), d = fmt_date(now()))
}
