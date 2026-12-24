//! חילוץ תוכן ומטא־נתונים מקבצים – הכול מקומי.
use crate::{kinds::*, text, util::*};
use serde_json::{json, Map, Value};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

pub const MAX_TEXT: usize = 40_000;

#[derive(Default)]
pub struct Extracted {
    pub text: String,
    pub meta: Map<String, Value>,
    pub tags: Vec<String>,
    pub phash: Option<i64>,
}

pub fn decode_text(b: &[u8]) -> String {
    if b.starts_with(&[0xFF, 0xFE]) || b.starts_with(&[0xFE, 0xFF]) {
        let le = b[0] == 0xFF;
        let u: Vec<u16> = b[2..].chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
        return String::from_utf16_lossy(&u);
    }
    let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b);
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        // קטיעה באמצע תו בסוף החוצץ
        Err(e) if e.valid_up_to() + 4 > b.len() => String::from_utf8_lossy(&b[..e.valid_up_to()]).to_string(),
        // קידוד עברי ישן: windows-1255
        Err(_) => b
            .iter()
            .map(|&c| match c {
                0xE0..=0xFA => char::from_u32(0x05D0 + (c - 0xE0) as u32).unwrap(),
                0xA4 => '₪',
                0x91 | 0x92 => '\'',
                0x93 | 0x94 => '"',
                0x96 | 0x97 => '-',
                0xC0..=0xDF => ' ',
                c => c as char,
            })
            .collect(),
    }
}

fn read_head(path: &str, max: usize) -> R<Vec<u8>> {
    let mut v = vec![];
    File::open(path).map_err(|e| io_he(&e))?.take(max as u64).read_to_end(&mut v).map_err(|e| io_he(&e))?;
    Ok(v)
}

fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.char_indices().take(10).find(|x| x.1 == ';').map(|x| x.0);
        if let Some(e) = end {
            let ent = &rest[1..e];
            let c = match ent {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                _ => ent.strip_prefix('#').and_then(|n| n.strip_prefix('x').map(|h| u32::from_str_radix(h, 16).ok()).unwrap_or_else(|| n.parse().ok())).and_then(char::from_u32),
            };
            if let Some(c) = c {
                out.push(c);
                rest = &rest[e + 1..];
                continue;
            }
        }
        out.push('&');
        rest = &rest[1..];
    }
    out + rest
}

/// טקסט מתוך XML/HTML: סוגרי פסקה הופכים לשורה חדשה.
pub fn strip_tags(x: &str, html: bool) -> String {
    let mut out = String::new();
    let mut rest = x;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        if html {
            let head = rest.get(..8).unwrap_or(rest).to_ascii_lowercase();
            let skip = [("<script", "</script"), ("<style", "</style"), ("<!--", "-->")].iter().find(|s| head.starts_with(s.0));
            if let Some((_, close)) = skip {
                // ASCII בלבד – שומר על אורכי בתים זהים
                rest = rest.to_ascii_lowercase().find(close).map(|e| &rest[e..]).unwrap_or("");
                if let Some(r) = rest.strip_prefix("-->") {
                    rest = r;
                    continue;
                }
            }
        }
        let Some(e) = rest.find('>') else { rest = ""; break };
        let tag = &rest[1..e];
        let name = tag.trim_start_matches('/').split([' ', '/', '\n']).next().unwrap_or("");
        let local = name.rsplit(':').next().unwrap_or("");
        if (tag.starts_with('/') && matches!(local, "p" | "h" | "row" | "si" | "div" | "li" | "tr" | "h1" | "h2" | "h3" | "title")) || local == "br" {
            out.push('\n');
        } else if matches!(local, "tab" | "s" | "table-cell" | "td" | "c") {
            out.push(' ');
        }
        rest = &rest[e + 1..];
    }
    out.push_str(rest);
    let t = unescape(&out);
    let mut r = String::with_capacity(t.len());
    for l in t.lines() {
        let l = l.split_whitespace().collect::<Vec<_>>().join(" ");
        if !l.is_empty() {
            r.push_str(&l);
            r.push('\n');
        }
    }
    r
}

