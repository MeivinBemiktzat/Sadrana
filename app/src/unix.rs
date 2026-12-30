//! המשותף ל-Linux ול-macOS: מופע יחיד, קיצור מקשים והקלטה.
use crate::shell::{send, Ev};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use global_hotkey::{hotkey::{Code, HotKey, Modifiers}, GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use sadrana_core::util::*;
use std::cell::RefCell;
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;
use tao::event_loop::EventLoopProxy;

/// מופע יחיד: הפעלה נוספת מעבירה את הבקשה למופע הקיים.
pub fn single(dir: &std::path::Path, cmd: &str, proxy: &EventLoopProxy<Ev>) -> bool {
    let _ = std::fs::create_dir_all(dir);
    let p = dir.join("sadrana.sock");
    if let Ok(mut s) = UnixStream::connect(&p) {
        let _ = s.write_all(cmd.as_bytes());
        return false;
    }
    if cmd == "quit" {
        return false;
    }
    let _ = std::fs::remove_file(&p);
    if let Ok(l) = UnixListener::bind(&p) {
        let proxy = proxy.clone();
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let mut b = String::new();
                let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
                let _ = s.read_to_string(&mut b);
                let _ = proxy.send_event(match b.as_str() { "quit" => Ev::Quit, "quick" => Ev::Quick, _ => Ev::Show });
            }
        });
    }
    true
}

/// העברת הרישום לתהליכון הראשי, והמתנה לתוצאה.
pub fn ask_hotkey(k: Option<&str>) -> R<()> {
    let (tx, rx) = mpsc::channel();
    send(Ev::Hotkey(k.map(String::from), tx));
    rx.recv_timeout(Duration::from_secs(20)).unwrap_or(Err("רישום הקיצור נכשל".into()))
}

/// מפענח קיצור כמו "ctrl+alt+space" למקשי צירוף ומקש.
pub fn parse(k: &str) -> R<(Vec<&str>, &str)> {
    let mut v: Vec<&str> = k.split('+').collect();
    let key = v.pop().unwrap_or("");
    let ok = !v.is_empty() && v.iter().all(|m| ["ctrl", "alt", "shift", "win"].contains(m)) && (key == "space" || key.len() == 1 && key.as_bytes()[0].is_ascii_alphanumeric());
    if ok { Ok((v, key)) } else { Err("קיצור מקשים לא תקין".into()) }
}

thread_local! {
    static KEYS: RefCell<Option<(GlobalHotKeyManager, HotKey)>> = const { RefCell::new(None) };
}
/// רישום קיצור כללי. נקרא מהתהליכון הראשי בלבד.
pub fn register(k: Option<&str>) -> R<()> {
    KEYS.with(|c| {
        if let Some((m, h)) = c.borrow_mut().take() {
            let _ = m.unregister(h);
        }
    });
    let Some(k) = k.filter(|k| !k.is_empty()) else { return Ok(()) };
    let (mods, key) = parse(k)?;
    let m = mods.iter().fold(Modifiers::empty(), |a, m| a | match *m { "ctrl" => Modifiers::CONTROL, "alt" => Modifiers::ALT, "shift" => Modifiers::SHIFT, _ => Modifiers::SUPER });
    let code: Code = if key == "space" { "Space".into() } else if key.as_bytes()[0].is_ascii_digit() { format!("Digit{key}") } else { format!("Key{}", key.to_uppercase()) }.parse().map_err(|_| "קיצור מקשים לא תקין")?;
    let h = HotKey::new(Some(m), code);
    let g = GlobalHotKeyManager::new().map_err(|_| "המערכת לא אפשרה לרשום קיצור מקשים".to_string())?;
    g.register(h).map_err(|_| "תוכנה אחרת כבר משתמשת בקיצור הזה. בחרו קיצור אחר".to_string())?;
    GlobalHotKeyEvent::set_event_handler(Some(|e: GlobalHotKeyEvent| {
        if e.state == HotKeyState::Pressed {
            send(Ev::Quick);
        }
    }));
    KEYS.with(|c| *c.borrow_mut() = Some((g, h)));
    Ok(())
}

/* ---------- הקלטה ---------- */

struct Rec {
    stop: mpsc::Sender<()>,
    done: std::thread::JoinHandle<()>,
    data: Arc<Mutex<Vec<f32>>>,
    rate: u32,
}
static REC: Mutex<Option<Rec>> = Mutex::new(None);

