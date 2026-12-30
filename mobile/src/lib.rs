//! הגשר בין אפליקציית האנדרואיד לליבה. בצד Java שתי פונקציות בלבד: text לפעולות ו-bytes לנתונים.
#![cfg(target_os = "android")]
use jni::{
    objects::{GlobalRef, JByteArray, JClass, JObject, JString, JThrowable, JValue},
    sys::{jbyteArray, jstring},
    JNIEnv, JavaVM,
};
use sadrana_core::{api, platform, update, util::*, App, Options};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, OnceLock};

static VM: OnceLock<(JavaVM, GlobalRef)> = OnceLock::new();
static APP: Mutex<Option<Arc<App>>> = Mutex::new(None);

fn failure(e: &mut JNIEnv) -> String {
    let x: JThrowable = match e.exception_occurred() {
        Ok(x) if !x.is_null() => x,
        _ => return "פעולת המערכת נכשלה".into(),
    };
    let _ = e.exception_clear();
    let m = e.call_method(&x, "getMessage", "()Ljava/lang/String;", &[]).and_then(|v| v.l());
    let _ = e.exception_clear();
    match m {
        Ok(m) if !m.is_null() => e.get_string(&JString::from(m)).map(|s| s.into()).unwrap_or_default(),
        _ => "פעולת המערכת נכשלה".into(),
    }
}

/// הפעלת פעולה ב-Java. חריגה שם חוזרת כהודעת שגיאה.
fn text(op: &str, a: &str, b: &str) -> R<String> {
    let (vm, c) = VM.get().ok_or("המערכת עדיין נטענת")?;
    let mut g = vm.attach_current_thread().es()?;
    g.with_local_frame(16, |e| -> Result<R<String>, jni::errors::Error> {
        let (o, a, b) = (e.new_string(op)?, e.new_string(a)?, e.new_string(b)?);
        let r = e.call_static_method(<&JClass>::from(c.as_obj()), "text", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;", &[JValue::Object(&o), JValue::Object(&a), JValue::Object(&b)]);
        Ok(match r.and_then(|v| v.l()) {
            Ok(s) if s.is_null() => Ok(String::new()),
            Ok(s) => Ok(e.get_string(&JString::from(s))?.into()),
            Err(_) => Err(failure(e)),
        })
    })
    .es()?
}
fn bytes(op: &str, d: &[u8]) -> R<Vec<u8>> {
    let (vm, c) = VM.get().ok_or("המערכת עדיין נטענת")?;
    let mut g = vm.attach_current_thread().es()?;
    g.with_local_frame(16, |e| -> Result<R<Vec<u8>>, jni::errors::Error> {
        let (o, d) = (e.new_string(op)?, e.byte_array_from_slice(d)?);
        let r = e.call_static_method(<&JClass>::from(c.as_obj()), "bytes", "(Ljava/lang/String;[B)[B", &[JValue::Object(&o), JValue::Object(&d)]);
        Ok(match r.and_then(|v| v.l()) {
            Ok(s) if s.is_null() => Ok(vec![]),
            Ok(s) => Ok(e.convert_byte_array(JByteArray::from(s))?),
            Err(_) => Err(failure(e)),
        })
    })
    .es()?
}

struct Host;
impl platform::Host for Host {
    fn seal(&self, d: &[u8], enc: bool) -> Option<Vec<u8>> {
        bytes(if enc { "seal" } else { "unseal" }, d).ok().filter(|v| !v.is_empty())
    }
    fn volumes(&self) -> Vec<(String, String, bool)> {
        let v: Value = text("volumes", "", "").ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        v.as_array().into_iter().flatten().filter_map(|x| Some((x["path"].as_str()?.into(), x["name"].as_str()?.into(), x["usb"] == true))).collect()
    }
    fn certs(&self) -> Vec<Vec<u8>> {
        // תעודות ברצף, וכל אחת עם אורכה לפניה
        let b = bytes("certs", &[]).unwrap_or_default();
        let (mut v, mut i) = (vec![], 0);
        while let Some(n) = b.get(i..i + 4).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]) as usize) {
            let Some(c) = b.get(i + 4..i + 4 + n) else { break };
            v.push(c.to_vec());
            i += 4 + n;
        }
        v
    }
}

struct Sh;
fn unit(op: &str, a: &str, b: &str) -> R<()> {
    text(op, a, b).map(|_| ())
}
impl api::Shell for Sh {
    fn open(&self, p: &str) -> R<()> {
        unit("open", p, "")
    }
    fn reveal(&self, p: &str) -> R<()> {
        unit("reveal", p, "")
    }
    fn url(&self, u: &str) -> R<()> {
        unit("url", u, "")
    }
    fn autostart(&self, on: Option<bool>) -> R<bool> {
        text("autostart", on.map(|b| if b { "1" } else { "0" }).unwrap_or(""), "").map(|s| s == "1")
    }
    fn apply(&self, k: &str, v: &Value) -> R<()> {
        unit("apply", k, &v.as_str().map(String::from).unwrap_or_else(|| v.to_string()))
    }
    fn install(&self, p: &str, _: bool) -> R<()> {
        unit("install", p, "")
    }
    fn quick(&self, main: bool) {
        let _ = unit("quick", if main { "1" } else { "" }, "");
    }
    fn features(&self) -> Value {
        text("features", "", "").ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}))
    }
    fn command(&self, n: &str) -> R<Value> {
        text("command", n, "").map(|t| serde_json::from_str(&t).unwrap_or(json!({})))
    }
    fn record(&self, op: &str) -> R<Option<(Vec<u8>, String)>> {
        bytes(&format!("rec_{op}"), &[]).map(|b| (!b.is_empty()).then(|| (b, "audio/wav".into())))
    }
}