fn zip_entry<S: Read + Seek>(z: &mut zip::ZipArchive<S>, name: &str) -> Option<String> {
    let f = z.by_name(name).ok()?;
    let mut v = vec![];
    f.take(12_000_000).read_to_end(&mut v).ok()?;
    Some(decode_text(&v))
}

fn office(path: &str, ext: &str) -> R<String> {
    let mut z = zip::ZipArchive::new(File::open(path).map_err(|e| io_he(&e))?).map_err(|_| "הקובץ פגום או מוגן בסיסמה".to_string())?;
    let mut names: Vec<String> = z.file_names().map(String::from).collect();
    names.sort_by_key(|n| (n.len(), n.clone()));
    let mut out = String::new();
    let wanted = |n: &str| match ext {
        "docx" => n == "word/document.xml" || n.starts_with("word/header") || n.starts_with("word/footnotes"),
        "pptx" | "ppsx" => (n.starts_with("ppt/slides/slide") || n.starts_with("ppt/notesSlides/notes")) && n.ends_with(".xml"),
        "xlsx" | "xlsm" => n == "xl/sharedStrings.xml" || n == "xl/workbook.xml" || n.starts_with("xl/worksheets/sheet"),
        "epub" | "fb2" => n.ends_with("html") || n.ends_with(".htm"),
        _ => n == "content.xml",
    };
    for n in names.into_iter().filter(|n| wanted(n)) {
        if out.len() > MAX_TEXT * 3 {
            break;
        }
        let Some(x) = zip_entry(&mut z, &n) else { continue };
        if n == "xl/workbook.xml" {
            for p in x.split("<sheet ").skip(1) {
                if let Some(v) = p.split("name=\"").nth(1).and_then(|v| v.split('"').next()) {
                    out.push_str(&unescape(v));
                    out.push('\n');
                }
            }
        } else if n.starts_with("xl/worksheets") {
            // ערכים מספריים בלבד; מחרוזות משותפות כבר נקראו
            for c in x.split("<c ").skip(1).take(4000) {
                if !c.contains("t=\"s\"") {
                    if let Some(v) = c.split("<v>").nth(1).and_then(|v| v.split('<').next()) {
                        out.push_str(v);
                        out.push(' ');
                    }
                }
            }
        } else {
            out.push_str(&strip_tags(&x, ext == "epub"));
        }
    }
    Ok(out)
}

fn rtf(b: &[u8]) -> String {
    let s: Vec<char> = b.iter().map(|c| *c as char).collect();
    let mut out: Vec<u8> = vec![];
    let mut uni = String::new();
    let (mut i, mut depth, mut skip) = (0, 0i32, i32::MAX);
    let push = |out: &mut Vec<u8>, uni: &mut String| {
        if !out.is_empty() {
            uni.push_str(&decode_text(out));
            out.clear();
        }
    };
    while i < s.len() {
        match s[i] {
            '{' => {
                depth += 1;
                if s.get(i + 1) == Some(&'\\') && s.get(i + 2) == Some(&'*') && skip == i32::MAX {
                    skip = depth;
                }
                i += 1;
            }
            '}' => {
                if depth == skip {
                    skip = i32::MAX;
                }
                depth -= 1;
                i += 1;
            }
            '\\' => {
                i += 1;
                if s.get(i) == Some(&'\'') {
                    let h: String = s.get(i + 1..i + 3).unwrap_or(&[]).iter().collect();
                    if let (Ok(v), true) = (u8::from_str_radix(&h, 16), skip == i32::MAX) {
                        out.push(v);
                    }
                    i += 3;
                    continue;
                }
                let st = i;
                while i < s.len() && s[i].is_ascii_alphabetic() {
                    i += 1;
                }
                let word: String = s[st..i].iter().collect();
                let ns = i;
                while i < s.len() && (s[i].is_ascii_digit() || s[i] == '-') {
                    i += 1;
                }
                let num: String = s[ns..i].iter().collect();
                if st == i {
                    i += 1;
                    continue;
                }
                if s.get(i) == Some(&' ') {
                    i += 1;
                }
                if matches!(word.as_str(), "fonttbl" | "colortbl" | "stylesheet" | "pict" | "info") && skip == i32::MAX {
                    skip = depth;
                }
                if skip == i32::MAX {
                    if word == "u" {
                        push(&mut out, &mut uni);
                        let n: i32 = num.parse().unwrap_or(32);
                        uni.push(char::from_u32(if n < 0 { n + 65536 } else { n } as u32).unwrap_or(' '));
                        if s.get(i) == Some(&'?') {
                            i += 1;
                        }
                    } else if word == "par" || word == "line" {
                        out.push(b'\n');
                    } else if word == "tab" {
                        out.push(b' ');
                    }
                }
            }
            c => {
                if skip == i32::MAX && c != '\r' && c != '\n' {
                    out.push(c as u8);
                }
                i += 1;
            }
        }
    }
    push(&mut out, &mut uni);
    uni
}

