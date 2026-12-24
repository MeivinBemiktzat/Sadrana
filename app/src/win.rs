//! מעטפת Windows: חלון WebView2, מגש מערכת, מופע יחיד, התראות והפעלה עם המחשב.
use sadrana_core::{api, kinds::mime_of, util::*, App, Options};
use serde_json::{json, Value};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use tao::{
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    event::{Event, StartCause, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget},
    platform::windows::{IconExtWindows, WindowBuilderExtWindows},
    window::{Icon, Theme, Window, WindowBuilder},
};
use tray_icon::{menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem}, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::{Foundation::*, System::{Registry::*, Threading::*}, UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}};
use wry::{http::Response, WebContext, WebView, WebViewBuilder};

include!(concat!(env!("OUT_DIR"), "/assets.rs"));

const AUMID: &str = "Sadrana.Desktop";
const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; media-src blob:; font-src 'self'; connect-src 'self'; form-action 'none'; base-uri 'none'";

enum Ev {
    Show,
    Quit,
    Menu(String),
    Sync,
    Theme,
    /// פתיחת חלון החיפוש המהיר
    Quick,
    /// סגירתו; אמת = גם לפתוח את החלון הראשי
    QuickClose(bool),
}

static PROXY: OnceLock<Mutex<EventLoopProxy<Ev>>> = OnceLock::new();
fn send(e: Ev) {
    if let Some(p) = PROXY.get() {
        let _ = p.lock().unwrap().send_event(e);
    }
}

fn message(text: &str) {
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide("סדרנא").as_ptr(), MB_OK | MB_ICONWARNING | MB_RTLREADING | MB_RIGHT) };
}

fn shell_open(target: &str) -> R<()> {
    let r = unsafe { ShellExecuteW(std::ptr::null_mut(), wide("open").as_ptr(), wide(target).as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) } as isize;
    match r {
        x if x > 32 => Ok(()),
        31 => Err("לא נמצאה תוכנה שפותחת קובץ מסוג זה".into()),
        _ => Err("Windows לא הצליחה לפתוח את הקובץ".into()),
    }
}

fn reg_get(root: HKEY, key: &str, name: &str) -> Option<String> {
    let mut b = [0u16; 2048];
    let mut n = (b.len() * 2) as u32;
    let name = wide(name);
    let r = unsafe { RegGetValueW(root, wide(key).as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), b.as_mut_ptr() as *mut _, &mut n) };
    (r == 0).then(|| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)])).filter(|s| !s.trim().is_empty())
}

/// הפקודה של דפדפן ברירת המחדל, מתוך הרישום.
fn browser_command() -> Option<String> {
    let id = reg_get(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\Shell\\Associations\\UrlAssociations\\https\\UserChoice", "ProgId")?;
    reg_get(HKEY_CLASSES_ROOT, &format!("{id}\\shell\\open\\command"), "")
}

/// פתיחת כתובת: כשב-Windows אין שיוך תקין לקישורים, מפעילים ישירות דפדפן מותקן.
fn open_url(u: &str) -> R<()> {
    unsafe { windows_sys::Win32::System::Com::CoInitializeEx(std::ptr::null(), 0x2 | 0x4) };
    if shell_open(u).is_ok() {
        return Ok(());
    }
    if let Some(c) = browser_command() {
        let (exe, rest) = match c.strip_prefix('"') {
            Some(r) => r.split_once('"').unwrap_or((r, "")),
            None => c.split_once(".exe").map(|(a, b)| (&c[..a.len() + 4], b)).unwrap_or((&c, "")),
        };
        let args = if rest.contains("%1") { rest.replace("%1", u) } else { format!("{rest} \"{u}\"") };
        if std::path::Path::new(exe).is_file() && std::process::Command::new(exe).raw_arg(args.trim()).spawn().is_ok() {
            return Ok(());
        }
    }
    for b in ["chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe"] {
        for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
            if let Some(p) = reg_get(root, &format!("Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{b}"), "") {
                if std::process::Command::new(p.trim_matches('"')).arg(u).spawn().is_ok() {
                    return Ok(());
                }
            }
        }
    }
    Err("לא נמצא דפדפן במחשב. העתיקו את הכתובת ופתחו אותה בדפדפן".into())
}

