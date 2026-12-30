//! החלקים שייחודיים ל-Linux, בהתאמה לסביבות העבודה הנפוצות.
use crate::shell::{send, Ev};
use crate::unix;
use sadrana_core::{api, util::*};
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tao::{
    event_loop::{EventLoopProxy, EventLoopWindowTarget},
    platform::unix::{WindowBuilderExtUnix, WindowExtUnix},
    window::{Icon, Window, WindowBuilder},
};
use wry::{WebView, WebViewBuilder, WebViewBuilderExtUnix};

pub const NO_WINDOW: &str = "לא ניתן להציג את החלון. יש לוודא שמותקנת החבילה WebKitGTK 4.1.";
pub const HELP: Option<&str> = None;
pub const TRAY_HINT: &str = "האוטומציות והאינדקס פעילים. לפתיחה או ליציאה – האייקון שבסרגל, או הפעלה נוספת מתפריט היישומים.";

fn run(c: &str, a: &[&str]) -> Option<String> {
    let o = Command::new(c).args(a).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}
fn has(c: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(c).is_file()))
}
/// תוכנה חיצונית מופעלת בלי משתני הסביבה של חבילת AppImage.
fn start(c: &str, a: &[&str]) -> R<()> {
    let mut k = Command::new(c);
    k.args(a).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    for v in ["LD_LIBRARY_PATH", "APPDIR", "APPIMAGE", "ARGV0"] {
        k.env_remove(v);
    }
    let mut p = k.spawn().map_err(|e| io_he(&e))?;
    std::thread::spawn(move || p.wait());
    Ok(())
}
pub fn message(t: &str) {
    eprintln!("{t}");
    if run("zenity", &["--error", "--no-markup", "--title=סדרנא", &format!("--text={t}")]).is_none() && has("kdialog") {
        let _ = run("kdialog", &["--title", "סדרנא", "--error", t]);
    }
}
fn xdg_open(t: &str) -> R<()> {
    let s = Command::new("xdg-open").arg(t).env_remove("LD_LIBRARY_PATH").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    let mut c = s.map_err(|_| "הפקודה xdg-open אינה מותקנת. התקינו את החבילה xdg-utils")?;
    // לא ממתינים לתוכנה שנפתחת; רק לכישלון מיידי
    for _ in 0..15 {
        if let Ok(Some(s)) = c.try_wait() {
            return if s.success() { Ok(()) } else { Err("לא נמצאה תוכנה שפותחת קובץ מסוג זה".into()) };
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    std::thread::spawn(move || c.wait());
    Ok(())
}
pub fn open_url(u: &str) -> R<()> {
    xdg_open(u).map_err(|_| "לא נמצא דפדפן במחשב. העתיקו את הכתובת ופתחו אותה בדפדפן".into())
}
fn uri(p: &str) -> String {
    let mut s = String::from("file://");
    for b in p.bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            s.push(b as char);
        } else {
            s += &format!("%{b:02X}");
        }
    }
    s
}

/// הפקודה שמפעילה את סדרנא: קובץ ה-AppImage עצמו, או הקובץ המותקן.
fn exe() -> String {
    std::env::var("APPIMAGE").ok().or_else(|| std::env::current_exe().ok().map(|p| p.to_string_lossy().to_string())).unwrap_or("sadrana".into())
}
fn quoted() -> String {
    format!("\"{}\"", exe().replace('\\', "\\\\").replace('"', "\\\"").replace('$', "\\$").replace('`', "\\`"))
}
fn config() -> PathBuf {
    dirs::config_dir().unwrap_or("/tmp".into())
}
fn share() -> PathBuf {
    dirs::data_dir().unwrap_or("/tmp".into())
}
pub fn data_dir() -> PathBuf {
    share().join("sadrana")
}
fn put(p: &Path, t: &str, exec: bool) -> R<()> {
    fs::create_dir_all(p.parent().unwrap()).and_then(|_| fs::write(p, t)).map_err(|e| io_he(&e))?;
    if exec {
        fs::set_permissions(p, fs::Permissions::from_mode(0o755)).map_err(|e| io_he(&e))?;
    }
    Ok(())
}

