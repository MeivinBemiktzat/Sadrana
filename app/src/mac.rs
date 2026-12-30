//! החלקים שייחודיים ל-macOS.
use crate::shell::{send, Ev};
use crate::unix;
use block2::RcBlock;
use objc2::{runtime::Bool, AllocAnyThread};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSError, NSString};
use objc2_user_notifications::{UNAuthorizationOptions, UNMutableNotificationContent, UNNotificationRequest, UNUserNotificationCenter};
use objc2_vision::{VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel};
use sadrana_core::{api, util::*};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use tao::{
    event_loop::{EventLoopProxy, EventLoopWindowTarget},
    platform::macos::{ActivationPolicy, EventLoopWindowTargetExtMacOS},
    window::{Window, WindowBuilder},
};
use tray_icon::menu::{Menu, PredefinedMenuItem, Submenu};
use wry::{WebView, WebViewBuilder};

pub const NO_WINDOW: &str = "לא ניתן להציג את החלון של סדרנא.";
pub const HELP: Option<&str> = None;
pub const TRAY_HINT: &str = "האוטומציות והאינדקס פעילים. לפתיחה או ליציאה – האייקון שבסרגל התפריטים.";

fn run(c: &str, a: &[&str]) -> Option<String> {
    let o = Command::new(c).args(a).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}