fn reg_set(key: &str, name: &str, val: Option<&str>) -> R<()> {
    unsafe {
        let mut h: HKEY = std::ptr::null_mut();
        if RegCreateKeyExW(HKEY_CURRENT_USER, wide(key).as_ptr(), 0, std::ptr::null(), 0, KEY_SET_VALUE, std::ptr::null(), &mut h, std::ptr::null_mut()) != 0 {
            return Err("אין גישה להגדרות Windows".into());
        }
        let r = match val {
            Some(v) => {
                let w = wide(v);
                RegSetValueExW(h, wide(name).as_ptr(), 0, REG_SZ, w.as_ptr() as *const u8, (w.len() * 2) as u32)
            }
            None => match RegDeleteValueW(h, wide(name).as_ptr()) {
                ERROR_FILE_NOT_FOUND => 0,
                r => r,
            },
        };
        RegCloseKey(h);
        if r == 0 { Ok(()) } else { Err("שמירת ההגדרה ב-Windows נכשלה".into()) }
    }
}

struct Sh;
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
impl api::Shell for Sh {
    fn open(&self, p: &str) -> R<()> {
        shell_open(p)
    }
    fn reveal(&self, p: &str) -> R<()> {
        std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", p.replace('"', ""))).spawn().map(|_| ()).map_err(|e| io_he(&e))
    }
    fn url(&self, u: &str) -> R<()> {
        open_url(u)
    }
    fn autostart(&self, on: Option<bool>) -> R<bool> {
        if let Some(on) = on {
            let exe = std::env::current_exe().map_err(|e| io_he(&e))?;
            reg_set(RUN, "Sadrana", on.then(|| format!("\"{}\" --background", exe.display())).as_deref())?;
        }
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide("Sadrana").as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
        Ok(r == 0)
    }
    fn apply(&self, k: &str, v: &Value) -> R<()> {
        match k {
            "hotkey" => return hotkey(v.as_str()),
            "context_menu" => return context_menu(v == true),
            "theme" | "font_size" => send(Ev::Theme),
            "lang" | "automations_paused" => {
                // נשמר מיד לאחר החזרה מכאן
                std::thread::spawn(|| {
                    std::thread::sleep(std::time::Duration::from_millis(400));
                    send(Ev::Sync);
                });
            }
            _ => {}
        }
        Ok(())
    }
    fn install(&self, path: &str, silent: bool) -> R<()> {
        // המתקין עצמו מבקש מסדרנא להיסגר, מחליף אותה ופותח אותה מחדש
        let mut c = std::process::Command::new(path);
        if silent {
            c.args(["/S", "/RELAUNCH"]);
        }
        c.spawn().map(|_| ()).map_err(|_| "Windows לא אפשרה להפעיל את קובץ ההתקנה".into())
    }
    fn quick(&self, main: bool) {
        send(Ev::QuickClose(main));
    }
}

