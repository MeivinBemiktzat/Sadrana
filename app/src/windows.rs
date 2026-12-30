//! החלקים שייחודיים ל-Windows: רישום, קיצור מקשים, תפריט ימני, זיהוי טקסט והתראות.
use crate::shell::{send, Ev};
use sadrana_core::{api, util::*};
use serde_json::{json, Value};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::sync::Mutex;
use tao::{
    event_loop::EventLoopProxy,
    platform::windows::{IconExtWindows, WindowBuilderExtWindows, WindowExtWindows},
    window::{Icon, Window, WindowBuilder},
};
use windows_sys::Win32::{Foundation::*, System::{Registry::*, Threading::*}, UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}};
use wry::{WebView, WebViewBuilder};

pub const NO_WINDOW: &str = "לא ניתן להציג את החלון. נדרש רכיב Microsoft Edge WebView2, שכלול ב-Windows 11 וברוב מחשבי Windows 10.\nעמוד ההורדה הרשמי ייפתח כעת.";
pub const HELP: Option<&str> = Some("https://developer.microsoft.com/microsoft-edge/webview2/");
pub const TRAY_HINT: &str = "האוטומציות והאינדקס פעילים. לפתיחה או ליציאה – האייקון שליד השעון.";
const AUMID: &str = "Sadrana.Desktop";

pub fn message(text: &str) {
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
pub fn open_url(u: &str) -> R<()> {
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

pub struct Sh;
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
    fn features(&self) -> Value {
        json!({"hotkey": "keys", "menu": true})
    }
}

/// קיצור מקשים כללי, למשל "ctrl+shift+space". ריק מבטל.
pub fn hotkey(keys: Option<&str>) -> R<()> {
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
pub fn context_menu(on: bool) -> R<()> {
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

/// זיהוי טקסט של Windows, מקומי לגמרי. תומך בשפות שהותקנו ב-Windows; עברית אינה ביניהן.
pub fn ocr(jpeg: &[u8]) -> R<String> {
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

pub fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or(std::env::temp_dir()).join("Sadrana")
}

/// מופע יחיד: הפעלה נוספת מעבירה את החלון הקיים לחזית.
pub fn single(cmd: &str, proxy: &EventLoopProxy<Ev>) -> bool {
    let quit = cmd == "quit";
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

/* ---------- חיבור למעטפת המשותפת ---------- */

pub fn ocr_ready() -> bool {
    true
}
pub fn notify(proxy: &EventLoopProxy<Ev>, title: &str, text: &str) {
    let p = proxy.clone();
    let _ = tauri_winrt_notification::Toast::new(AUMID).title(title).text1(text).on_activated(move |_| { let _ = p.send_event(Ev::Show); Ok(()) }).show();
}
pub fn prepare() {}
pub fn started(_: &tao::event_loop::EventLoopWindowTarget<Ev>) {}
pub fn visible(_: &tao::event_loop::EventLoopWindowTarget<Ev>, _: bool) {}
pub fn main_window(b: WindowBuilder) -> WindowBuilder {
    let icon = Icon::from_resource(1, None).ok();
    b.with_window_icon(icon.clone()).with_taskbar_icon(icon)
}
pub fn quick_window(b: WindowBuilder) -> WindowBuilder {
    b.with_skip_taskbar(true).with_undecorated_shadow(true)
}
pub fn build(b: WebViewBuilder, w: &Window) -> wry::Result<WebView> {
    b.build(w)
}
pub fn tray_icon() -> Option<tray_icon::Icon> {
    tray_icon::Icon::from_resource(1, None).ok()
}
pub fn tray_ok() -> bool {
    true
}
/// האם החלון המהיר עדיין בחזית. המיקוד עובר בין החלון לתוכן שלו, ולכן נבדק החלון הפעיל במערכת.
pub fn in_front(w: &Window) -> bool {
    unsafe { GetForegroundWindow() as usize == w.hwnd() as usize }
}