pub struct Sh;
impl api::Shell for Sh {
    fn open(&self, p: &str) -> R<()> {
        xdg_open(p)
    }
    fn reveal(&self, p: &str) -> R<()> {
        let a = format!("array:string:{}", uri(p).replace(',', "%2C"));
        if run("dbus-send", &["--session", "--print-reply", "--reply-timeout=4000", "--dest=org.freedesktop.FileManager1", "/org/freedesktop/FileManager1", "org.freedesktop.FileManager1.ShowItems", &a, "string:"]).is_some() {
            return Ok(());
        }
        xdg_open(&parent_of(p))
    }
    fn url(&self, u: &str) -> R<()> {
        open_url(u)
    }
    fn autostart(&self, on: Option<bool>) -> R<bool> {
        let f = config().join("autostart/sadrana.desktop");
        match on {
            Some(true) => put(&f, &format!("[Desktop Entry]\nType=Application\nName=Sadrana\nName[he]=סדרנא\nExec={} --background\nIcon=sadrana\nX-GNOME-Autostart-enabled=true\n", quoted()), false)?,
            Some(false) if f.exists() => fs::remove_file(&f).map_err(|e| io_he(&e))?,
            _ => {}
        }
        Ok(f.exists())
    }
    fn apply(&self, k: &str, v: &Value) -> R<()> {
        match k {
            "hotkey" => return hotkey(v.as_str()),
            "context_menu" => return context_menu(v == true),
            "theme" | "font_size" => send(Ev::Theme),
            "lang" | "automations_paused" => {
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
        if path.to_lowercase().ends_with(".appimage") {
            let me = std::env::var("APPIMAGE").map_err(|_| "סדרנא אינה פועלת מקובץ AppImage")?;
            // החלפה באותה תיקייה, כדי שקטיעה לא תשאיר קובץ חלקי
            let t = format!("{me}.new");
            fs::copy(path, &t).and_then(|_| fs::set_permissions(&t, fs::Permissions::from_mode(0o755))).and_then(|_| fs::rename(&t, &me)).map_err(|e| format!("לא ניתן להחליף את קובץ התוכנה: {}", io_he(&e)))?;
            return relaunch(&me);
        }
        if !silent {
            return xdg_open(path);
        }
        let p = path.to_string();
        let a: Vec<&str> = if p.ends_with(".deb") { vec!["apt-get", "install", "-y", "--allow-downgrades"] } else if has("dnf") { vec!["dnf", "install", "-y", "--nogpgcheck"] } else if has("zypper") { vec!["zypper", "--non-interactive", "install", "--allow-unsigned-rpm"] } else { vec!["rpm", "-U"] };
        if !has("pkexec") {
            return xdg_open(path);
        }
        let a: Vec<String> = a.iter().map(|s| s.to_string()).collect();
        // המערכת מבקשת סיסמת מנהל בחלון שלה
        std::thread::spawn(move || {
            let ok = Command::new("pkexec").args(&a).arg(&p).env_remove("LD_LIBRARY_PATH").stdin(Stdio::null()).status().is_ok_and(|s| s.success());
            if ok {
                let _ = relaunch("/usr/bin/sadrana");
            } else {
                send(Ev::Fail("ההתקנה בוטלה או נכשלה. אפשר לפתוח את קובץ ההתקנה ולהתקין ידנית".into()));
            }
        });
        Ok(())
    }
    fn quick(&self, main: bool) {
        send(Ev::QuickClose(main));
    }
    fn features(&self) -> Value {
        json!({"record": true, "hotkey": "keys", "menu": true, "quit": true, "ocr_he": true, "ocr_missing": !ocr_ready(), "desktop": desktop()})
    }
    fn command(&self, n: &str) -> R<Value> {
        if n == "quit" {
            send(Ev::Quit);
            return Ok(json!({}));
        }
        Err("הפעולה אינה זמינה במערכת הזו".into())
    }
    fn record(&self, op: &str) -> R<Option<(Vec<u8>, String)>> {
        unix::record(op)
    }
}

/// פתיחה מחדש אחרי שהמופע הנוכחי נסגר.
fn relaunch(exe: &str) -> R<()> {
    let pid = std::process::id().to_string();
    start("/bin/sh", &["-c", "while kill -0 \"$1\" 2>/dev/null; do sleep 0.2; done; exec \"$0\"", exe, &pid])?;
    send(Ev::Quit);
    Ok(())
}

fn desktop() -> String {
    std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_lowercase()
}
fn wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
}
pub fn hotkey(k: Option<&str>) -> R<()> {
    // ב-Wayland תוכנה אינה רשאית להאזין למקלדת; הקיצור נרשם בהגדרות של סביבת העבודה
    if wayland() && desktop().contains("gnome") {
        return gnome(k.filter(|k| !k.is_empty()));
    }
    if wayland() && k.is_some_and(|k| !k.is_empty()) {
        return Err(format!("בסביבת Wayland הזו רק הגדרות המערכת יכולות לרשום קיצור מקשים. הוסיפו שם קיצור שמפעיל את הפקודה: {} --quick", exe()));
    }
    unix::ask_hotkey(k)
}
pub fn register(k: Option<&str>) -> R<()> {
    unix::register(k)
}
fn gnome(k: Option<&str>) -> R<()> {
    const S: &str = "org.gnome.settings-daemon.plugins.media-keys";
    const P: &str = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/sadrana/";
    let fail = "לא ניתן לרשום את הקיצור בהגדרות GNOME";
    let l = run("gsettings", &["get", S, "custom-keybindings"]).ok_or(fail)?;
    let mut v: Vec<String> = l.split('\'').skip(1).step_by(2).filter(|x| *x != P).map(String::from).collect();
    if let Some(k) = k {
        let (m, key) = unix::parse(k)?;
        let b: String = m.iter().map(|m| match *m { "ctrl" => "<Control>", "alt" => "<Alt>", "shift" => "<Shift>", _ => "<Super>" }).collect::<String>() + key;
        let s = format!("{S}.custom-keybinding:{P}");
        for (n, x) in [("name", "Sadrana"), ("command", &format!("{} --quick", quoted())), ("binding", &b)] {
            // הערך נכתב כמחרוזת בתחביר של GNOME
            run("gsettings", &["set", &s, n, &format!("'{}'", x.replace('\\', "\\\\").replace('\'', "\\'"))]).ok_or(fail)?;
        }
        v.push(P.into());
    }
    let t = if v.is_empty() { "@as []".to_string() } else { format!("[{}]", v.iter().map(|x| format!("'{x}'")).collect::<Vec<_>>().join(", ")) };
    run("gsettings", &["set", S, "custom-keybindings", &t]).ok_or(fail)?;
    Ok(())
}

const FILE: &[(&str, &str)] = &[("ask", "לשאול את סדרנא"), ("rename", "שם חדש לפי התוכן"), ("read", "קריאת טקסט מהקובץ"), ("tools", "כלי PDF והמרה"), ("private", "סימון כפרטי")];
const DIR: &[(&str, &str)] = &[("open", "פתיחה בסדרנא"), ("organize", "ארגון התיקייה"), ("map", "מה תופס מקום")];

/// תפריט ימני בכל מנהלי הקבצים הנפוצים: Files, Nemo, Caja, Dolphin ו-Thunar.
pub fn context_menu(on: bool) -> R<()> {
    let x = quoted();
    let scripts = [share().join("nautilus/scripts"), share().join("nemo/scripts"), config().join("caja/scripts")];
    for d in &scripts {
        let _ = fs::remove_dir_all(d.join("סדרנא"));
        if on {
            for (v, t) in FILE.iter().chain(DIR) {
                put(&d.join("סדרנא").join(t), &format!("#!/bin/sh\nexec {x} --do {v} \"$@\"\n"), true)?;
            }
        }
    }
    for (name, verbs, mime) in [("sadrana", FILE, "application/octet-stream;"), ("sadrana-dir", DIR, "inode/directory;")] {
        let f = share().join(format!("kio/servicemenus/{name}.desktop"));
        let _ = fs::remove_file(&f);
        if on {
            let mut s = format!("[Desktop Entry]\nType=Service\nMimeType={mime}\nX-KDE-Submenu=Sadrana\nX-KDE-Submenu[he]=סדרנא\nIcon=sadrana\nActions={}\n", verbs.iter().map(|v| format!("{};", v.0)).collect::<String>());
            for (v, t) in verbs {
                s += &format!("\n[Desktop Action {v}]\nName={t}\nIcon=sadrana\nExec={x} --do {v} %F\n");
            }
            put(&f, &s, true)?;
        }
    }
    thunar(on, &x)
}
fn thunar(on: bool, x: &str) -> R<()> {
    let f = config().join("Thunar/uca.xml");
    let old = fs::read_to_string(&f).ok();
    if old.is_none() && (!on || !has("thunar")) {
        return Ok(());
    }
    let mut t = old.or_else(|| fs::read_to_string("/etc/xdg/Thunar/uca.xml").ok()).filter(|t| t.contains("</actions>")).unwrap_or("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<actions>\n</actions>\n".into());
    // רק הפעולות של סדרנא מוסרות; פעולות אחרות של המשתמש נשמרות
    while let Some(i) = t.find("<!--sadrana-->") {
        let Some(j) = t[i..].find("<!--/sadrana-->") else { break };
        t.replace_range(i..i + j + 15, "");
    }
    if on {
        let e = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
        let mut a = String::from("<!--sadrana-->");
        for (k, (v, n)) in FILE.iter().chain(DIR).enumerate() {
            let kind = if k < FILE.len() { "<audio-files/><image-files/><other-files/><text-files/><video-files/>" } else { "<directories/>" };
            a += &format!("<action><icon>sadrana</icon><name>סדרנא: {n}</name><unique-id>sadrana-{v}</unique-id><command>{} --do {v} %F</command><description></description><patterns>*</patterns>{kind}</action>\n", e(x));
        }
        a += "<!--/sadrana-->";
        t = t.replacen("</actions>", &format!("{a}</actions>"), 1);
    }
    put(&f, &t, false)
}

/* ---------- זיהוי טקסט: Tesseract, מקומי לגמרי ---------- */

pub fn ocr_ready() -> bool {
    static O: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *O.get_or_init(|| !langs().is_empty())
}
fn langs() -> String {
    let l = run("tesseract", &["--list-langs"]).unwrap_or_default();
    ["heb", "eng"].iter().filter(|x| l.lines().any(|y| y.trim() == **x)).copied().collect::<Vec<_>>().join("+")
}
pub fn ocr(jpeg: &[u8]) -> R<String> {
    let l = langs();
    let mut c = Command::new("tesseract").args(["stdin", "stdout", "-l", &l]).env_remove("LD_LIBRARY_PATH").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_| "רכיב זיהוי הטקסט Tesseract אינו מותקן")?;
    let (mut i, b) = (c.stdin.take().unwrap(), jpeg.to_vec());
    let w = std::thread::spawn(move || i.write_all(&b));
    let o = c.wait_with_output().map_err(|e| io_he(&e))?;
    let _ = w.join();
    if !o.status.success() {
        return Err("זיהוי הטקסט נכשל".into());
    }
    Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
}