/// קיצור מקשים כללי, למשל "ctrl+shift+space". ריק מבטל.
fn hotkey(keys: Option<&str>) -> R<()> {
    static T: Mutex<u32> = Mutex::new(0);
    let mut t = T.lock().unwrap();
    if *t != 0 {
        unsafe { PostThreadMessageW(*t, WM_QUIT, 0, 0) };
        *t = 0;
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
    let Some(k) = keys.filter(|k| !k.is_empty()) else { return Ok(()) };
    let (mut m, mut vk) = (MOD_NOREPEAT, 0u32);
    for p in k.split('+') {
        match p {
            "ctrl" => m |= MOD_CONTROL,
            "shift" => m |= MOD_SHIFT,
            "alt" => m |= MOD_ALT,
            "win" => m |= MOD_WIN,
            "space" => vk = VK_SPACE as u32,
            x if x.len() == 1 && x.as_bytes()[0].is_ascii_alphanumeric() => vk = x.to_ascii_uppercase().as_bytes()[0] as u32,
            _ => return Err("קיצור מקשים לא תקין".into()),
        }
    }
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || unsafe {
        let mut msg: MSG = std::mem::zeroed();
        // יוצר את תור ההודעות של התהליכון לפני שמדווחים את מזההו
        PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
        let ok = RegisterHotKey(std::ptr::null_mut(), 1, m, vk) != 0;
        let _ = tx.send(ok.then(|| GetCurrentThreadId()));
        while ok && GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if msg.message == WM_HOTKEY {
                send(Ev::Quick);
            }
        }
        if ok {
            UnregisterHotKey(std::ptr::null_mut(), 1);
        }
    });
    *t = rx.recv().ok().flatten().ok_or("תוכנה אחרת כבר משתמשת בקיצור הזה. בחרו קיצור אחר")?;
    Ok(())
}

const MENUS: &[(&str, &[(&str, &str)])] = &[
    ("Software\\Classes\\*\\shell\\Sadrana", &[("ask", "לשאול את סדרנא על הקובץ"), ("rename", "שם חדש לפי התוכן"), ("read", "קריאת טקסט מהקובץ"), ("tools", "כלי PDF והמרה"), ("private", "סימון כפרטי")]),
    ("Software\\Classes\\Directory\\shell\\Sadrana", &[("open", "פתיחה בסדרנא"), ("ask", "לשאול את סדרנא על התיקייה"), ("organize", "ארגון התיקייה"), ("map", "מה תופס מקום")]),
];
fn context_menu(on: bool) -> R<()> {
    for (k, _) in MENUS {
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(k).as_ptr()) };
    }
    if on {
        let exe = std::env::current_exe().map_err(|e| io_he(&e))?.display().to_string();
        for (k, verbs) in MENUS {
            reg_set(k, "MUIVerb", Some("סדרנא"))?;
            reg_set(k, "Icon", Some(&format!("{exe},0")))?;
            reg_set(k, "SubCommands", Some(""))?;
            for (i, (v, t)) in verbs.iter().enumerate() {
                let s = format!("{k}\\shell\\{i:02}{v}");
                reg_set(&s, "MUIVerb", Some(t))?;
                reg_set(&format!("{s}\\command"), "", Some(&format!("\"{exe}\" --do {v} \"%1\"")))?;
            }
        }
    }
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null()) };
    Ok(())
}

/// בקשה מהתפריט הימני נכתבת לקובץ, והמופע הפעיל אוסף אותה.
fn drop_request(verb: &str, path: &str) {
    let d = data_dir().join("inbox");
    let _ = std::fs::create_dir_all(&d);
    let t = d.join(format!("{}-{}.tmp", now(), std::process::id()));
    if std::fs::write(&t, json!({"verb": verb, "path": path}).to_string()).is_ok() {
        let _ = std::fs::rename(&t, t.with_extension("json"));
    }
}
fn collect_requests(app: &Arc<App>) {
    let a = app.clone();
    std::thread::spawn(move || {
        // סימון של כמה קבצים מגיע מ-Windows כבקשה נפרדת לכל קובץ
        std::thread::sleep(std::time::Duration::from_millis(450));
        let mut m: Vec<(String, Vec<String>)> = vec![];
        for e in std::fs::read_dir(data_dir().join("inbox")).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")) {
            let v: Value = std::fs::read(e.path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
            let _ = std::fs::remove_file(e.path());
            let (Some(k), Some(p)) = (v["verb"].as_str(), v["path"].as_str()) else { continue };
            match m.iter_mut().find(|x| x.0 == k) {
                Some(x) => x.1.push(clean_path(p)),
                None => m.push((k.into(), vec![clean_path(p)])),
            }
        }
        if !m.is_empty() {
            a.inbox.lock().unwrap().extend(m.into_iter().map(|(k, p)| json!({"verb": k, "paths": p})));
            a.emit("do", json!({}));
        }
    });
}

