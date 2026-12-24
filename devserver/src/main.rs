//! שרת פיתוח בלבד: מגיש את הממשק האמיתי מול הליבה האמיתית בדפדפן. אינו חלק מהמוצר.
use sadrana_core::{api, util::R, App, Options};
use std::sync::Arc;

struct Sh;
impl api::Shell for Sh {
    fn open(&self, p: &str) -> R<()> {
        println!("open {p}");
        Ok(())
    }
    fn reveal(&self, p: &str) -> R<()> {
        println!("reveal {p}");
        Ok(())
    }
    fn url(&self, u: &str) -> R<()> {
        println!("url {u}");
        Ok(())
    }
    fn autostart(&self, on: Option<bool>) -> R<bool> {
        Ok(on.unwrap_or(false))
    }
    fn apply(&self, k: &str, v: &serde_json::Value) -> R<()> {
        println!("apply {k} {v}");
        Ok(())
    }
    fn install(&self, p: &str, silent: bool) -> R<()> {
        println!("install {p} {silent}");
        Ok(())
    }
}

/// שימוש: sadrana-devserver <תיקיית נתונים> <תיקיית בית לדוגמה> <תיקיית ui/build> [כתובת Gemini חלופית]
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let home = &a[2];
    let f = [("downloads", "ההורדות", "Downloads"), ("documents", "המסמכים", "Documents"), ("desktop", "שולחן העבודה", "Desktop"), ("pictures", "התמונות", "Pictures"), ("music", "המוזיקה", "Music"), ("videos", "הסרטונים", "Videos")];
    let app = App::open(Options {
        data: a[1].clone().into(),
        gemini_base: a.get(4).cloned().unwrap_or("https://generativelanguage.googleapis.com".into()),
        folders: Some(f.iter().map(|x| (x.0.into(), x.1.into(), format!("{home}/{}", x.2))).collect()),
        update_url: std::env::var("SADRANA_UPDATE").unwrap_or(sadrana_core::update::URL.into()),
    })
    .expect("open");
    app.start();
    // מקשיב למחשב המקומי בלבד
    let s = Arc::new(tiny_http::Server::http("127.0.0.1:7777").expect("port"));
    println!("http://127.0.0.1:7777");
    let ui = a[3].clone();
    let hs: Vec<_> = (0..12)
        .map(|_| {
            let (s, app, ui) = (s.clone(), app.clone(), ui.clone());
            std::thread::spawn(move || loop {
                let Ok(mut r) = s.recv() else { return };
                let mut b = vec![];
                let _ = std::io::Read::read_to_end(r.as_reader(), &mut b);
                let u = r.url().split('?').next().unwrap_or("/").to_string();
                // סימולציה של אירועי מעטפת (גרירה, תפריט ימני)
                if let Some(k) = u.strip_prefix("/dev/") {
                    let v: serde_json::Value = serde_json::from_slice(&b).unwrap_or_default();
                    if k == "do" {
                        app.inbox.lock().unwrap().push(v.clone());
                    }
                    app.emit(k, v);
                }
                let (st, mime, body) = if u.starts_with("/api/") || u.starts_with("/thumb/") {
                    let x = api::handle(&app, &Sh, &u, &b);
                    (x.status, x.mime, x.body)
                } else {
                    let f = if u == "/" || u == "/quick" { "index.html".to_string() } else { u.trim_start_matches('/').replace("..", "") };
                    match std::fs::read(format!("{ui}/{f}")) {
                        Ok(d) => (200, sadrana_core::kinds::mime_of(f.rsplit('.').next().unwrap_or("")).to_string(), d),
                        Err(_) => (404, "text/plain".into(), vec![]),
                    }
                };
                let _ = r.respond(tiny_http::Response::from_data(body).with_status_code(st).with_header(tiny_http::Header::from_bytes("content-type", mime).unwrap()));
            })
        })
        .collect();
    for h in hs {
        let _ = h.join();
    }
}