fn js(e: &mut JNIEnv, s: &JString) -> String {
    e.get_string(s).map(|s| s.into()).unwrap_or_default()
}
fn start(data: &str, engine: &str, tmp: &str, folders: &str) -> R<()> {
    std::env::set_var("TMPDIR", tmp);
    platform::set_engine_dir(engine.into());
    platform::set_host(Box::new(Host));
    let mut g = APP.lock().unwrap();
    if g.is_some() {
        return Ok(());
    }
    let f: Vec<(String, String, String)> = serde_json::from_str(folders).es()?;
    let app = App::open(Options { data: data.into(), gemini_base: "https://generativelanguage.googleapis.com".into(), folders: Some(f), update_url: update::URL.into() })?;
    *app.notifier.lock().unwrap() = Some(Box::new(|t, x| {
        let _ = text("notify", t, x);
    }));
    *app.ocr.lock().unwrap() = Some(Box::new(|j| bytes("ocr", j).map(|b| String::from_utf8_lossy(&b).to_string())));
    app.start();
    let _ = std::fs::remove_dir_all(app.data.join("updates"));
    *g = Some(app);
    Ok(())
}
fn app() -> Option<Arc<App>> {
    APP.lock().unwrap().clone()
}

/// מחזיר טקסט ריק בהצלחה, או את תיאור התקלה.
#[no_mangle]
pub extern "system" fn Java_io_sadrana_app_Core_start(mut e: JNIEnv, c: JClass, data: JString, engine: JString, tmp: JString, folders: JString) -> jstring {
    if VM.get().is_none() {
        if let (Ok(vm), Ok(g)) = (e.get_java_vm(), e.new_global_ref(&c)) {
            let _ = VM.set((vm, g));
        }
    }
    let (d, n, t, f) = (js(&mut e, &data), js(&mut e, &engine), js(&mut e, &tmp), js(&mut e, &folders));
    let r = std::panic::catch_unwind(|| start(&d, &n, &t, &f)).unwrap_or(Err("הפעלת הליבה נכשלה".into()));
    e.new_string(r.err().unwrap_or_default()).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

/// התשובה: שני בתי מצב, בית אורך, סוג התוכן, והתוכן עצמו.
#[no_mangle]
pub extern "system" fn Java_io_sadrana_app_Core_request(mut e: JNIEnv, _: JClass, path: JString, body: JByteArray) -> jbyteArray {
    let p = js(&mut e, &path);
    let b = if body.is_null() { vec![] } else { e.convert_byte_array(&body).unwrap_or_default() };
    let r = match app() {
        Some(a) => api::handle(&a, &Sh, &p, &b),
        None => api::Reply { status: 503, mime: "application/json".into(), body: "{\"error\":\"סדרנא נסגרה. פתחו אותה מחדש\"}".into() },
    };
    let mut o = r.status.to_be_bytes().to_vec();
    o.push(r.mime.len() as u8);
    o.extend(r.mime.as_bytes());
    o.extend(r.body);
    e.byte_array_from_slice(&o).map(|a| a.into_raw()).unwrap_or(std::ptr::null_mut())
}

/// הודעות מהמעטפת: בקשות משיתוף קבצים, גרירה, נעילה והשהיית אוטומציות.
#[no_mangle]
pub extern "system" fn Java_io_sadrana_app_Core_tell(mut e: JNIEnv, _: JClass, kind: JString, data: JString) {
    let (k, d) = (js(&mut e, &kind), js(&mut e, &data));
    let v: Value = serde_json::from_str(&d).unwrap_or_default();
    let Some(a) = app() else { return };
    match k.as_str() {
        "do" => {
            a.inbox.lock().unwrap().push(v);
            a.emit("do", json!({}));
        }
        "lock" => sadrana_core::safe::lock_now(&a),
        "pause" => {
            let on = !a.db.get("automations_paused").is_some_and(|v| v == true);
            let _ = a.db.set("automations_paused", &on.into());
            a.emit("settings", json!({}));
        }
        k => a.emit(k, v),
    }
}

/// הגדרה שהמעטפת צריכה לדעת, למשל שפה.
#[no_mangle]
pub extern "system" fn Java_io_sadrana_app_Core_setting<'a>(mut e: JNIEnv<'a>, _: JClass, key: JString) -> JObject<'a> {
    let k = js(&mut e, &key);
    let v = app().and_then(|a| a.db.get(&k)).map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.to_string())).unwrap_or_default();
    e.new_string(v).map(JObject::from).unwrap_or(JObject::null())
}

#[no_mangle]
pub extern "system" fn Java_io_sadrana_app_Core_stop(_: JNIEnv, _: JClass) {
    let a = APP.lock().unwrap().take();
    if let Some(a) = a {
        a.stop();
    }
}
