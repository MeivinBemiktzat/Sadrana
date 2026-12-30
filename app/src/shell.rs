//! המעטפת המשותפת לכל מערכות המחשב: חלונות, מגש, חיפוש מהיר ובקשות מהתפריט הימני.
use crate::os;
use sadrana_core::{api, kinds::mime_of, util::*, App, Options};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use tao::{
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    event::{Event, StartCause, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget},
    window::{Theme, Window, WindowBuilder},
};
use tray_icon::{menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem}, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use wry::{http::Response, WebContext, WebView, WebViewBuilder};

include!(concat!(env!("OUT_DIR"), "/assets.rs"));

const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; media-src blob:; font-src 'self'; connect-src 'self'; form-action 'none'; base-uri 'none'";

pub enum Ev {
    Show,
    Quit,
    Menu(String),
    Sync,
    Theme,
    /// פתיחת חלון החיפוש המהיר
    Quick,
    /// סגירתו; אמת = גם לפתוח את החלון הראשי
    QuickClose(bool),
    /// החלון המהיר איבד מיקוד
    QuickBlur,
    /// הודעת תקלה מהמעטפת
    #[allow(dead_code)]
    Fail(String),
    /// רישום קיצור מקשים, שמותר רק בתהליכון הראשי
    #[cfg(not(windows))]
    Hotkey(Option<String>, std::sync::mpsc::Sender<R<()>>),
}

static PROXY: OnceLock<Mutex<EventLoopProxy<Ev>>> = OnceLock::new();
pub fn send(e: Ev) {
    if let Some(p) = PROXY.get() {
        let _ = p.lock().unwrap().send_event(e);
    }
}

