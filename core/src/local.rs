//! מודל שפה מקומי: קובץ GGUF מהמחשב, שרץ במנוע של Spark Edge (llama-server) בכתובת מקומית בלבד.
//! מודל מסוג "תערובת מומחים" שגדול מהזיכרון מוזרם מהדיסק, כמו ב-Spark Edge.
use crate::{ai::AiErr, platform, util::*, App};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

/* ---------- קובץ המודל ---------- */

fn num<const N: usize>(r: &mut impl Read) -> std::io::Result<[u8; N]> {
    let mut b = [0u8; N];
    r.read_exact(&mut b)?;
    Ok(b)
}
fn string(r: &mut impl Read) -> std::io::Result<String> {
    let n = u64::from_le_bytes(num(r)?);
    if n > 32 << 20 {
        return Err(std::io::Error::other("gguf"));
    }
    let mut b = vec![0u8; n as usize];
    r.read_exact(&mut b)?;
    Ok(String::from_utf8_lossy(&b).to_string())
}
fn value(r: &mut (impl Read + Seek), ty: u32) -> std::io::Result<Value> {
    Ok(match ty {
        0 => num::<1>(r)?[0].into(),
        1 => (num::<1>(r)?[0] as i8).into(),
        2 => u16::from_le_bytes(num(r)?).into(),
        3 => i16::from_le_bytes(num(r)?).into(),
        4 => u32::from_le_bytes(num(r)?).into(),
        5 => i32::from_le_bytes(num(r)?).into(),
        6 => f32::from_le_bytes(num(r)?).into(),
        7 => (num::<1>(r)?[0] != 0).into(),
        8 => string(r)?.into(),
        9 => {
            let (t, n) = (u32::from_le_bytes(num(r)?), u64::from_le_bytes(num(r)?));
            let size = match t { 0 | 1 | 7 => 1, 2 | 3 => 2, 4..=6 => 4, 10..=12 => 8, _ => 0 };
            if size > 0 {
                r.seek(SeekFrom::Current((n * size) as i64))?;
            } else {
                for _ in 0..n {
                    value(r, t)?;
                }
            }
            Value::Null
        }
        10 => u64::from_le_bytes(num(r)?).into(),
        11 => i64::from_le_bytes(num(r)?).into(),
        12 => f64::from_le_bytes(num(r)?).into(),
        _ => return Err(std::io::Error::other("gguf")),
    })
}
fn header(p: &Path) -> R<serde_json::Map<String, Value>> {
    let bad = || "זה אינו קובץ מודל תקין. יש לבחור קובץ בסיומת gguf".to_string();
    let mut r = BufReader::with_capacity(1 << 20, std::fs::File::open(p).map_err(|e| io_he(&e))?);
    let mut read = || -> std::io::Result<serde_json::Map<String, Value>> {
        if &num::<4>(&mut r)? != b"GGUF" || u32::from_le_bytes(num(&mut r)?) < 2 {
            return Err(std::io::Error::other("gguf"));
        }
        num::<8>(&mut r)?;
        let n = u64::from_le_bytes(num(&mut r)?);
        let mut m = serde_json::Map::new();
        for _ in 0..n.min(100_000) {
            let k = string(&mut r)?;
            let t = u32::from_le_bytes(num(&mut r)?);
            m.insert(k, value(&mut r, t)?);
        }
        Ok(m)
    };
    read().map_err(|_| bad())
}

/// מודל שמחולק לכמה קבצים נטען מהחלק הראשון.
fn parts(p: &str) -> R<(String, u64)> {
    let len = |p: &str| std::fs::metadata(p).map(|m| m.len());
    let re = regex_lite::Regex::new(r"-(\d{5})-of-(\d{5})\.gguf$").unwrap();
    let Some(c) = re.captures(p) else { return Ok((p.into(), len(p).map_err(|e| io_he(&e))?)) };
    let base = &p[..c.get(0).unwrap().start()];
    let n: u32 = c[2].parse().unwrap_or(1);
    let mut sum = 0;
    for i in 1..=n {
        let f = format!("{base}-{i:05}-of-{n:05}.gguf");
        sum += len(&f).map_err(|_| format!("המודל מחולק ל-{n} קבצים, וחלק {i} חסר בתיקייה"))?;
    }
    Ok((format!("{base}-00001-of-{n:05}.gguf"), sum))
}

