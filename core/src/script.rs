//! הרצת כלים בקוד JavaScript בסביבה מבודדת: אין גישה לרשת או לדיסק, רק ל-API של סדרנא.
use crate::{ai, flow::Run, ops::Op, search, util::*};
use rquickjs::{CatchResultExt, Context, Function, Runtime};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

const PRELUDE: &str = r#"
const sadrana = (() => {
  const call = (n, ...a) => { const r = JSON.parse(__call(n, JSON.stringify(a))); if (r.e) throw new Error(r.e); return r.v; };
  const o = { inputs: {}, items: [] };
  for (const n of ['files','read','move','copy','rename','trash','tag','assign','zip','write','mkdir','report','print','notify','ai','pdf','convert','projects','folders','duplicates','log'])
    o[n] = (...a) => call(n, ...a);
  return o;
})();
const console = { log: (...a) => sadrana.print(a.map(x => typeof x === 'string' ? x : JSON.stringify(x)).join(' ')) };
"#;

fn s(a: &Value, i: usize) -> String {
    match &a[i] {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        v => v.to_string(),
    }
}

fn dispatch(r: &mut Run, name: &str, a: &Value) -> R<Value> {
    let op = |r: &mut Run, o: Op| -> R<Value> {
        if r.ops.len() >= 20_000 {
            return Err("הכלי יצר יותר מדי פעולות".into());
        }
        r.ops.push(o);
        Ok(Value::Null)
    };
    match name {
        "files" => {
            let q: search::Query = if a[0].is_string() { search::Query { text: s(a, 0), ..Default::default() } } else { serde_json::from_value(crate::flow::query_json(&r.app, &a[0])?).map_err(|e| format!("שאילתה לא תקינה: {e}"))? };
            let q = search::Query { limit: Some(q.limit.unwrap_or(5000)), ..q };
            Ok(search::search(&r.app, &q)?["items"].clone())
        }
        "read" => {
            let p = clean_path(&s(a, 0));
            // קריאה רק מקבצים שהמשתמש בחר לאנדקס
            let b: Option<Value> = r.app.db.row("SELECT t.body FROM files f JOIN fts t ON t.rowid=f.id WHERE f.path=?1", [&p])?;
            Ok(b.ok_or("הקובץ אינו באינדקס")?["body"].clone())
        }
        "move" | "copy" | "rename" => op(r, Op::new(name, &s(a, 0), &s(a, 1), &s(a, 2))),
        "trash" => op(r, Op::new("trash", &s(a, 0), "", &s(a, 1))),
        "mkdir" => op(r, Op::new("mkdir", "", &s(a, 0), "")),
        "tag" => op(r, Op { data: json!({"tags": if a[1].is_array() { a[1].clone() } else { json!([a[1]]) }}), ..Op::new("tag", &s(a, 0), "", "") }),
        "assign" => op(r, Op::new("assign", &s(a, 0), &s(a, 1), &s(a, 2))),
        "zip" => op(r, Op { data: json!({"files": a[0]}), ..Op::new("zip", "", &s(a, 1), "") }),
        // sadrana.pdf(files, dst, {action, pages, degrees, quality})
        "pdf" => {
            let mut d = a[2].as_object().cloned().unwrap_or_default();
            d.insert("files".into(), if a[0].is_array() { a[0].clone() } else { json!([a[0]]) });
            if crate::pdf::title(d.get("action").and_then(|x| x.as_str()).unwrap_or("")).is_empty() {
                return Err("sadrana.pdf: action חייב להיות merge, split, extract, remove, rotate, compress או images".into());
            }
            op(r, Op { data: d.into(), ..Op::new("pdf", "", &s(a, 1), "") })
        }
        "convert" => op(r, Op { data: a[2].clone(), ..Op::new("convert", &s(a, 0), &s(a, 1), "") }),
        "write" => op(r, Op { data: json!({"text": s(a, 1)}), ..Op::new("write", "", &s(a, 0), "") }),
        "report" => {
            let rows: Vec<Value> = a[2].as_array().cloned().unwrap_or_default().into_iter().map(|x| if x.is_array() { x } else { json!([x]) }).collect();
            r.table(&s(a, 0), a[1].clone(), rows);
            Ok(Value::Null)
        }
        "print" | "log" => {
            r.out.push(json!({"type": "text", "text": cut(&s(a, 0), 20000)}));
            Ok(Value::Null)
        }
        "notify" => {
            r.app.notify("סדרנא", &s(a, 0));
            Ok(Value::Null)
        }
        "ai" => {
            let sys = "אתה מסייע לכלי אוטומטי בניהול קבצים. ענה בעברית, בתמציתיות ובמדויק. אם אינך יודע – אמור זאת.";
            if a[1].is_object() { ai::ask_json(&r.app, "כלי אישי", sys, a[0].clone(), a[1].clone(), &[]) } else { Ok(ai::ask_text(&r.app, "כלי אישי", sys, s(a, 0).into(), &[])?.into()) }
        }
        "projects" => Ok(crate::projects::list(&r.app)?.into()),
        "folders" => Ok(r.app.known_folders().into_iter().map(|k| (k.0, Value::String(k.2))).collect::<serde_json::Map<_, _>>().into()),
        "duplicates" => {
            crate::dups::find(&r.app)?;
            Ok(crate::dups::groups(&r.app, a[0].as_str(), 1000)?.into())
        }
        _ => Err(format!("פונקציה לא מוכרת: {name}")),
    }
}