/* ---------- חיבור למעטפת המשותפת ---------- */

pub fn single(cmd: &str, proxy: &EventLoopProxy<Ev>) -> bool {
    unix::single(&data_dir(), cmd, proxy)
}
pub fn notify(_: &EventLoopProxy<Ev>, title: &str, text: &str) {
    // הפנייה ישירה לשירות ההתראות; notify-send משמש רק כגיבוי
    let call = |hint: &str| run("gdbus", &["call", "--session", "--dest", "org.freedesktop.Notifications", "--object-path", "/org/freedesktop/Notifications", "--method", "org.freedesktop.Notifications.Notify", "Sadrana", "0", "sadrana", title, text, "[]", hint, "-1"]);
    if run("notify-send", &["-a", "Sadrana", "-i", "sadrana", "--", title, text]).is_none() {
        let _ = call("{'desktop-entry': <'sadrana'>}");
    }
}
pub fn prepare() {
    // מנהלי התקנים קנייניים של NVIDIA מציגים חלון ריק בדרך הציור המהירה של WebKit
    if Path::new("/proc/driver/nvidia/version").exists() && std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
    gtk::glib::set_prgname(Some("sadrana"));
    gtk::glib::set_application_name("Sadrana");
}
pub fn started(_: &EventLoopWindowTarget<Ev>) {}
pub fn visible(_: &EventLoopWindowTarget<Ev>, _: bool) {}
pub fn main_window(b: WindowBuilder) -> WindowBuilder {
    b.with_window_icon(unix::icon_rgba().and_then(|(d, w, h)| Icon::from_rgba(d, w, h).ok()))
}
pub fn quick_window(b: WindowBuilder) -> WindowBuilder {
    b.with_skip_taskbar(true)
}
pub fn build(b: WebViewBuilder, w: &Window) -> wry::Result<WebView> {
    b.build_gtk(w.default_vbox().unwrap())
}
pub fn tray_icon() -> Option<tray_icon::Icon> {
    unix::icon_rgba().and_then(|(d, w, h)| tray_icon::Icon::from_rgba(d, w, h).ok())
}
/// ספריית המגש נטענת בזמן ריצה; בלעדיה התוכנה פועלת בלי אייקון בסרגל.
pub fn tray_ok() -> bool {
    [c"libayatana-appindicator3.so.1", c"libappindicator3.so.1"].iter().any(|n| unsafe { !libc::dlopen(n.as_ptr(), libc::RTLD_LAZY).is_null() })
}
/// מנהלי חלונות ב-X11 מעבירים מיקוד רק לבקשה שנושאת את שעת השרת.
pub fn focus(w: &Window) {
    use gtk::{gdk, glib::translate::ToGlibPtr, prelude::*};
    extern "C" {
        fn gdk_x11_get_server_time(w: *mut gdk::ffi::GdkWindow) -> u32;
    }
    let g = w.gtk_window().clone();
    gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(60), move || {
        let Some(d) = g.window().filter(|d| d.display().type_().name() == "GdkX11Display") else { return };
        d.set_events(d.events() | gdk::EventMask::PROPERTY_CHANGE_MASK);
        g.present_with_time(unsafe { gdk_x11_get_server_time(d.to_glib_none().0) });
    });
}
pub fn in_front(w: &Window) -> bool {
    w.is_focused()
}