/// קובץ ראייה (mmproj) שנמצא ליד המודל מאפשר לו להבין תמונות.
fn vision_file(model: &str, embd: Option<u64>) -> Option<(String, bool, bool)> {
    let mut v: Vec<String> = std::fs::read_dir(parent_of(model)).ok()?.flatten().map(|e| e.path().to_string_lossy().to_string()).filter(|p| {
        let n = name_of(p).to_lowercase();
        n.contains("mmproj") && n.ends_with(".gguf")
    }).collect();
    v.sort();
    v.into_iter().find_map(|p| {
        let h = header(Path::new(&p)).ok()?;
        let dim = h.get("clip.vision.projection_dim").or(h.get("clip.audio.projection_dim")).and_then(|x| x.as_u64());
        // קובץ של מודל אחר שנמצא באותה תיקייה
        if let (Some(a), Some(b)) = (dim, embd) {
            if a != b {
                return None;
            }
        }
        let has = |k: &str| h.get(k).is_some_and(|x| x == true);
        Some((p, has("clip.has_vision_encoder") || !h.contains_key("clip.has_audio_encoder"), has("clip.has_audio_encoder")))
    })
}

pub fn inspect(path: &str) -> R<Value> {
    if !path.to_lowercase().ends_with(".gguf") {
        return Err("יש לבחור קובץ מודל בסיומת gguf".into());
    }
    let (path, size) = parts(path)?;
    let h = header(Path::new(&path))?;
    let arch = h.get("general.architecture").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if arch.is_empty() || arch == "clip" || h.get("general.type").is_some_and(|t| t == "mmproj" || t == "adapter") {
        return Err("זה קובץ עזר ולא מודל שיחה. יש לבחור את קובץ המודל עצמו".into());
    }
    let n = |k: &str| h.get(&format!("{arch}.{k}")).and_then(|v| v.as_u64());
    if n("pooling_type").is_some_and(|x| x > 0) || arch.contains("bert") {
        return Err("זה מודל לחיפוש ולא לשיחה. יש לבחור מודל שיחה".into());
    }
    let v = vision_file(&path, n("embedding_length"));
    let file = name_of(&path);
    Ok(json!({
        "path": path, "size": size, "arch": arch, "name": h.get("general.name").and_then(|v| v.as_str()).filter(|s| s.trim().len() > 2).unwrap_or(file.trim_end_matches(".gguf")),
        "ctx": n("context_length").unwrap_or(4096), "experts": n("expert_count").unwrap_or(0), "template": h.contains_key("tokenizer.chat_template"),
        "mmproj": v.as_ref().map(|x| x.0.clone()), "vision": v.as_ref().is_some_and(|x| x.1), "audio": v.as_ref().is_some_and(|x| x.2),
    }))
}

/* ---------- בחירה ומצב ---------- */