/// בדיקת תחביר בלבד, ללא הרצה.
pub fn check(code: &str) -> R<()> {
    let rt = Runtime::new().es()?;
    let cx = Context::full(&rt).es()?;
    cx.with(|c| {
        let src = format!("(function(){{\n{code}\n}})");
        c.eval::<rquickjs::Value, _>(src).catch(&c).map(|_| ()).map_err(|e| format!("שגיאת תחביר בקוד: {}", cut(&e.to_string(), 300)))
    })
}

pub fn run(r: &mut Run, code: &str, inputs: &Value) -> R<()> {
    let rt = Runtime::new().es()?;
    rt.set_memory_limit(256 << 20);
    rt.set_max_stack_size(512 << 10);
    let end = Instant::now() + Duration::from_secs(180);
    // לולאה שאינה פונה לסדרנא נעצרת מהר; המתנה לקריאה ארוכה (למשל ל-Gemini) אינה נספרת
    let idle = Duration::from_secs(20);
    let last = Rc::new(std::cell::Cell::new(Instant::now()));
    let (l1, l2) = (last.clone(), last.clone());
    let app = r.app.clone();
    rt.set_interrupt_handler(Some(Box::new(move || Instant::now() > end || l1.get().elapsed() > idle || app.stopping.load(std::sync::atomic::Ordering::Relaxed))));
    let cx = Context::full(&rt).es()?;
    let items = json!(r.items.iter().map(|i| i.json()).collect::<Vec<_>>());
    let inner = Run::new(r.app.clone(), &r.title);
    let cell = Rc::new(RefCell::new(inner));
    let c2 = cell.clone();
    let res = cx.with(|c| -> R<()> {
        let f = Function::new(c.clone(), move |n: String, a: String| -> String {
            let a: Value = serde_json::from_str(&a).unwrap_or_default();
            let out = match dispatch(&mut c2.borrow_mut(), &n, &a) {
                Ok(v) => json!({"v": v}).to_string(),
                Err(e) => json!({"e": e}).to_string(),
            };
            l2.set(Instant::now());
            out
        })
        .es()?;
        c.globals().set("__call", f).es()?;
        c.eval::<(), _>(PRELUDE).es()?;
        let src = format!("sadrana.inputs={inputs};sadrana.items={items};(function(){{\n{code}\n}})(); undefined");
        c.eval::<rquickjs::Value, _>(src).catch(&c).map(|_| ()).map_err(|e| {
            if Instant::now() > end || last.get().elapsed() > idle { "הקוד נעצר: הוא רץ זמן רב מדי בלי להתקדם".to_string() } else { format!("שגיאה בקוד הכלי: {}", cut(&e.to_string(), 400)) }
        })
    });
    let mut i = cell.borrow_mut();
    r.ops.append(&mut i.ops);
    r.out.append(&mut i.out);
    res
}