/// חילוץ PDF בתהליכון נפרד עם מגבלת זמן, כי קבצים פגומים עלולים להיתקע או לקרוס.
fn pdf(path: &str) -> R<String> {
    let p = path.to_string();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .stack_size(16 << 20)
        .spawn(move || {
            let r = std::panic::catch_unwind(|| pdf_extract::extract_text(&p));
            let _ = tx.send(match r {
                Ok(Ok(t)) => Ok(t),
                Ok(Err(e)) => Err(format!("לא ניתן לקרוא את ה-PDF: {}", cut(&e.to_string(), 80))),
                Err(_) => Err("מבנה ה-PDF אינו נתמך".into()),
            });
        })
        .es()?;
    let t = rx.recv_timeout(std::time::Duration::from_secs(25)).map_err(|_| "חילוץ ה-PDF ארך זמן רב מדי".to_string())??;
    Ok(text::fix_visual_hebrew(&t))
}

/// שמות הצבעים השולטים בתמונה (לחיפוש "תמונה אדומה" ללא AI).
fn color_tags(img: &image::RgbImage) -> Vec<String> {
    let mut n: std::collections::HashMap<&str, usize> = Default::default();
    for p in img.pixels() {
        let [r, g, b] = p.0.map(|x| x as f32 / 255.0);
        let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
        let d = mx - mn;
        let c = if mx < 0.18 {
            "שחור"
        } else if d < 0.12 {
            if mx > 0.85 { "לבן" } else { "אפור" }
        } else {
            let h = 60.0 * if mx == r { ((g - b) / d).rem_euclid(6.0) } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
            match h as i32 {
                0..=14 | 345..=360 => if d / mx < 0.45 && mx > 0.7 { "ורוד" } else { "אדום" },
                15..=39 => if mx < 0.6 { "חום" } else { "כתום" },
                40..=68 => "צהוב",
                69..=165 => "ירוק",
                166..=255 => "כחול",
                256..=300 => "סגול",
                _ => "ורוד",
            }
        };
        *n.entry(c).or_default() += 1;
    }
    let total = (img.width() * img.height()) as f32;
    let mut v: Vec<_> = n.into_iter().filter(|x| x.1 as f32 / total > 0.12).collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    v.into_iter().take(3).map(|x| x.0.to_string()).collect()
}

pub fn open_image(path: &str) -> R<image::DynamicImage> {
    let mut r = image::ImageReader::open(path).map_err(|e| io_he(&e))?.with_guessed_format().es()?;
    let mut l = image::Limits::default();
    l.max_image_width = Some(20000);
    l.max_image_height = Some(20000);
    l.max_alloc = Some(400 << 20);
    r.limits(l);
    r.decode().map_err(|_| "תמונה פגומה או בתבנית שאינה נתמכת".to_string())
}

fn upright(path: &str, img: image::DynamicImage) -> image::DynamicImage {
    match exif_of(path, &mut Map::new()) {
        Some(3) => img.rotate180(),
        Some(6) => img.rotate90(),
        Some(8) => img.rotate270(),
        _ => img,
    }
}
pub fn open_upright(path: &str) -> R<image::DynamicImage> {
    Ok(upright(path, open_image(path)?))
}
/// רקע לבן לתמונות עם שקיפות.
pub fn on_white(img: &image::DynamicImage) -> image::RgbImage {
    let rgba = img.to_rgba8();
    let mut rgb = image::RgbImage::from_pixel(rgba.width(), rgba.height(), image::Rgb([255; 3]));
    for (x, y, p) in rgba.enumerate_pixels() {
        let a = p.0[3] as u32;
        let m = |c: u8| ((c as u32 * a + 255 * (255 - a)) / 255) as u8;
        rgb.put_pixel(x, y, image::Rgb([m(p.0[0]), m(p.0[1]), m(p.0[2])]));
    }
    rgb
}