/// זיהוי טקסט של Windows, מקומי לגמרי. תומך בשפות שהותקנו ב-Windows; עברית אינה ביניהן.
fn ocr(jpeg: &[u8]) -> R<String> {
    use windows::{Graphics::Imaging::*, Media::Ocr::OcrEngine, Storage::Streams::*};
    unsafe { windows_sys::Win32::System::Com::CoInitializeEx(std::ptr::null(), 0) };
    let run = || -> windows::core::Result<String> {
        let s = InMemoryRandomAccessStream::new()?;
        let w = DataWriter::CreateDataWriter(&s.GetOutputStreamAt(0)?)?;
        w.WriteBytes(jpeg)?;
        w.StoreAsync()?.get()?;
        w.FlushAsync()?.get()?;
        let b = BitmapDecoder::CreateAsync(&s)?.get()?.GetSoftwareBitmapConvertedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied)?.get()?;
        let r = OcrEngine::TryCreateFromUserProfileLanguages()?.RecognizeAsync(&b)?.get()?;
        let mut out = vec![];
        for l in r.Lines()? {
            out.push(l.Text()?.to_string());
        }
        Ok(out.join("\n"))
    };
    run().map_err(|_| "זיהוי הטקסט של Windows נכשל. ייתכן שלא מותקנת ב-Windows חבילת שפה לזיהוי טקסט".into())
}

fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or(std::env::temp_dir()).join("Sadrana")
}

/// מופע יחיד: הפעלה נוספת מעבירה את החלון הקיים לחזית.
fn single(quit: bool, proxy: &EventLoopProxy<Ev>) -> bool {
    unsafe {
        let show = CreateEventW(std::ptr::null(), 0, 0, wide("Local\\SadranaShow").as_ptr());
        let exists = GetLastError() == ERROR_ALREADY_EXISTS;
        let bye = CreateEventW(std::ptr::null(), 0, 0, wide("Local\\SadranaQuit").as_ptr());
        if exists || quit {
            if exists {
                AllowSetForegroundWindow(ASFW_ANY);
                SetEvent(if quit { bye } else { show });
            }
            return false;
        }
        let (a, b, p) = (show as usize, bye as usize, proxy.clone());
        std::thread::spawn(move || loop {
            let h = [a as HANDLE, b as HANDLE];
            let _ = p.send_event(if WaitForMultipleObjects(2, h.as_ptr(), 0, INFINITE) == WAIT_OBJECT_0 { Ev::Show } else { Ev::Quit });
        });
        true
    }
}

struct Ui {
    window: Window,
    web: WebView,
}

fn dark(app: &App, sys: Theme) -> bool {
    match app.db.get("theme").as_ref().and_then(|v| v.as_str()) {
        Some("dark") => true,
        Some("system") => sys == Theme::Dark,
        _ => false,
    }
}
fn forced(app: &App) -> Option<Theme> {
    match app.db.get("theme").as_ref().and_then(|v| v.as_str()) {
        Some("dark") => Some(Theme::Dark),
        Some("system") => None,
        _ => Some(Theme::Light),
    }
}
/// גודל הטקסט: כל הממשק מוגדל יחד, כמו בדפדפן.
fn zoom(app: &App) -> f64 {
    match app.db.get("font_size").as_ref().and_then(|v| v.as_str()) {
        Some("small") => 0.9,
        Some("large") => 1.13,
        Some("huge") => 1.28,
        _ => 1.0,
    }
}
fn title(app: &App) -> &'static str {
    if app.english() { "Sadrana" } else { "סדרנא" }
}