/// טקסט מועבר ל-AppleScript כארגומנט, ולא כחלק מהקוד.
pub fn message(t: &str) {
    let _ = run("/usr/bin/osascript", &["-e", "on run a", "-e", "display alert \"סדרנא\" message (item 1 of a) as critical", "-e", "end run", t]);
}
fn open(a: &[&str]) -> R<()> {
    run("/usr/bin/open", a).map(|_| ()).ok_or("לא נמצאה תוכנה שפותחת קובץ מסוג זה".into())
}
pub fn open_url(u: &str) -> R<()> {
    open(&[u]).map_err(|_| "לא נמצא דפדפן במחשב. העתיקו את הכתובת ופתחו אותה בדפדפן".into())
}
pub fn data_dir() -> PathBuf {
    dirs::data_local_dir().unwrap_or(std::env::temp_dir()).join("Sadrana")
}
fn exe() -> R<String> {
    std::env::current_exe().map(|p| p.to_string_lossy().to_string()).map_err(|e| io_he(&e))
}
/// חבילת היישום שמכילה את הקובץ הפועל.
fn bundle() -> Option<PathBuf> {
    std::env::current_exe().ok()?.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(PathBuf::from)
}
fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub struct Sh;
impl api::Shell for Sh {
    fn open(&self, p: &str) -> R<()> {
        open(&["--", p])
    }
    fn reveal(&self, p: &str) -> R<()> {
        open(&["-R", "--", p])
    }
    fn url(&self, u: &str) -> R<()> {
        open_url(u)
    }
    fn autostart(&self, on: Option<bool>) -> R<bool> {
        let d = dirs::home_dir().ok_or("תיקיית הבית לא נמצאה")?.join("Library/LaunchAgents");
        let f = d.join("io.sadrana.app.plist");
        match on {
            Some(true) => {
                let t = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>Label</key><string>io.sadrana.app</string><key>ProgramArguments</key><array><string>{}</string><string>--background</string></array><key>RunAtLoad</key><true/><key>ProcessType</key><string>Interactive</string></dict></plist>\n", xml(&exe()?));
                fs::create_dir_all(&d).and_then(|_| fs::write(&f, t)).map_err(|e| io_he(&e))?;
            }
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
        // כשסדרנא פועלת מתוך קובץ ההתקנה או מתיקייה שאינה ניתנת לכתיבה, המשתמש גורר אותה בעצמו
        let app = bundle().filter(|b| {
            let s = b.to_string_lossy();
            !s.contains("/AppTranslocation/") && !s.starts_with("/Volumes/") && b.parent().is_some_and(|p| tempfile(p))
        });
        let (true, Some(app)) = (silent, app) else { return open(&["--", path]) };
        let pid = std::process::id().to_string();
        // ההחלפה מתבצעת אחרי היציאה. אם ההעתקה נכשלת, הגרסה הקודמת חוזרת למקומה
        let s = r#"M=$(mktemp -d) || exit 1
/usr/bin/hdiutil attach -nobrowse -readonly -quiet -mountpoint "$M" "$1" || { /usr/bin/open "$1"; exit 1; }
while kill -0 "$3" 2>/dev/null; do sleep 0.2; done
if /usr/bin/ditto "$M/Sadrana.app" "$2.new"; then
  mv "$2" "$2.old" && mv "$2.new" "$2" && rm -rf "$2.old" || { [ -d "$2" ] || mv "$2.old" "$2"; }
fi
rm -rf "$2.new"
/usr/bin/hdiutil detach -quiet "$M"
/usr/bin/open "$2""#;
        Command::new("/bin/sh").args(["-c", s, "sh", path, &app.to_string_lossy(), &pid]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| io_he(&e))?;
        send(Ev::Quit);
        Ok(())
    }
    fn quick(&self, main: bool) {
        send(Ev::QuickClose(main));
    }
    fn features(&self) -> Value {
        json!({"record": true, "hotkey": "keys", "menu": true, "quit": true})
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
fn tempfile(d: &std::path::Path) -> bool {
    let t = d.join(format!(".sadrana-{}", std::process::id()));
    let ok = fs::write(&t, "").is_ok();
    let _ = fs::remove_file(t);
    ok
}

pub fn hotkey(k: Option<&str>) -> R<()> {
    unix::ask_hotkey(k)
}
pub fn register(k: Option<&str>) -> R<()> {
    unix::register(k)
}

const VERBS: &[(&str, &str, &str)] = &[
    ("ask", "סדרנא - שאלה על הקובץ", "public.item"),
    ("rename", "סדרנא - שם חדש לפי התוכן", "public.data"),
    ("read", "סדרנא - קריאת טקסט", "public.data"),
    ("tools", "סדרנא - כלי PDF והמרה", "public.data"),
    ("private", "סדרנא - סימון כפרטי", "public.data"),
    ("open", "סדרנא - פתיחת התיקייה", "public.folder"),
    ("organize", "סדרנא - ארגון התיקייה", "public.folder"),
    ("map", "סדרנא - מה תופס מקום", "public.folder"),
];
/// פעולות מהירות של Finder: לכל פעולה חבילת workflow בתיקיית השירותים של המשתמש.
pub fn context_menu(on: bool) -> R<()> {
    let d = dirs::home_dir().ok_or("תיקיית הבית לא נמצאה")?.join("Library/Services");
    let x = exe()?;
    for (v, name, kind) in VERBS {
        let w = d.join(format!("{name}.workflow"));
        if w.exists() {
            fs::remove_dir_all(&w).map_err(|e| io_he(&e))?;
        }
        if !on {
            continue;
        }
        let c = w.join("Contents");
        fs::create_dir_all(&c).map_err(|e| io_he(&e))?;
        const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">";
        let info = format!("{HEAD}<dict><key>NSServices</key><array><dict><key>NSMenuItem</key><dict><key>default</key><string>{name}</string></dict><key>NSMessage</key><string>runWorkflowAsService</string><key>NSRequiredContext</key><dict><key>NSApplicationIdentifier</key><string>com.apple.finder</string></dict><key>NSSendFileTypes</key><array><string>{kind}</string></array></dict></array></dict></plist>\n");
        // ארגומנט אחד לכל קובץ שנבחר, דרך פעולת Run Shell Script המובנית
        let cmd = xml(&format!("{} --do {v} \"$@\" >/dev/null 2>&1 &", quote(&x)));
        let doc = format!(
            "{HEAD}<dict><key>AMApplicationBuild</key><string>512</string><key>AMApplicationVersion</key><string>2.10</string><key>AMDocumentVersion</key><string>2</string>\
<key>actions</key><array><dict><key>action</key><dict>\
<key>AMAccepts</key><dict><key>Container</key><string>List</string><key>Optional</key><true/><key>Types</key><array><string>com.apple.cocoa.string</string></array></dict>\
<key>AMActionVersion</key><string>2.0.3</string><key>AMApplication</key><array><string>Automator</string></array>\
<key>AMParameterProperties</key><dict><key>COMMAND_STRING</key><dict/><key>CheckedForUserDefaultShell</key><dict/><key>inputMethod</key><dict/><key>shell</key><dict/><key>source</key><dict/></dict>\
<key>AMProvides</key><dict><key>Container</key><string>List</string><key>Types</key><array><string>com.apple.cocoa.string</string></array></dict>\
<key>ActionBundlePath</key><string>/System/Library/Automator/Run Shell Script.action</string><key>ActionName</key><string>Run Shell Script</string>\
<key>ActionParameters</key><dict><key>COMMAND_STRING</key><string>{cmd}</string><key>CheckedForUserDefaultShell</key><true/><key>inputMethod</key><integer>1</integer><key>shell</key><string>/bin/sh</string><key>source</key><string></string></dict>\
<key>BundleIdentifier</key><string>com.apple.RunShellScript</string><key>CFBundleVersion</key><string>2.0.3</string><key>CanShowSelectedItemsWhenRun</key><false/><key>CanShowWhenRun</key><true/>\
<key>Category</key><array><string>AMCategoryUtilities</string></array><key>Class Name</key><string>RunShellScriptAction</string>\
<key>InputUUID</key><string>5AD5A1B0-0000-4000-8000-000000000001</string><key>OutputUUID</key><string>5AD5A1B0-0000-4000-8000-000000000002</string><key>UUID</key><string>5AD5A1B0-0000-4000-8000-000000000003</string>\
<key>Keywords</key><array><string>Shell</string></array><key>UnlocalizedApplications</key><array><string>Automator</string></array>\
<key>arguments</key><dict/><key>isViewVisible</key><integer>1</integer><key>nibPath</key><string>/System/Library/Automator/Run Shell Script.action/Contents/Resources/Base.lproj/main.nib</string></dict><key>isViewVisible</key><integer>1</integer></dict></array>\
<key>connectors</key><dict/><key>workflowMetaData</key><dict><key>serviceApplicationBundleID</key><string>com.apple.finder</string><key>serviceApplicationPath</key><string>/System/Library/CoreServices/Finder.app</string>\
<key>serviceInputTypeIdentifier</key><string>com.apple.Automator.fileSystemObject</string><key>serviceOutputTypeIdentifier</key><string>com.apple.Automator.nothing</string><key>serviceProcessesInput</key><integer>0</integer><key>workflowTypeIdentifier</key><string>com.apple.Automator.servicesMenu</string></dict></dict></plist>\n"
        );
        fs::write(c.join("Info.plist"), info).and_then(|_| fs::write(c.join("document.wflow"), doc)).map_err(|e| io_he(&e))?;
    }
    let _ = run("/System/Library/CoreServices/pbs", &["-update"]);
    Ok(())
}

/* ---------- זיהוי טקסט: Vision, מקומי לגמרי ---------- */

pub fn ocr_ready() -> bool {
    true
}
pub fn ocr(jpeg: &[u8]) -> R<String> {
    let fail = "זיהוי הטקסט של macOS נכשל";
    objc2::rc::autoreleasepool(|_| unsafe {
        let q = VNRecognizeTextRequest::new();
        q.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
        q.setUsesLanguageCorrection(true);
        let r: objc2::rc::Retained<VNRequest> = objc2::rc::Retained::cast_unchecked(q.clone());
        let h = VNImageRequestHandler::initWithData_options(VNImageRequestHandler::alloc(), &NSData::with_bytes(jpeg), &NSDictionary::new());
        h.performRequests_error(&NSArray::from_retained_slice(&[r])).map_err(|_| fail)?;
        let mut v = vec![];
        for o in q.results().into_iter().flat_map(|a| a.to_vec()) {
            if let Some(t) = o.topCandidates(1).firstObject() {
                v.push(t.string().to_string());
            }
        }
        Ok(v.join("\n"))
    })
}

/* ---------- התראות ---------- */

/// 0 טרם ידוע, 1 מאושר, 2 המשתמש סירב, 3 השירות אינו זמין לחבילה הזו
static AUTH: AtomicU8 = AtomicU8::new(0);

pub fn notify(_: &EventLoopProxy<Ev>, title: &str, text: &str) {
    match AUTH.load(Relaxed) {
        2 => {}
        1 => {
            let c = UNMutableNotificationContent::new();
            c.setTitle(&NSString::from_str(title));
            c.setBody(&NSString::from_str(text));
            let r = UNNotificationRequest::requestWithIdentifier_content_trigger(&NSString::from_str(&format!("sadrana-{}", now())), &c, None);
            UNUserNotificationCenter::currentNotificationCenter().addNotificationRequest_withCompletionHandler(&r, None);
        },
        _ => {
            let _ = run("/usr/bin/osascript", &["-e", "on run a", "-e", "display notification (item 2 of a) with title (item 1 of a)", "-e", "end run", title, text]);
        }
    }
}

/* ---------- חיבור למעטפת המשותפת ---------- */

pub fn single(cmd: &str, proxy: &EventLoopProxy<Ev>) -> bool {
    unix::single(&data_dir(), cmd, proxy)
}
pub fn prepare() {}

thread_local! {
    static MENU: RefCell<Option<Menu>> = const { RefCell::new(None) };
}
/// תפריט העריכה הרגיל; בלעדיו קיצורי ההעתקה וההדבקה אינם פועלים בחלון.
pub fn started(_: &EventLoopWindowTarget<Ev>) {
    let m = Menu::new();
    let app = Submenu::new("סדרנא", true);
    let _ = app.append_items(&[&PredefinedMenuItem::hide(Some("הסתרה")), &PredefinedMenuItem::hide_others(Some("הסתרת האחרים")), &PredefinedMenuItem::separator(), &PredefinedMenuItem::close_window(Some("סגירת החלון"))]);
    let edit = Submenu::new("עריכה", true);
    let _ = edit.append_items(&[
        &PredefinedMenuItem::undo(Some("ביטול")),
        &PredefinedMenuItem::redo(Some("ביצוע חוזר")),
        &PredefinedMenuItem::separator(),
        &PredefinedMenuItem::cut(Some("גזירה")),
        &PredefinedMenuItem::copy(Some("העתקה")),
        &PredefinedMenuItem::paste(Some("הדבקה")),
        &PredefinedMenuItem::select_all(Some("בחירת הכול")),
    ]);
    let win = Submenu::new("חלון", true);
    let _ = win.append_items(&[&PredefinedMenuItem::minimize(Some("מזעור")), &PredefinedMenuItem::fullscreen(Some("מסך מלא"))]);
    let _ = m.append_items(&[&app, &edit, &win]);
    m.init_for_nsapp();
    MENU.with(|c| *c.borrow_mut() = Some(m));
    // מרכז ההתראות זמין רק לתוכנה שפועלת מתוך חבילת app
    if bundle().is_none() {
        AUTH.store(3, Relaxed);
        return;
    }
    let b = RcBlock::new(|ok: Bool, e: *mut NSError| AUTH.store(if ok.as_bool() { 1 } else if e.is_null() { 2 } else { 3 }, Relaxed));
    UNUserNotificationCenter::currentNotificationCenter().requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound, &b);
}
/// בלי חלון פתוח סדרנא מופיעה רק בסרגל התפריטים, ולא ב-Dock.
pub fn visible(t: &EventLoopWindowTarget<Ev>, on: bool) {
    t.set_activation_policy_at_runtime(if on { ActivationPolicy::Regular } else { ActivationPolicy::Accessory });
}
pub fn main_window(b: WindowBuilder) -> WindowBuilder {
    b
}
pub fn quick_window(b: WindowBuilder) -> WindowBuilder {
    b
}
pub fn build(b: WebViewBuilder, w: &Window) -> wry::Result<WebView> {
    b.with_accept_first_mouse(true).build(w)
}
pub fn tray_icon() -> Option<tray_icon::Icon> {
    unix::icon_rgba().and_then(|(d, w, h)| tray_icon::Icon::from_rgba(d, w, h).ok())
}
pub fn tray_ok() -> bool {
    true
}
pub fn in_front(w: &Window) -> bool {
    w.is_focused()
}