fn exif_of(path: &str, m: &mut Map<String, Value>) -> Option<u32> {
    let f = File::open(path).ok()?;
    let e = exif::Reader::new().read_from_container(&mut std::io::BufReader::new(f)).ok()?;
    let s = |t| e.get_field(t, exif::In::PRIMARY).map(|f| f.display_value().to_string().trim_matches('"').trim().to_string());
    if let Some(c) = s(exif::Tag::Model) {
        m.insert("camera".into(), c.into());
    }
    if let Some(d) = s(exif::Tag::DateTimeOriginal) {
        m.insert("taken".into(), d.into());
    }
    e.get_field(exif::Tag::Orientation, exif::In::PRIMARY).and_then(|f| f.value.get_uint(0))
}

fn image_info(path: &str, size: i64, x: &mut Extracted) -> R<()> {
    exif_of(path, &mut x.meta);
    if size > 60 << 20 {
        return Ok(());
    }
    let img = open_image(path)?;
    x.meta.insert("width".into(), img.width().into());
    x.meta.insert("height".into(), img.height().into());
    x.tags = color_tags(&img.thumbnail_exact(48, 48).to_rgb8());
    let g = img.resize_exact(9, 8, image::imageops::FilterType::Triangle).to_luma8();
    let mut h = 0u64;
    for y in 0..8 {
        for c in 0..8 {
            h = h << 1 | (g.get_pixel(c, y).0[0] > g.get_pixel(c + 1, y).0[0]) as u64;
        }
    }
    x.phash = Some(h as i64);
    Ok(())
}

fn audio_info(path: &str, x: &mut Extracted) -> R<()> {
    use lofty::{file::AudioFile, file::TaggedFileExt, tag::Accessor};
    let f = std::panic::catch_unwind(|| lofty::read_from_path(path)).map_err(|_| "קובץ שמע פגום".to_string())?.map_err(|_| "לא נמצאו נתוני שמע קריאים".to_string())?;
    x.meta.insert("duration".into(), f.properties().duration().as_secs().into());
    if let Some(b) = f.properties().audio_bitrate() {
        x.meta.insert("bitrate".into(), b.into());
    }
    if let Some(t) = f.primary_tag().or(f.first_tag()) {
        for (k, v) in [("title", t.title()), ("artist", t.artist()), ("album", t.album()), ("genre", t.genre())] {
            if let Some(v) = v.filter(|v| !v.trim().is_empty()) {
                x.text.push_str(&v);
                x.text.push('\n');
                x.meta.insert(k.into(), v.trim().into());
            }
        }
        for (k, v) in [("year", t.year()), ("track", t.track()), ("track_total", t.track_total()), ("disc", t.disk())] {
            if let Some(v) = v.filter(|v| *v > 0) {
                x.meta.insert(k.into(), v.into());
            }
        }
    }
    Ok(())
}