fn web(app: &Arc<App>, window: &Window, ctx: &mut WebContext, page: &str) -> Result<WebView, String> {
    let (a, d) = (app.clone(), app.clone());
    let bg = if dark(app, window.theme()) { (20, 27, 29, 255) } else { (245, 247, 246, 255) };
    WebViewBuilder::new_with_web_context(ctx)
        .with_background_color(bg)
        .with_devtools(false)
        .with_drag_drop_handler(move |e| {
            // הנתיבים בלבד עוברים לממשק; הקבצים עצמם אינם נקראים
            let p = |v: Vec<PathBuf>| v.iter().map(|x| clean_path(&x.to_string_lossy())).collect::<Vec<_>>();
            match e {
                wry::DragDropEvent::Enter { paths, .. } => d.emit("drag", json!({"on": true, "count": paths.len()})),
                wry::DragDropEvent::Drop { paths, .. } => d.emit("drag", json!({"on": false, "paths": p(paths)})),
                wry::DragDropEvent::Leave => d.emit("drag", json!({"on": false})),
                _ => {}
            }
            true
        })
        .with_navigation_handler(|u| u.starts_with("http://sadrana.localhost") || u.starts_with("sadrana://"))
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .with_asynchronous_custom_protocol("sadrana".into(), move |_, req, res| {
            let a = a.clone();
            // כל בקשה בתהליכון משלה, כדי שהמתנה לאירועים לא תעכב את הממשק
            std::thread::spawn(move || {
                let p = req.uri().path().to_string();
                let (st, mime, body) = if p.starts_with("/api/") || p.starts_with("/thumb/") {
                    let r = api::handle(&a, &Sh, &p, req.body());
                    (r.status, r.mime, r.body)
                } else {
                    let n = if p == "/" || p == "/quick" { "index.html" } else { &p[1..] };
                    match ASSETS.iter().find(|x| x.0 == n) {
                        Some(x) => (200, mime_of(n.rsplit('.').next().unwrap_or("")).to_string(), x.1.to_vec()),
                        None => (404, "text/plain".into(), vec![]),
                    }
                };
                res.respond(Response::builder().status(st).header("content-type", mime).header("content-security-policy", CSP).header("cache-control", if p.starts_with("/thumb/") { "max-age=3600" } else { "no-store" }).body(body).unwrap());
            });
        })
        .with_url(format!("sadrana://localhost{page}"))
        .build(window)
        .map_err(|e| e.to_string())
        .inspect(|w| {
            let _ = w.zoom(zoom(app));
        })
}

/// חלון קטן וצף לחיפוש מכל מקום ב-Windows.
fn open_quick(target: &EventLoopWindowTarget<Ev>, app: &Arc<App>, ctx: &mut WebContext) -> Result<Ui, String> {
    let m = target.primary_monitor().ok_or("monitor")?;
    let k = m.scale_factor();
    let (z, p) = (m.size(), m.position());
    let w = (700.0 * k).min(z.width as f64 * 0.94);
    let h = (520.0 * k).min(z.height as f64 * 0.7);
    let window = WindowBuilder::new()
        .with_title(title(app))
        .with_decorations(false)
        .with_always_on_top(true)
        .with_skip_taskbar(true)
        .with_resizable(false)
        .with_undecorated_shadow(true)
        .with_theme(forced(app))
        .with_inner_size(PhysicalSize::new(w as u32, h as u32))
        .with_position(PhysicalPosition::new(p.x + ((z.width as f64 - w) / 2.0) as i32, p.y + (z.height as f64 * 0.16) as i32))
        .with_visible(false)
        .build(target)
        .map_err(|e| e.to_string())?;
    let v = web(app, &window, ctx, "/quick")?;
    window.set_visible(true);
    window.set_focus();
    let _ = v.focus();
    Ok(Ui { window, web: v })
}