/// בקשה מהתפריט הימני נכתבת לקובץ, והמופע הפעיל אוסף אותה.
fn drop_request(verb: &str, path: &str) {
    let d = os::data_dir().join("inbox");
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
        for e in std::fs::read_dir(os::data_dir().join("inbox")).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")) {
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
    let b = WebViewBuilder::new_with_web_context(ctx)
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
        .with_url(format!("sadrana://localhost{page}"));
    // ב-WebKitGTK הטיפול בכתובות שייך להקשר המשותף, והוא נרשם פעם אחת לכל החלונות
    static ONCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let b = if cfg!(target_os = "linux") && ONCE.swap(true, std::sync::atomic::Ordering::Relaxed) {
        b
    } else {
        b.with_asynchronous_custom_protocol("sadrana".into(), move |_, req, res| {
            let a = a.clone();
            // כל בקשה בתהליכון משלה, כדי שהמתנה לאירועים לא תעכב את הממשק
            std::thread::spawn(move || {
                let p = req.uri().path().to_string();
                let (st, mime, body) = if p.starts_with("/api/") || p.starts_with("/thumb/") {
                    let r = api::handle(&a, &os::Sh, &p, req.body());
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
    };
    os::build(b, window)
        .map_err(|e| e.to_string())
        .inspect(|w| {
            let _ = w.zoom(zoom(app));
        })
}

/// ב-Wayland אין מסך שמוגדר כראשי.
fn monitor(target: &EventLoopWindowTarget<Ev>) -> Option<tao::monitor::MonitorHandle> {
    target.primary_monitor().or_else(|| target.available_monitors().next())
}

/// חלון קטן וצף לחיפוש מכל מקום.
fn open_quick(target: &EventLoopWindowTarget<Ev>, app: &Arc<App>, ctx: &mut WebContext) -> Result<Ui, String> {
    let m = monitor(target).ok_or("monitor")?;
    let k = m.scale_factor();
    let (z, p) = (m.size(), m.position());
    let w = (700.0 * k).min(z.width as f64 * 0.94);
    let h = (520.0 * k).min(z.height as f64 * 0.7);
    let window = os::quick_window(WindowBuilder::new())
        .with_title(title(app))
        .with_decorations(false)
        .with_always_on_top(true)
        .with_resizable(false)
        .with_theme(forced(app))
        .with_inner_size(PhysicalSize::new(w as u32, h as u32))
        .with_position(PhysicalPosition::new(p.x + ((z.width as f64 - w) / 2.0) as i32, p.y + (z.height as f64 * 0.16) as i32))
        .with_visible(false)
        .build(target)
        .map_err(|e| e.to_string())?;
    let v = web(app, &window, ctx, "/quick")?;
    window.set_visible(true);
    window.set_focus();
    #[cfg(target_os = "linux")]
    os::focus(&window);
    let _ = v.focus();
    Ok(Ui { window, web: v })
}

fn open_window(target: &EventLoopWindowTarget<Ev>, app: &Arc<App>, ctx: &mut WebContext) -> Result<Ui, String> {
    let s = app.db.get("window").unwrap_or(Value::Null);
    let (sw, sh) = monitor(target).map(|m| m.size().to_logical::<f64>(m.scale_factor()).into()).unwrap_or((1920.0, 1080.0));
    let mut b = os::main_window(WindowBuilder::new())
        .with_title(title(app))
        .with_theme(forced(app))
        .with_min_inner_size(LogicalSize::new(720.0, 520.0))
        .with_inner_size(LogicalSize::new(1320f64.min(sw * 0.94), 860f64.min(sh * 0.86)))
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
    Ok(Ui { window, web })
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

/// בדיקה עצמית לבנייה: מפעילה את הרכיבים תלויי המערכת ומחזירה קוד יציאה.
fn selftest() -> R<()> {
    if ASSETS.iter().filter(|a| a.0 == "index.html" || a.0 == "app.js" || a.0 == "app.css").count() != 3 {
        return Err("קובצי ממשק חסרים".into());
    }
    if sadrana_core::platform::engine().is_none() {
        return Err("מנוע המודלים".into());
    }
    if sadrana_core::search::drives().is_empty() {
        return Err("כוננים".into());
    }
    let d = std::env::temp_dir().join(format!("sadrana-selftest-{}", std::process::id()));
    let app = App::open(Options { data: d.clone(), gemini_base: "http://127.0.0.1:9".into(), folders: None, update_url: sadrana_core::update::URL.into() })?;
    let k = sadrana_core::secret::seal("בדיקה-secret")?;
    if k.contains("secret") || sadrana_core::secret::open(&k).as_deref() != Some("בדיקה-secret") {
        return Err("הצפנה".into());
    }
    let r = api::handle(&app, &os::Sh, "/api/boot", b"{}");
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
    os::prepare();
    let el = EventLoopBuilder::<Ev>::with_user_event().build();
    let proxy = el.create_proxy();
    let _ = PROXY.set(Mutex::new(el.create_proxy()));
    if let [d, v, paths @ ..] = args.as_slice() {
        if d == "--do" {
            for p in paths {
                // מנהלי קבצים מסוימים מעבירים שם יחסי לתיקייה הנוכחית
                drop_request(v, &std::path::absolute(p).map(|x| x.to_string_lossy().to_string()).unwrap_or(p.clone()));
            }
        }
    }
    if !os::single(if has("--quit") { "quit" } else if has("--quick") { "quick" } else { "show" }, &proxy) {
        return;
    }
    let data = os::data_dir();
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
            os::message(&format!("לא ניתן לפתוח את מאגר הנתונים של סדרנא.\n{e}"));
            return;
        }
    };
    let p = proxy.clone();
    *app.notifier.lock().unwrap() = Some(Box::new(move |title, text| os::notify(&p, title, text)));
    if os::ocr_ready() {
        *app.ocr.lock().unwrap() = Some(Box::new(os::ocr));
    }
    app.start();
    if let Some(k) = app.db.get("hotkey").and_then(|v| v.as_str().map(String::from)) {
        let a = app.clone();
        // הרישום ממתין ללולאת האירועים, שעוד לא התחילה
        std::thread::spawn(move || {
            if let Err(e) = os::hotkey(Some(&k)) {
                a.emit("error", json!({"text": e}));
            }
        });
    }
    // התוכנה אולי הותקנה בתיקייה אחרת: התפריט הימני מתעדכן לנתיב הנוכחי
    if app.db.get("context_menu").is_some_and(|v| v == true) {
        let _ = os::context_menu(true);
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

    let background = has("--background") || has("--quick");
    let mut first_quick = has("--quick");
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
                if let Some(i) = os::tray_icon() {
                    b = b.with_icon(i);
                }
                tray = os::tray_ok().then(|| b.build().ok()).flatten();
                os::started(target);
                os::visible(target, !background);
                show = !background;
                if std::mem::take(&mut first_quick) {
                    send(Ev::Quick);
                }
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
                    quick = open_quick(target, &app, &mut ctx).map_err(|e| eprintln!("quick: {e}")).ok();
                }
            }
            Event::UserEvent(Ev::QuickClose(main)) => {
                quick = None;
                show = main;
            }
            Event::WindowEvent { window_id, event: WindowEvent::Focused(false) | WindowEvent::CloseRequested, .. } if quick.as_ref().is_some_and(|q| q.window.id() == window_id) => {
                std::thread::spawn(|| {
                    std::thread::sleep(std::time::Duration::from_millis(180));
                    send(Ev::QuickBlur);
                });
            }
            Event::UserEvent(Ev::QuickBlur) => {
                if quick.as_ref().is_some_and(|q| !os::in_front(&q.window)) {
                    quick = None;
                }
            }
            Event::UserEvent(Ev::Fail(t)) => app.emit("error", json!({"text": t})),
            #[cfg(not(windows))]
            Event::UserEvent(Ev::Hotkey(k, tx)) => {
                let _ = tx.send(os::register(k.as_deref()));
            }
            #[cfg(target_os = "macos")]
            Event::Reopen { .. } => show = true,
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
                if app.db.get("keep_tray").is_none_or(|v| v != false) && (tray.is_some() || cfg!(not(windows))) {
                    // החלון נסגר ומשחרר את הזיכרון; רכיבי הרקע ממשיכים לפעול
                    ui = None;
                    os::visible(target, false);
                    sadrana_core::safe::lock_now(&app);
                    if app.db.get("minimized_notice").is_none() {
                        let _ = app.db.set("minimized_notice", &true.into());
                        app.notify("סדרנא ממשיכה לפעול ברקע", os::TRAY_HINT);
                    }
                } else {
                    quit = true;
                }
            }
            _ => {}
        }
        if show {
            os::visible(target, true);
            collect_requests(&app);
            match &ui {
                Some(u) => {
                    u.window.set_minimized(false);
                    u.window.set_focus();
                }
                None => match open_window(target, &app, &mut ctx) {
                    Ok(u) => ui = Some(u),
                    Err(e) => {
                        os::message(&format!("{}\n\n{e}", os::NO_WINDOW));
                        if let Some(u) = os::HELP {
                            let _ = os::open_url(u);
                        }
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