pub fn extract(path: &str, ext: &str, kind: &str, size: i64) -> R<Extracted> {
    let mut x = Extracted::default();
    if size == 0 {
        return Ok(x);
    }
    match (kind, ext) {
        (_, "docx" | "odt" | "ods" | "odp" | "pptx" | "ppsx" | "xlsx" | "xlsm" | "epub") => {
            if size < 200 << 20 {
                x.text = office(path, ext)?
            }
        }
        (_, "pdf") => {
            if size < 60 << 20 {
                x.text = pdf(path)?
            }
        }
        (_, "rtf") => x.text = rtf(&read_head(path, 4 << 20)?),
        (_, "html" | "htm" | "xml" | "svg" | "fb2") => x.text = strip_tags(&decode_text(&read_head(path, 1 << 20)?), true),
        ("code", _) | (_, "txt" | "md" | "csv" | "tsv" | "log" | "tex" | "eml") => {
            let b = read_head(path, 400_000)?;
            if !b.iter().take(4000).any(|c| *c == 0) || b.starts_with(&[0xFF, 0xFE]) || b.starts_with(&[0xFE, 0xFF]) {
                x.text = decode_text(&b);
            }
        }
        ("image", "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp") => image_info(path, size, &mut x)?,
        ("audio", _) => audio_info(path, &mut x)?,
        ("archive", "zip") | ("app", "jar" | "apk") => {
            let z = zip::ZipArchive::new(File::open(path).map_err(|e| io_he(&e))?).map_err(|_| "ארכיון פגום".to_string())?;
            x.meta.insert("entries".into(), z.len().into());
            for n in z.file_names().take(2000) {
                x.text.push_str(n);
                x.text.push('\n');
            }
        }
        _ => {}
    }
    if x.text.len() > MAX_TEXT {
        x.text = x.text.chars().take(MAX_TEXT).collect();
    }
    Ok(x)
}

/// תמונה ממוזערת JPEG; נשמרת במטמון מקומי.
pub fn thumbnail(cache: &std::path::Path, path: &str, side: u32) -> R<Vec<u8>> {
    let md = std::fs::metadata(path).map_err(|e| io_he(&e))?;
    let key = blake3::hash(format!("{path}|{}|{}|{side}", md.len(), mtime_of(&md)).as_bytes()).to_hex();
    let f = cache.join(&key.as_str()[..32]);
    if let Ok(b) = std::fs::read(&f) {
        return Ok(b);
    }
    let rgb = on_white(&upright(path, open_image(path)?.thumbnail(side, side)));
    let mut out = std::io::Cursor::new(vec![]);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 80).encode_image(&rgb).es()?;
    let out = out.into_inner();
    let _ = std::fs::create_dir_all(cache);
    let _ = std::fs::write(f, &out);
    Ok(out)
}

pub fn full_hash(path: &str) -> R<String> {
    let mut f = File::open(path).map_err(|e| io_he(&e))?;
    let mut h = blake3::Hasher::new();
    let mut b = vec![0u8; 1 << 18];
    loop {
        let n = f.read(&mut b).map_err(|e| io_he(&e))?;
        if n == 0 {
            break;
        }
        h.update(&b[..n]);
    }
    Ok(h.finalize().to_hex().to_string())
}

/// טביעת אצבע מהירה: תחילת הקובץ וסופו.
pub fn quick_hash(path: &str, size: i64) -> R<String> {
    let mut f = File::open(path).map_err(|e| io_he(&e))?;
    let mut h = blake3::Hasher::new();
    let mut b = vec![];
    (&mut f).take(65536).read_to_end(&mut b).map_err(|e| io_he(&e))?;
    h.update(&b);
    if size > 131072 {
        f.seek(SeekFrom::End(-65536)).map_err(|e| io_he(&e))?;
        b.clear();
        f.read_to_end(&mut b).map_err(|e| io_he(&e))?;
        h.update(&b);
    }
    Ok(h.finalize().to_hex().to_string())
}

pub fn preview(path: &str) -> R<Value> {
    let md = std::fs::metadata(path).map_err(|e| io_he(&e))?;
    let name = name_of(path);
    let ext = ext_of(&name);
    let kind = kind_of(&ext);
    if md.is_dir() {
        return Err("זו תיקייה".into());
    }
    Ok(match extract(path, &ext, kind, md.len() as i64) {
        Ok(x) => json!({"text": cut(&x.text, 12000), "meta": x.meta, "colors": x.tags}),
        Err(e) => json!({"error": e}),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text_formats() {
        assert_eq!(decode_text(&[0xF9, 0xEC, 0xE5, 0xED]), "שלום");
        assert_eq!(strip_tags("<w:p><w:t>א &amp; ב</w:t></w:p><w:p>ג</w:p>", false), "א & ב\nג\n");
        assert_eq!(strip_tags("<style>x{}</style><p>hi<!-- no --></p>", true).trim(), "hi");
        assert_eq!(rtf(b"{\\rtf1{\\fonttbl x;}\\u1513?\\u1500? ok\\par}").trim(), "של ok");
    }
}