pub fn on(app: &App) -> bool {
    app.db.get("ai_source").is_some_and(|v| v == "local")
}
pub fn model(app: &App) -> Option<Value> {
    app.db.get("local_model").filter(|m| m["path"].is_string())
}
pub fn ready(app: &App) -> bool {
    model(app).is_some_and(|m| Path::new(m["path"].as_str().unwrap_or("")).is_file()) && platform::engine().is_some()
}
pub fn name(app: &App) -> String {
    model(app).and_then(|m| m["name"].as_str().map(String::from)).unwrap_or_default()
}
/// חלון ההקשר: לפי בחירת המשתמש, או לפי הזיכרון והמודל.
pub fn context(app: &App) -> u64 {
    let max = model(app).and_then(|m| m["ctx"].as_u64()).unwrap_or(4096).max(2048);
    let auto = match platform::memory() >> 20 { 0..=5200 => 4096, 5201..=9500 => 8192, 9501..=18000 => 16384, _ => 32768 };
    app.db.get("local_ctx").and_then(|v| v.as_u64()).filter(|v| *v >= 2048).unwrap_or(auto).min(max)
}
pub fn view(app: &App) -> Value {
    let mem = platform::memory();
    let m = model(app).map(|mut m| {
        let (s, x) = (m["size"].as_u64().unwrap_or(0), m["experts"].as_u64().unwrap_or(0));
        m["exists"] = Path::new(m["path"].as_str().unwrap_or("")).is_file().into();
        m["fit"] = if s < mem / 10 * 6 { "good" } else if x > 0 { "stream" } else if s < mem / 10 * 9 { "tight" } else { "big" }.into();
        m
    });
    let g = STATE.0.lock().unwrap();
    json!({"on": on(app), "engine": platform::engine().is_some(), "model": m, "memory": mem, "context": context(app), "state": g.state, "error": g.error})
}
pub fn choose(app: &App, path: &str) -> R<Value> {
    if path.is_empty() {
        stop();
        app.db.exec("DELETE FROM settings WHERE key IN ('local_model','ai_source')", [])?;
        app.emit("models", json!({}));
        return Ok(view(app));
    }
    if platform::engine().is_none() {
        return Err("רכיב המודלים המקומי אינו כלול בהתקנה הזו".into());
    }
    let m = inspect(&clean_path(path))?;
    stop();
    app.db.set("local_model", &m)?;
    app.emit("models", json!({}));
    Ok(view(app))
}

/* ---------- הפעלת המנוע ---------- */

struct Engine {
    child: Child,
    port: u16,
    key: String,
    tag: String,
    used: Instant,
    /// פניות פעילות; מנוע פעיל אינו נסגר
    active: usize,
}
struct State {
    e: Option<Engine>,
    state: &'static str,
    error: String,
}
static STATE: (Mutex<State>, Condvar) = (Mutex::new(State { e: None, state: "off", error: String::new() }), Condvar::new());

fn kill(e: Option<Engine>) {
    if let Some(mut e) = e {
        // ב-Unix המעטפת סוגרת את המנוע כשהצינור נסגר
        drop(e.child.stdin.take());
        #[cfg(windows)]
        let _ = e.child.kill();
        let _ = e.child.wait();
    }
}
pub fn stop() {
    let e = {
        let mut g = STATE.0.lock().unwrap();
        g.state = "off";
        g.e.take()
    };
    kill(e);
}
/// משחרר את הזיכרון אחרי זמן ללא שימוש.
pub fn tick(app: &App) {
    let min = app.db.get("local_unload").and_then(|v| v.as_u64()).unwrap_or(if cfg!(target_os = "android") { 5 } else { 15 }).max(1);
    let idle = STATE.0.lock().unwrap().e.as_ref().is_some_and(|e| e.active == 0 && e.used.elapsed().as_secs() > min * 60);
    if idle {
        stop();
        app.emit("models", json!({}));
    }
}