fn open_window(target: &EventLoopWindowTarget<Ev>, app: &Arc<App>, ctx: &mut WebContext) -> Result<Ui, String> {
    let s = app.db.get("window").unwrap_or(Value::Null);
    let icon = Icon::from_resource(1, None).ok();
    let (sw, sh) = target.primary_monitor().map(|m| m.size().to_logical::<f64>(m.scale_factor()).into()).unwrap_or((1920.0, 1080.0));
    let mut b = WindowBuilder::new()
        .with_title(title(app))
        .with_theme(forced(app))
        .with_min_inner_size(LogicalSize::new(720.0, 520.0))
        .with_inner_size(LogicalSize::new(1320f64.min(sw * 0.94), 860f64.min(sh * 0.86)))
        .with_window_icon(icon.clone())
        .with_taskbar_icon(icon)
        .with_visible(false);
    if let (Some(w), Some(h)) = (s["w"].as_u64(), s["h"].as_u64()) {
        b = b.with_inner_size(PhysicalSize::new(w as u32, h as u32));
    }
    if let (Some(x), Some(y)) = (s["x"].as_i64(), s["y"].as_i64()) {
        // רק אם המסך שבו היה החלון עדיין מחובר
        if target.available_monitors().any(|m| {
            let (p, z) = (m.position(), m.size());
            x >= p.x as i64 - 50 && x < p.x as i64 + z.width as i64 - 100 && y >= p.y as i64 - 10 && y < p.y as i64 + z.height as i64 - 100
        }) {
            b = b.with_position(PhysicalPosition::new(x as i32, y as i32));
        }
    }
    let window = b.with_maximized(s["max"] == true).build(target).map_err(|e| e.to_string())?;
    let web = web(app, &window, ctx, "/")?;
    window.set_visible(true);
    window.set_focus();
    Ok(Ui { window, web: web })
}

fn save_window(app: &App, w: &Window) {
    if w.is_minimized() {
        return;
    }
    let old = app.db.get("window").unwrap_or(json!({}));
    let v = if w.is_maximized() {
        let mut o = old;
        o["max"] = true.into();
        o
    } else {
        let (s, p) = (w.inner_size(), w.outer_position().unwrap_or_default());
        json!({"w": s.width, "h": s.height, "x": p.x, "y": p.y, "max": false})
    };
    let _ = app.db.set("window", &v);
}

/// בדיקה עצמית לבנייה: מפעילה רכיבים תלויי Windows ומחזירה קוד יציאה.
fn selftest() -> R<()> {
    let k = sadrana_core::secret::seal("בדיקה-secret")?;
    if k.contains("secret") || sadrana_core::secret::open(&k).as_deref() != Some("בדיקה-secret") {
        return Err("DPAPI".into());
    }
    if ASSETS.iter().filter(|a| a.0 == "index.html" || a.0 == "app.js" || a.0 == "app.css").count() != 3 {
        return Err("קובצי ממשק חסרים".into());
    }
    if sadrana_core::search::drives().is_empty() {
        return Err("כוננים".into());
    }
    let d = std::env::temp_dir().join(format!("sadrana-selftest-{}", std::process::id()));
    let app = App::open(Options { data: d.clone(), gemini_base: "http://127.0.0.1:9".into(), folders: None, update_url: sadrana_core::update::URL.into() })?;
    let r = api::handle(&app, &Sh, "/api/boot", b"{}");
    if !String::from_utf8_lossy(&r.body).starts_with("{\"ok\"") {
        return Err(String::from_utf8_lossy(&r.body).to_string());
    }
    app.stop();
    drop(app);
    let _ = std::fs::remove_dir_all(d);
    Ok(())
}