fn begin() -> R<Rec> {
    let data = Arc::new(Mutex::new(Vec::<f32>::new()));
    let (stop, wait) = mpsc::channel::<()>();
    let (tx, rx) = mpsc::channel::<R<u32>>();
    let d = data.clone();
    let done = std::thread::spawn(move || {
        let open = || -> R<(cpal::Stream, u32)> {
            let none = "לא נמצא מיקרופון. בדקו שהוא מחובר ושמותר לסדרנא להשתמש בו";
            let dev = cpal::default_host().default_input_device().ok_or(none)?;
            let c = dev.default_input_config().map_err(|_| none)?;
            let (rate, ch) = (c.sample_rate().0, c.channels() as usize);
            let max = rate as usize * 125;
            // ערוץ אחד, ובקצב הדגימה של המכשיר
            fn push<T: Copy>(d: &Mutex<Vec<f32>>, s: &[T], ch: usize, max: usize, f: impl Fn(T) -> f32) {
                let mut g = d.lock().unwrap();
                if g.len() < max {
                    g.extend(s.chunks(ch).map(|c| c.iter().map(|x| f(*x)).sum::<f32>() / c.len() as f32));
                }
            }
            let cfg = c.config();
            let e = |_| {};
            let s = match c.sample_format() {
                cpal::SampleFormat::F32 => dev.build_input_stream(&cfg, move |s: &[f32], _: &_| push(&d, s, ch, max, |x| x), e, None),
                cpal::SampleFormat::I16 => dev.build_input_stream(&cfg, move |s: &[i16], _: &_| push(&d, s, ch, max, |x| x as f32 / 32768.0), e, None),
                cpal::SampleFormat::I32 => dev.build_input_stream(&cfg, move |s: &[i32], _: &_| push(&d, s, ch, max, |x| x as f32 / 2147483648.0), e, None),
                cpal::SampleFormat::U8 => dev.build_input_stream(&cfg, move |s: &[u8], _: &_| push(&d, s, ch, max, |x| x as f32 / 128.0 - 1.0), e, None),
                _ => return Err("המיקרופון עובד בתבנית שאינה נתמכת".into()),
            };
            let s = s.map_err(|_| none)?;
            s.play().map_err(|_| none)?;
            Ok((s, rate))
        };
        match open() {
            Ok((s, r)) => {
                let _ = tx.send(Ok(r));
                let _ = wait.recv_timeout(Duration::from_secs(130));
                drop(s);
            }
            Err(e) => {
                let _ = tx.send(Err(e));
            }
        }
    });
    let rate = rx.recv_timeout(Duration::from_secs(30)).unwrap_or(Err("המיקרופון אינו מגיב".into()))?;
    Ok(Rec { stop, done, data, rate })
}

/// קובץ WAV בקצב 16 קילו-הרץ, כמו בשאר המערכות.
fn wav(d: &[f32], rate: u32) -> Vec<u8> {
    let n = (d.len() as u64 * 16000 / rate.max(1) as u64) as usize;
    let step = rate as f64 / 16000.0;
    let mut o = Vec::with_capacity(44 + n * 2);
    let len = (n * 2) as u32;
    o.extend(b"RIFF");
    o.extend((36 + len).to_le_bytes());
    o.extend(b"WAVEfmt ");
    o.extend(16u32.to_le_bytes());
    o.extend(1u16.to_le_bytes());
    o.extend(1u16.to_le_bytes());
    o.extend(16000u32.to_le_bytes());
    o.extend(32000u32.to_le_bytes());
    o.extend(2u16.to_le_bytes());
    o.extend(16u16.to_le_bytes());
    o.extend(b"data");
    o.extend(len.to_le_bytes());
    for i in 0..n {
        // ממוצע הדגימות שבטווח מונע צרימה בהורדת הקצב
        let (a, b) = ((i as f64 * step) as usize, (((i + 1) as f64 * step) as usize).min(d.len()));
        let s = &d[a.min(d.len() - 1)..b.max(a + 1).min(d.len())];
        let x = s.iter().sum::<f32>() / s.len().max(1) as f32;
        o.extend(((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    o
}

pub fn record(op: &str) -> R<Option<(Vec<u8>, String)>> {
    let mut g = REC.lock().unwrap();
    let old = g.take();
    if let Some(r) = old {
        let _ = r.stop.send(());
        let _ = r.done.join();
        if op == "stop" {
            let d = r.data.lock().unwrap();
            if d.is_empty() {
                return Err("לא נקלט קול. בדקו שמותר לסדרנא להשתמש במיקרופון".into());
            }
            return Ok(Some((wav(&d, r.rate), "audio/wav".into())));
        }
    } else if op == "stop" {
        return Err("לא נמצאה הקלטה פעילה".into());
    }
    if op == "start" {
        *g = Some(begin()?);
    }
    Ok(None)
}

pub fn icon_rgba() -> Option<(Vec<u8>, u32, u32)> {
    let i = image::load_from_memory(include_bytes!("../../ui/logo.png")).ok()?.to_rgba8();
    let (w, h) = i.dimensions();
    Some((i.into_raw(), w, h))
}

#[cfg(test)]
mod tests {
    #[test]
    fn resample() {
        let w = super::wav(&vec![0.5; 48000], 48000);
        assert_eq!(w.len(), 44 + 32000);
        assert_eq!(i16::from_le_bytes([w[100], w[101]]), 16383);
        assert!(super::parse("ctrl+alt+space").is_ok() && super::parse("space").is_err());
    }
}