fn spawn(app: &App, m: &Value, ctx: u64, stream: bool) -> R<Engine> {
    let bin = platform::engine().ok_or("רכיב המודלים המקומי אינו כלול בהתקנה הזו")?;
    let port = std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).map_err(|e| io_he(&e))?.port();
    let mut k = [0u8; 24];
    getrandom::fill(&mut k).map_err(|_| "אין מקור אקראיות")?;
    let key: String = k.iter().map(|b| format!("{b:02x}")).collect();
    let path = m["path"].as_str().unwrap_or("");
    let mut a: Vec<String> = ["-m", path, "--host", "127.0.0.1", "--port", &port.to_string(), "--ctx-size", &ctx.to_string(), "--parallel", "1", "--jinja", "--no-webui", "--log-colors", "off", "--cache-reuse", "256", "--batch-size", "512"].iter().map(|s| s.to_string()).collect();
    // המעבד אינו נתפס כולו: כך המחשב נשאר זמין, והחישוב מהיר יותר מאשר על כל הליבות הווירטואליות
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let n = if n <= 4 { (n - 1).max(1) } else { (n / 2).max(4) };
    a.extend(["--threads".into(), n.to_string()]);
    if let Some(p) = m["mmproj"].as_str() {
        a.extend(["--mmproj".into(), p.into()]);
    }
    if stream {
        // תקציב לזיכרון המומחים: שליש מזיכרון המכשיר
        let mib = (platform::memory() >> 20) / 3;
        a.extend(["--moe-paging", "explicit", "--moe-cache-policy", "hybrid", "--moe-io-threads", "3", "--moe-paging-cache-mib", &mib.to_string()].iter().map(|s| s.to_string()));
    }
    let log = std::fs::File::create(app.data.join("model.log")).map_err(|e| io_he(&e))?;
    #[cfg(windows)]
    let mut c = {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new(&bin);
        // בלי חלון מסוף, ובעדיפות נמוכה מהתוכנות שבשימוש
        c.creation_flags(0x0800_0000 | 0x0000_4000);
        c
    };
    #[cfg(unix)]
    let mut c = {
        // המעטפת מחזיקה צינור לסדרנא. אם סדרנא נסגרת מכל סיבה הצינור נסגר, והמנוע נסגר איתה
        let mut c = Command::new(if cfg!(target_os = "android") { "/system/bin/sh" } else { "/bin/sh" });
        c.args(["-c", "exec 3<&0; \"$0\" \"$@\" 3<&- </dev/null & p=$!; { read x <&3; kill $p 2>/dev/null; sleep 2; kill -9 $p 2>/dev/null; } & exec 3<&-; wait $p"]).arg(&bin);
        c
    };
    c.args(&a).env("LLAMA_API_KEY", &key).stdin(Stdio::piped()).stdout(log.try_clone().map_err(|e| io_he(&e))?).stderr(log);
    let child = c.spawn().map_err(|_| "לא ניתן להפעיל את רכיב המודלים המקומי. ייתכן שתוכנת אבטחה חוסמת אותו".to_string())?;
    #[cfg(windows)]
    job(&child);
    Ok(Engine { child, port, key, tag: String::new(), used: Instant::now(), active: 0 })
}

/// המנוע נסגר יחד עם סדרנא, גם אם היא נקטעה.
#[cfg(windows)]
fn job(c: &Child) {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::JobObjects::*;
    static J: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    unsafe {
        let j = *J.get_or_init(|| {
            let j = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            let mut i: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            i.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(j, JobObjectExtendedLimitInformation, &i as *const _ as *const _, std::mem::size_of_val(&i) as u32);
            j as usize
        });
        AssignProcessToJobObject(j as _, c.as_raw_handle() as _);
    }
}

/// סיבת הכישלון מתוך היומן, בשפה מובנת.
fn why(app: &App) -> String {
    let t = std::fs::read(app.data.join("model.log")).map(|b| String::from_utf8_lossy(&b[b.len().saturating_sub(20_000)..]).to_lowercase()).unwrap_or_default();
    let has = |w: &[&str]| w.iter().any(|x| t.contains(x));
    if has(&["unknown model architecture", "unsupported model"]) {
        "המנוע אינו מכיר את סוג המודל הזה. בחרו מודל אחר".into()
    } else if has(&["failed to allocate", "bad_alloc", "out of memory", "unable to allocate", "cannot allocate"]) {
        "אין די זיכרון פנוי למודל הזה. בחרו מודל קטן יותר, או הקטינו את חלון ההקשר בהגדרות".into()
    } else if has(&["mmproj", "clip"]) && has(&["failed to load", "error"]) {
        "קובץ הראייה (mmproj) שליד המודל אינו מתאים לו. הזיזו אותו לתיקייה אחרת ונסו שוב".into()
    } else {
        "טעינת המודל נכשלה. ייתכן שהקובץ פגום או שאין די זיכרון פנוי".into()
    }
}