pub fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |x: &str| args.iter().any(|a| a == x);
    if has("--selftest") {
        if let Err(e) = selftest() {
            let _ = std::fs::write(std::env::temp_dir().join("sadrana-selftest.txt"), &e);
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    let el = EventLoopBuilder::<Ev>::with_user_event().build();
    let proxy = el.create_proxy();
    let _ = PROXY.set(Mutex::new(el.create_proxy()));
    if let [d, v, p] = args.as_slice() {
        if d == "--do" {
            drop_request(v, p);
        }
    }
    if !single(has("--quit"), &proxy) {
        return;
    }
    let data = data_dir();
    let _ = std::fs::create_dir_all(&data);
    let log = data.join("sadrana.log");
    std::panic::set_hook(Box::new(move |i| {
        use std::io::Write;
        if std::fs::metadata(&log).map(|m| m.len() > 1 << 20).unwrap_or(false) {
            let _ = std::fs::remove_file(&log);
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&log) {
            let _ = writeln!(f, "{} {i}", fmt_date(now()));
        }
    }));
    let app = match App::open(Options { data: data.clone(), gemini_base: "https://generativelanguage.googleapis.com".into(), folders: None, update_url: sadrana_core::update::URL.into() }) {
        Ok(a) => a,
        Err(e) => {
            message(&format!("לא ניתן לפתוח את מאגר הנתונים של סדרנא.\n{e}"));
            return;
        }
    };
    let p = proxy.clone();
    *app.notifier.lock().unwrap() = Some(Box::new(move |title, text| {
        let p = p.clone();
        let _ = tauri_winrt_notification::Toast::new(AUMID).title(title).text1(text).on_activated(move |_| { let _ = p.send_event(Ev::Show); Ok(()) }).show();
    }));
    *app.ocr.lock().unwrap() = Some(Box::new(ocr));
    app.start();
    if let Some(k) = app.db.get("hotkey").as_ref().and_then(|v| v.as_str()) {
        if let Err(e) = hotkey(Some(k)) {
            app.emit("error", json!({"text": e}));
        }
    }
    // התוכנה אולי הותקנה בתיקייה אחרת: התפריט הימני מתעדכן לנתיב הנוכחי
    if app.db.get("context_menu").is_some_and(|v| v == true) {
        let _ = context_menu(true);
    }
    let _ = std::fs::remove_dir_all(data.join("updates"));

    let (p1, p2) = (proxy.clone(), proxy.clone());
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| { let _ = p1.send_event(Ev::Menu(e.id.0)); }));
    TrayIconEvent::set_event_handler(Some(move |e| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            let _ = p2.send_event(Ev::Show);
        } else if let TrayIconEvent::Enter { .. } = e {
            let _ = p2.send_event(Ev::Sync);
        }
    }));

    let background = has("--background");
    let mut tray: Option<TrayIcon> = None;
    let mut ui: Option<Ui> = None;
    let mut quick: Option<Ui> = None;
    let mut ctx = WebContext::new(Some(data.join("webview")));
    let paused = |a: &App| a.db.get("automations_paused").is_some_and(|v| v == true);
    let pause_text = move |a: &App| match (paused(a), a.english()) {
        (true, false) => "חידוש האוטומציות",
        (false, false) => "השהיית האוטומציות",
        (true, true) => "Resume automations",
        (false, true) => "Pause automations",
    };
    let pause_item = MenuItem::with_id("pause", pause_text(&app), true, None);
    let open_item = MenuItem::with_id("open", if app.english() { "Open Sadrana" } else { "פתיחת סדרנא" }, true, None);
    let quit_item = MenuItem::with_id("quit", if app.english() { "Quit" } else { "יציאה" }, true, None);
    el.run(move |ev, target, flow| {
        *flow = ControlFlow::Wait;
        let mut show = false;
        let mut quit = false;
        match ev {
            Event::NewEvents(StartCause::Init) => {
                let m = Menu::new();
                let _ = m.append_items(&[&open_item, &pause_item, &PredefinedMenuItem::separator(), &quit_item]);
                let mut b = TrayIconBuilder::new().with_tooltip("סדרנא").with_menu(Box::new(m)).with_menu_on_left_click(false);
                if let Ok(i) = tray_icon::Icon::from_resource(1, None) {
                    b = b.with_icon(i);
                }
                tray = b.build().ok();
                show = !background;
            }
            Event::UserEvent(Ev::Show) => show = true,
            Event::UserEvent(Ev::Quit) => quit = true,
            // ייתכן שההשהיה שונתה ממסך ההגדרות
            Event::UserEvent(Ev::Sync) => {
                pause_item.set_text(pause_text(&app));
                open_item.set_text(if app.english() { "Open Sadrana" } else { "פתיחת סדרנא" });
                quit_item.set_text(if app.english() { "Quit" } else { "יציאה" });
                if let Some(u) = &ui {
                    u.window.set_title(title(&app));
                }
            }
            Event::UserEvent(Ev::Theme) => {
                // ההגדרה נשמרת מיד לאחר מכן, ולכן הקריאה מושהית לרגע
                std::thread::sleep(std::time::Duration::from_millis(120));
                if let Some(u) = &ui {
                    u.window.set_theme(forced(&app));
                    let _ = u.web.zoom(zoom(&app));
                }
            }
            Event::UserEvent(Ev::Quick) => {
                if quick.take().is_none() {
                    quick = open_quick(target, &app, &mut ctx).ok();
                }
            }
            Event::UserEvent(Ev::QuickClose(main)) => {
                quick = None;
                show = main;
            }
            Event::WindowEvent { window_id, event: WindowEvent::Focused(false) | WindowEvent::CloseRequested, .. } if quick.as_ref().is_some_and(|q| q.window.id() == window_id) => {
                // המיקוד עובר בין החלון לתוכן שלו; סוגרים רק אם עבר לתוכנה אחרת
                let me = quick.as_ref().map(|q| tao::platform::windows::WindowExtWindows::hwnd(&q.window) as usize).unwrap_or(0);
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(180));
                    let f = unsafe { GetForegroundWindow() } as usize;
                    if f != me {
                        send(Ev::QuickClose(false));
                    }
                });
            }
            Event::UserEvent(Ev::Menu(m)) => match m.as_str() {
                "open" => show = true,
                "quit" => quit = true,
                "pause" => {
                    let on = !paused(&app);
                    let _ = app.db.set("automations_paused", &on.into());
                    pause_item.set_text(pause_text(&app));
                    app.emit("settings", json!({}));
                }
                _ => {}
            },
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                if let Some(u) = &ui {
                    save_window(&app, &u.window);
                }
                if app.db.get("keep_tray").is_none_or(|v| v != false) && tray.is_some() {
                    // החלון נסגר ומשחרר את הזיכרון; רכיבי הרקע ממשיכים לפעול
                    ui = None;
                    sadrana_core::safe::lock_now(&app);
                    if app.db.get("minimized_notice").is_none() {
                        let _ = app.db.set("minimized_notice", &true.into());
                        app.notify("סדרנא ממשיכה לפעול ברקע", "האוטומציות והאינדקס פעילים. לפתיחה או ליציאה – האייקון שליד השעון.");
                    }
                } else {
                    quit = true;
                }
            }
            _ => {}
        }
        if show {
            collect_requests(&app);
            match &ui {
                Some(u) => {
                    u.window.set_minimized(false);
                    u.window.set_focus();
                }
                None => match open_window(target, &app, &mut ctx) {
                    Ok(u) => ui = Some(u),
                    Err(e) => {
                        message(&format!("לא ניתן להציג את החלון. נדרש רכיב Microsoft Edge WebView2, שכלול ב-Windows 11 וברוב מחשבי Windows 10.\nעמוד ההורדה הרשמי ייפתח כעת.\n\n{e}"));
                        let _ = open_url("https://developer.microsoft.com/microsoft-edge/webview2/");
                        quit = true;
                    }
                },
            }
        }
        if quit {
            if let Some(u) = ui.take() {
                save_window(&app, &u.window);
            }
            quick = None;
            tray = None;
            app.stop();
            *flow = ControlFlow::Exit;
        }
    });
}