/// מפעיל את המנוע אם צריך, ומחזיר כתובת ומפתח. הקריאה הראשונה ממתינה לטעינת המודל.
fn acquire(app: &App, conv: Option<i64>) -> R<(u16, String)> {
    let m = model(app).ok_or("לא נבחר קובץ מודל מקומי")?;
    let path = m["path"].as_str().unwrap_or("").to_string();
    if !Path::new(&path).is_file() {
        return Err("קובץ המודל המקומי אינו נמצא במקומו. בחרו אותו מחדש בהגדרות".into());
    }
    let ctx = context(app);
    let tag = format!("{path}|{ctx}");
    let stopped = || app.stopping.load(Relaxed) || conv.is_some_and(|c| app.cancelled(c));
    let mut g = STATE.0.lock().unwrap();
    loop {
        if g.state != "loading" {
            break;
        }
        g = STATE.1.wait_timeout(g, Duration::from_millis(500)).unwrap().0;
        if stopped() {
            return Err("הטעינה הופסקה".into());
        }
    }
    if let Some(e) = g.e.as_mut() {
        if e.tag == tag && e.child.try_wait().ok().flatten().is_none() {
            e.active += 1;
            e.used = Instant::now();
            return Ok((e.port, e.key.clone()));
        }
    }
    let old = g.e.take();
    g.state = "loading";
    drop(g);
    kill(old);
    app.emit("models", json!({}));
    let big = m["experts"].as_u64().unwrap_or(0) > 0 && m["size"].as_u64().unwrap_or(0) > platform::memory() / 10 * 6;
    let r = (|| {
        let mut last = String::new();
        for stream in if big { vec![true, false] } else { vec![false] } {
            let mut e = spawn(app, &m, ctx, stream)?;
            let t = Instant::now();
            loop {
                if e.child.try_wait().ok().flatten().is_some() {
                    last = why(app);
                    break;
                }
                if stopped() || t.elapsed() > Duration::from_secs(900) {
                    kill(Some(e));
                    return Err(if stopped() { "הטעינה הופסקה" } else { "טעינת המודל נמשכה זמן רב מדי. בחרו מודל קטן יותר" }.into());
                }
                if crate::ai::agent(true)?.get(&format!("http://127.0.0.1:{}/health", e.port)).timeout(Duration::from_secs(3)).call().is_ok() {
                    return Ok(e);
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
        Err(last)
    })();
    let mut g = STATE.0.lock().unwrap();
    let r = match r {
        Ok(mut e) => {
            e.tag = tag;
            e.active = 1;
            e.used = Instant::now();
            let v = (e.port, e.key.clone());
            g.e = Some(e);
            g.state = "ready";
            g.error.clear();
            Ok(v)
        }
        Err(e) => {
            g.state = "error";
            g.error = e.clone();
            Err(e)
        }
    };
    drop(g);
    STATE.1.notify_all();
    app.emit("models", json!({}));
    r
}
fn release() {
    if let Some(e) = STATE.0.lock().unwrap().e.as_mut() {
        e.active = e.active.saturating_sub(1);
        e.used = Instant::now();
    }
}

/* ---------- תרגום הבקשות ---------- */

fn part(p: &Value, m: &Value) -> R<Option<Value>> {
    Ok(Some(match p["type"].as_str().unwrap_or("") {
        "text" => json!({"type": "text", "text": p["text"]}),
        "image" if m["vision"] == true => json!({"type": "image_url", "image_url": {"url": format!("data:{};base64,{}", p["mime_type"].as_str().unwrap_or("image/jpeg"), p["data"].as_str().unwrap_or(""))}}),
        "image" => return Err("המודל המקומי שבחרתם מבין טקסט בלבד. כדי להבין תמונות צריך להניח ליד המודל את קובץ הראייה שלו (mmproj), או לעבור ל-Gemini".into()),
        "audio" if m["audio"] == true && p["data"].is_string() => json!({"type": "input_audio", "input_audio": {"data": p["data"], "format": if p["mime_type"].as_str().is_some_and(|x| x.contains("wav")) { "wav" } else { "mp3" }}}),
        "audio" => return Err("המודל המקומי שבחרתם אינו מבין הקלטות. לתמלול אפשר לעבור ל-Gemini בהגדרות".into()),
        "document" => return Err("המודל המקומי אינו קורא קובצי PDF סרוקים. אפשר לזהות את הטקסט שלהם במכשיר, או לעבור ל-Gemini".into()),
        _ => return Ok(None),
    }))
}
fn content(v: &Value, m: &Value) -> R<Value> {
    if let Some(s) = v.as_str() {
        return Ok(s.into());
    }
    let mut p = vec![];
    for x in v.as_array().into_iter().flatten() {
        p.extend(part(x, m)?);
    }
    // תבניות שיחה ישנות מקבלות טקסט בלבד
    if p.iter().all(|x| x["type"] == "text") {
        return Ok(p.iter().filter_map(|x| x["text"].as_str()).collect::<Vec<_>>().join("\n").into());
    }
    Ok(p.into())
}

fn messages(body: &Value, m: &Value, budget: usize) -> R<Vec<Value>> {
    let input = &body["input"];
    let steps = input.as_array().is_some_and(|a| a.iter().any(|s| matches!(s["type"].as_str(), Some("user_input" | "model_output" | "function_call" | "function_result"))));
    let mut v: Vec<Value> = vec![];
    if !steps {
        v.push(json!({"role": "user", "content": content(input, m)?}));
    } else {
        for s in input.as_array().into_iter().flatten() {
            match s["type"].as_str().unwrap_or("") {
                "user_input" => v.push(json!({"role": "user", "content": content(&s["content"], m)?})),
                "model_output" => v.push(json!({"role": "assistant", "content": content(&s["content"], m)?})),
                "function_call" => {
                    let c = json!({"id": s["id"], "type": "function", "function": {"name": s["name"], "arguments": s["arguments"].to_string()}});
                    match v.last_mut() {
                        Some(l) if l["role"] == "assistant" => match l["tool_calls"].as_array_mut() {
                            Some(t) => t.push(c),
                            None => l["tool_calls"] = json!([c]),
                        },
                        _ => v.push(json!({"role": "assistant", "content": "", "tool_calls": [c]})),
                    }
                }
                "function_result" => {
                    let t: String = s["result"].as_array().into_iter().flatten().filter_map(|x| x["text"].as_str()).collect();
                    v.push(json!({"role": "tool", "tool_call_id": s["call_id"], "content": cut(&t, budget / 2)}));
                }
                _ => {}
            }
        }
    }
    // שיחה ארוכה מחלון ההקשר: התורות הישנים נשמטים, תמיד מתחילת פנייה של המשתמש
    let size = |v: &[Value]| v.iter().map(|x| x["content"].as_str().map(|s| s.chars().count()).unwrap_or(800) + x["tool_calls"].to_string().len()).sum::<usize>();
    while size(&v) > budget {
        let Some(i) = v.iter().enumerate().skip(1).find(|(_, x)| x["role"] == "user").map(|x| x.0) else { break };
        v.drain(..i);
    }
    // תור יחיד ארוך: תוצאות הכלים הראשונות מתקצרות
    for i in 0..v.len() {
        let over = size(&v);
        if over <= budget {
            break;
        }
        if let Some(s) = v[i]["content"].as_str().filter(|s| (v[i]["role"] == "tool" || v.len() == 1) && s.chars().count() > 400) {
            let n = s.chars().count();
            v[i]["content"] = cut(s, n.saturating_sub(over - budget).max(400)).into();
        }
    }
    Ok(v)
}

/// בקשה במבנה של Gemini שנענית על ידי המודל המקומי, ומוחזרת באותו מבנה.
pub fn interact(app: &App, body: &Value) -> Result<Value, AiErr> {
    let conv = body["conv"].as_i64();
    let err = |e: String| AiErr::local(&e, "local");
    let m = model(app).unwrap_or_default();
    let stage = |t: &str, part: &str| {
        if let Some(c) = conv {
            app.emit("chat_stage", json!({"conv": c, "text": t, "part": part}));
        }
    };
    if STATE.0.lock().unwrap().state != "ready" {
        stage("טוען את המודל המקומי לזיכרון", "");
    }
    let (port, key) = acquire(app, conv).map_err(err)?;
    let _g = Release;
    stage("קורא את הבקשה", "");
    let ctx = context(app) as usize;
    let sys = body["system_instruction"].as_str().unwrap_or("");
    let fixed = sys.chars().count() + body["tools"].to_string().chars().count();
    // בעברית טוקן הוא כשני תווים; רבע מהחלון נשמר לתשובה
    let mut budget = (ctx * 3 / 2).saturating_sub(fixed).max(ctx / 2);
    for attempt in 0..3 {
        let mut msgs = messages(body, &m, budget).map_err(err)?;
        if !sys.is_empty() {
            msgs.insert(0, json!({"role": "system", "content": sys}));
        }
        let mut b = json!({"messages": msgs, "stream": true, "stream_options": {"include_usage": true}, "temperature": 0.3, "max_tokens": ctx / 4, "cache_prompt": true, "return_progress": true, "reasoning_effort": "none", "chat_template_kwargs": {"enable_thinking": false}});
        if let Some(t) = body["tools"].as_array() {
            b["tools"] = t.iter().map(|t| json!({"type": "function", "function": {"name": t["name"], "description": t["description"], "parameters": t["parameters"]}})).collect();
            b["parallel_tool_calls"] = true.into();
            if body["generation_config"]["tool_choice"] == "none" {
                b["tool_choice"] = "none".into();
            }
        }
        if body["response_format"]["schema"].is_object() {
            b["response_format"] = json!({"type": "json_schema", "json_schema": {"name": "answer", "strict": true, "schema": body["response_format"]["schema"]}});
        }
        let r = crate::ai::agent(true).map_err(err)?.post(&format!("http://127.0.0.1:{port}/v1/chat/completions")).set("authorization", &format!("Bearer {key}")).timeout(Duration::from_secs(3600)).send_json(&b);
        match r {
            Ok(r) => return stream(app, conv, r, &stage),
            Err(ureq::Error::Status(s, r)) => {
                let e: Value = r.into_json().unwrap_or_default();
                let t = e["error"]["message"].as_str().unwrap_or("").to_lowercase();
                if (t.contains("context") || e["error"]["type"] == "exceed_context_size_error") && attempt < 2 {
                    budget /= 2;
                    continue;
                }
                return Err(err(if t.contains("context") { "הבקשה ארוכה מחלון ההקשר של המודל המקומי. אפשר להגדיל אותו בהגדרות, או לשאול על פחות קבצים".into() } else { format!("המודל המקומי לא הצליח להשיב ({s}): {}", cut(&t, 160)) }));
            }
            Err(_) => return Err(err(if STATE.0.lock().unwrap().e.as_mut().is_some_and(|e| e.child.try_wait().ok().flatten().is_none()) { "המודל המקומי הפסיק להשיב".into() } else { why(app) })),
        }
    }
    Err(err("הבקשה ארוכה מחלון ההקשר של המודל המקומי".into()))
}
struct Release;
impl Drop for Release {
    fn drop(&mut self) {
        release();
    }
}

fn stream(app: &App, conv: Option<i64>, r: ureq::Response, stage: &dyn Fn(&str, &str)) -> Result<Value, AiErr> {
    let (mut text, mut calls, mut usage) = (String::new(), Vec::<(String, String, String)>::new(), Value::Null);
    let mut last = Instant::now();
    for l in BufReader::new(r.into_reader()).lines() {
        if app.stopping.load(Relaxed) || conv.is_some_and(|c| app.cancelled(c)) {
            // סגירת החיבור עוצרת את החישוב במנוע
            break;
        }
        let l = l.map_err(|_| AiErr::local("המודל המקומי נסגר באמצע התשובה. ייתכן שנגמר הזיכרון הפנוי", "local"))?;
        let Some(d) = l.strip_prefix("data: ") else { continue };
        if d == "[DONE]" {
            break;
        }
        let v: Value = serde_json::from_str(d).unwrap_or_default();
        if let Some(e) = v["error"]["message"].as_str() {
            return Err(AiErr::local(&format!("המודל המקומי לא הצליח להשיב: {}", cut(e, 160)), "local"));
        }
        if v["usage"].is_object() {
            usage = v["usage"].clone();
        }
        if let (Some(n), Some(all)) = (v["prompt_progress"]["processed"].as_f64(), v["prompt_progress"]["total"].as_f64().filter(|a| *a > 0.0)) {
            stage(&format!("קורא את הבקשה, {}%", (n * 100.0 / all).min(100.0) as i64), "");
        }
        let d = &v["choices"][0]["delta"];
        text.push_str(d["content"].as_str().unwrap_or(""));
        for c in d["tool_calls"].as_array().into_iter().flatten() {
            let i = c["index"].as_u64().unwrap_or(0) as usize;
            if i > 60 {
                continue;
            }
            while calls.len() <= i {
                calls.push(Default::default());
            }
            let s = |v: &Value| v.as_str().unwrap_or("").to_string();
            calls[i].0.push_str(&s(&c["id"]));
            calls[i].1.push_str(&s(&c["function"]["name"]));
            calls[i].2.push_str(&s(&c["function"]["arguments"]));
        }
        if last.elapsed().as_millis() > 350 && (!text.is_empty() || !calls.is_empty()) {
            last = Instant::now();
            stage(if calls.is_empty() { "כותב" } else { "בוחר פעולה" }, &text);
        }
    }
    // חשיבה שחלק מהמודלים כותבים בתוך התשובה
    if let Some(i) = text.find("</think>") {
        text = text[i + 8..].trim_start().to_string();
    }
    let mut steps = vec![];
    if !text.trim().is_empty() {
        steps.push(json!({"type": "model_output", "content": [{"type": "text", "text": text}]}));
    }
    for (i, (id, n, a)) in calls.into_iter().enumerate().filter(|c| !c.1 .1.is_empty()) {
        let id = if id.is_empty() { format!("call_{}_{i}", now()) } else { id };
        steps.push(json!({"type": "function_call", "id": id, "name": n, "arguments": serde_json::from_str::<Value>(&a).unwrap_or(json!({}))}));
    }
    Ok(json!({"steps": steps, "usage": {"total_input_tokens": usage["prompt_tokens"], "total_output_tokens": usage["completion_tokens"]}}))
}

/// ניסיון אמיתי: טעינה, תשובה קצרה ומדידת קצב.
pub fn test(app: &App) -> R<Value> {
    let t = Instant::now();
    acquire(app, None)?;
    release();
    let load = t.elapsed().as_millis() as i64;
    let t = Instant::now();
    let v = interact(app, &json!({"input": "כתוב משפט אחד בעברית על סדר בקבצים."}))?;
    let s = crate::ai::output_text(&v);
    if s.trim().is_empty() {
        return Err("המודל נטען אך לא החזיר תשובה. נסו מודל אחר".into());
    }
    let n = v["usage"]["total_output_tokens"].as_f64().unwrap_or(0.0);
    Ok(json!({"text": s.trim(), "load_ms": load, "rate": (n / t.elapsed().as_secs_f64().max(0.01) * 10.0).round() / 10.0}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn translate() {
        let b = json!({"input": [{"type": "user_input", "content": [{"type": "text", "text": "א"}]}, {"type": "function_call", "id": "1", "name": "f", "arguments": {"a": 1}}, {"type": "function_result", "call_id": "1", "result": [{"type": "text", "text": "ב"}]}, {"type": "model_output", "content": [{"type": "text", "text": "ג"}]}]});
        let v = messages(&b, &Value::Null, 9000).unwrap();
        assert_eq!(v.iter().map(|x| x["role"].as_str().unwrap()).collect::<Vec<_>>(), ["user", "assistant", "tool", "assistant"]);
        assert_eq!(v[1]["tool_calls"][0]["function"]["arguments"], "{\"a\":1}");
        assert!(messages(&json!({"input": [{"type": "image", "data": ""}]}), &Value::Null, 9000).is_err());
        let long = json!({"input": [{"type": "user_input", "content": "א".repeat(500)}, {"type": "model_output", "content": "ב".repeat(500)}, {"type": "user_input", "content": "ג"}]});
        assert_eq!(messages(&long, &Value::Null, 600).unwrap().len(), 1);
    }
}
