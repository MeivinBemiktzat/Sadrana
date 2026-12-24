//! כלי PDF: איחוד, פיצול, בחירת עמודים, סיבוב, הקטנה ויצירה מתמונות. תמיד נוצר קובץ חדש.
use crate::{extract, util::*};
use lopdf::{dictionary, Dictionary, Document, Object, ObjectId, Stream};
use serde_json::Value;
use std::collections::BTreeMap;

fn load(p: &str) -> R<Document> {
    let b = std::fs::read(p).map_err(|e| format!("{}: {}", name_of(p), io_he(&e)))?;
    let d = std::panic::catch_unwind(|| Document::load_mem(&b)).map_err(|_| ()).and_then(|r| r.map_err(|_| ())).map_err(|_| format!("{}: לא ניתן לקרוא את ה-PDF. ייתכן שהוא פגום או מוגן בסיסמה", name_of(p)))?;
    if d.is_encrypted() || d.trailer.get(b"Encrypt").is_ok() {
        return Err(format!("{}: הקובץ מוגן בסיסמה", name_of(p)));
    }
    if d.get_pages().is_empty() {
        return Err(format!("{}: לא נמצאו עמודים בקובץ", name_of(p)));
    }
    Ok(d)
}

pub fn count(p: &str) -> R<usize> {
    Ok(load(p)?.get_pages().len())
}

/// "1-3,5" לרשימת מספרי עמודים, לפי הסדר שנכתב.
pub fn pages(s: &str, total: usize) -> R<Vec<u32>> {
    let mut v = vec![];
    for x in s.split([',', ';', ' ']).filter(|x| !x.is_empty()) {
        let n = |t: &str| t.trim().parse::<u32>().ok().filter(|n| *n >= 1);
        let (a, b) = match x.split_once('-') {
            Some((a, "")) => (n(a), Some(total as u32)),
            Some((a, b)) => (n(a), n(b)),
            None => (n(x), n(x)),
        };
        let (Some(a), Some(b)) = (a, b) else { return Err(format!("טווח העמודים \"{x}\" אינו תקין. דוגמה: 1-3,5")) };
        if a as usize > total || b as usize > total {
            return Err(format!("בקובץ יש {total} עמודים בלבד"));
        }
        if a <= b { v.extend(a..=b) } else { v.extend((b..=a).rev()) }
    }
    let mut seen = std::collections::HashSet::new();
    v.retain(|x| seen.insert(*x));
    if v.is_empty() { Err("לא צוינו עמודים".into()) } else { Ok(v) }
}

/// מאפיינים שעמוד יורש מהעץ נכתבים בו ישירות, כדי שלא יאבדו כשהעץ נבנה מחדש.
fn flatten(d: &mut Document) {
    for id in d.get_pages().into_values().collect::<Vec<_>>() {
        for k in [&b"Resources"[..], b"MediaBox", b"CropBox", b"Rotate"] {
            let mut cur = Some(id);
            let mut found = None;
            for _ in 0..50 {
                let Some(o) = cur.and_then(|i| d.get_dictionary(i).ok()) else { break };
                if let Ok(v) = o.get(k) {
                    found = (cur != Some(id)).then(|| v.clone());
                    break;
                }
                cur = o.get(b"Parent").and_then(|p| p.as_reference()).ok();
            }
            if let (Some(v), Ok(p)) = (found, d.get_object_mut(id).and_then(|o| o.as_dict_mut())) {
                p.set(k, v);
            }
        }
    }
}

fn build(mut objects: BTreeMap<ObjectId, Object>, kids: Vec<ObjectId>, max: u32) -> Document {
    let mut d = Document::with_version("1.7");
    let root = (max + 1, 0);
    for k in &kids {
        if let Some(Ok(p)) = objects.get_mut(k).map(|o| o.as_dict_mut()) {
            p.set("Parent", root);
        }
    }
    objects.insert(root, dictionary! {"Type" => "Pages", "Count" => kids.len() as i64, "Kids" => kids.into_iter().map(Object::Reference).collect::<Vec<_>>()}.into());
    objects.insert((max + 2, 0), dictionary! {"Type" => "Catalog", "Pages" => root}.into());
    d.objects = objects;
    d.max_id = max + 2;
    d.trailer.set("Root", (max + 2, 0));
    d.prune_objects();
    d.renumber_objects();
    d
}

fn assemble(src: Vec<(Document, Vec<u32>)>) -> Document {
    let (mut objects, mut kids, mut max) = (BTreeMap::new(), vec![], 0u32);
    for (mut d, pick) in src {
        flatten(&mut d);
        d.renumber_objects_with(max + 1);
        max = d.max_id.max(max);
        let pg = d.get_pages();
        kids.extend(pick.iter().filter_map(|n| pg.get(n)).copied());
        objects.extend(d.objects);
    }
    build(objects, kids, max)
}

fn save(mut d: Document, dst: &str) -> R<()> {
    let mut b = vec![];
    d.save_to(&mut b).map_err(|_| "יצירת ה-PDF נכשלה".to_string())?;
    std::fs::write(dst, b).map_err(|e| io_he(&e))
}

fn jpeg(img: &image::RgbImage, q: u8) -> R<Vec<u8>> {
    let mut o = std::io::Cursor::new(vec![]);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut o, q).encode_image(img).es()?;
    Ok(o.into_inner())
}

fn shrink(d: &mut Document, side: u32, q: u8) {
    let ids: Vec<ObjectId> = d.objects.iter().filter(|(_, o)| o.as_stream().is_ok_and(|s| s.dict.get(b"Subtype").and_then(|x| x.as_name()).is_ok_and(|n| n == b"Image"))).map(|x| *x.0).collect();
    for id in ids {
        let Ok(s) = d.get_object(id).and_then(|o| o.as_stream()) else { continue };
        let int = |k: &[u8]| s.dict.get(k).ok().and_then(|v| d.dereference(v).ok()).and_then(|v| v.1.as_i64().ok()).unwrap_or(0);
        let (w, h) = (int(b"Width") as u32, int(b"Height") as u32);
        // מסכות, תמונות זעירות והגדרות צבע מיוחדות נשארות כמו שהן
        if s.content.len() < 30_000 || s.dict.has(b"Decode") || s.dict.has(b"Mask") || int(b"BitsPerComponent") != 8 || w == 0 || h == 0 {
            continue;
        }
        let f: Vec<&[u8]> = match s.dict.get(b"Filter") {
            Ok(Object::Name(n)) => vec![n],
            Ok(Object::Array(a)) => a.iter().filter_map(|x| x.as_name().ok()).collect(),
            _ => vec![],
        };
        let img = if f == [b"DCTDecode"] {
            // CMYK אינו מומר, כדי שלא ישתנו הצבעים
            match image::load_from_memory_with_format(&s.content, image::ImageFormat::Jpeg) {
                Ok(i) if i.color().channel_count() == 3 && !s.content.windows(5).take(4000).any(|w| w == b"Adobe" ) || matches!(s.dict.get(b"ColorSpace"), Ok(Object::Name(n)) if n == b"DeviceRGB" || n == b"DeviceGray") => i.to_rgb8(),
                _ => continue,
            }
        } else if f == [b"FlateDecode"] && matches!(s.dict.get(b"ColorSpace"), Ok(Object::Name(n)) if n == b"DeviceRGB") {
            match s.decompressed_content().ok().filter(|c| c.len() == w as usize * h as usize * 3).and_then(|c| image::RgbImage::from_raw(w, h, c)) {
                Some(i) => i,
                None => continue,
            }
        } else {
            continue;
        };
        let img = if img.width().max(img.height()) > side { image::DynamicImage::ImageRgb8(img).resize(side, side, image::imageops::FilterType::Triangle).to_rgb8() } else { img };
        let Ok(b) = jpeg(&img, q) else { continue };
        if b.len() * 10 > s.content.len() * 9 {
            continue;
        }
        if let Ok(s) = d.get_object_mut(id).and_then(|o| o.as_stream_mut()) {
            s.dict.remove(b"DecodeParms");
            s.dict.set("Filter", "DCTDecode");
            s.dict.set("ColorSpace", "DeviceRGB");
            s.dict.set("Width", img.width() as i64);
            s.dict.set("Height", img.height() as i64);
            s.set_content(b);
        }
    }
}

/// תמונה בכיוון הנכון, על רקע לבן במקום שקיפות.
pub fn flat_image(p: &str, side: u32) -> R<image::RgbImage> {
    let mut i = extract::open_upright(p)?;
    if side > 0 && i.width().max(i.height()) > side {
        i = i.resize(side, side, image::imageops::FilterType::Lanczos3);
    }
    Ok(extract::on_white(&i))
}

fn from_images(files: &[String], dst: &str) -> R<()> {
    let (mut o, mut kids, mut n) = (BTreeMap::new(), vec![], 0u32);
    for f in files {
        let i = flat_image(f, 2400).map_err(|e| format!("{}: {e}", name_of(f)))?;
        let (w, h) = (i.width() as f32, i.height() as f32);
        let (pw, ph) = if w > h { (842.0, 595.0) } else { (595.0, 842.0) };
        let k = (pw / w).min(ph / h);
        let (dw, dh) = (w * k, h * k);
        let mut dict = Dictionary::new();
        for (a, b) in [("Type", "XObject"), ("Subtype", "Image"), ("ColorSpace", "DeviceRGB"), ("Filter", "DCTDecode")] {
            dict.set(a, b);
        }
        dict.set("Width", w as i64);
        dict.set("Height", h as i64);
        dict.set("BitsPerComponent", 8);
        o.insert((n + 1, 0), Stream::new(dict, jpeg(&i, 86)?).with_compression(false).into());
        o.insert((n + 2, 0), Stream::new(Dictionary::new(), format!("q {dw} 0 0 {dh} {} {} cm /I Do Q", (pw - dw) / 2.0, (ph - dh) / 2.0).into_bytes()).into());
        o.insert((n + 3, 0), dictionary! {"Type" => "Page", "MediaBox" => vec![0.into(), 0.into(), Object::Real(pw), Object::Real(ph)], "Contents" => (n + 2, 0), "Resources" => dictionary! {"XObject" => dictionary! {"I" => (n + 1, 0)}}}.into());
        kids.push((n + 3, 0));
        n += 3;
    }
    save(build(o, kids, n), dst)
}

/// תמונות JPEG שמוטמעות ב-PDF סרוק, לזיהוי טקסט מקומי.
pub fn jpegs(p: &str, max: usize) -> R<Vec<Vec<u8>>> {
    let d = load(p)?;
    Ok(d.objects.values().filter_map(|o| o.as_stream().ok()).filter(|s| s.content.len() > 20_000 && matches!(s.dict.get(b"Filter"), Ok(Object::Name(n)) if n == b"DCTDecode")).take(max).map(|s| s.content.clone()).collect())
}

pub fn title(a: &str) -> &'static str {
    match a {
        "merge" => "איחוד קובצי PDF",
        "split" => "פיצול PDF לעמודים",
        "extract" => "שמירת עמודים נבחרים",
        "remove" => "הסרת עמודים",
        "rotate" => "סיבוב עמודים",
        "compress" => "הקטנת PDF",
        "images" => "יצירת PDF מתמונות",
        _ => "",
    }
}

pub fn files_of(src: &str, data: &Value) -> Vec<String> {
    let mut f: Vec<String> = data["files"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(clean_path)).collect();
    if f.is_empty() && !src.is_empty() {
        f.push(src.into());
    }
    f
}

/// מבצע פעולה ומחזיר תיאור תוצאה. ב-split היעד הוא תיקייה.
pub fn run(src: &str, dst: &str, data: &Value) -> R<Value> {
    let act = data["action"].as_str().unwrap_or("");
    let files = files_of(src, data);
    let one = files.first().ok_or("לא נבחר קובץ")?;
    let sel = data["pages"].as_str().unwrap_or("").trim().to_string();
    match act {
        "merge" => {
            if files.len() < 2 {
                return Err("לאיחוד דרושים לפחות שני קבצים".into());
            }
            let v = files.iter().map(|f| load(f).map(|d| { let n = d.get_pages().keys().copied().collect(); (d, n) })).collect::<R<Vec<_>>>()?;
            save(assemble(v), dst)?;
        }
        "extract" | "remove" => {
            let d = load(one)?;
            let all: Vec<u32> = d.get_pages().keys().copied().collect();
            let p = pages(&sel, all.len())?;
            let p = if act == "extract" { p } else { all.into_iter().filter(|n| !p.contains(n)).collect() };
            if p.is_empty() {
                return Err("לא יישארו עמודים בקובץ".into());
            }
            save(assemble(vec![(d, p)]), dst)?;
        }
        "split" => {
            let d = load(one)?;
            let all: Vec<u32> = d.get_pages().keys().copied().collect();
            if all.len() > 1000 {
                return Err("הקובץ גדול מדי לפיצול (מעל 1,000 עמודים)".into());
            }
            std::fs::create_dir_all(dst).map_err(|e| io_he(&e))?;
            let w = all.len().to_string().len();
            for n in &all {
                save(assemble(vec![(d.clone(), vec![*n])]), &join(dst, &format!("{} {:0w$}.pdf", stem_of(&name_of(one)), n)))?;
            }
            return Ok(serde_json::json!({"files": all.len()}));
        }
        "rotate" => {
            let mut d = load(one)?;
            flatten(&mut d);
            let pg = d.get_pages();
            let deg = data["degrees"].as_i64().or_else(|| data["degrees"].as_str().and_then(|s| s.parse().ok())).unwrap_or(90);
            if deg % 90 != 0 {
                return Err("הסיבוב חייב להיות 90, 180 או 270 מעלות".into());
            }
            for n in if sel.is_empty() { pg.keys().copied().collect() } else { pages(&sel, pg.len())? } {
                let cur = d.get_dictionary(pg[&n]).ok().and_then(|p| p.get(b"Rotate").ok()).and_then(|r| r.as_i64().ok()).unwrap_or(0);
                if let Ok(p) = d.get_object_mut(pg[&n]).and_then(|o| o.as_dict_mut()) {
                    p.set("Rotate", (cur + deg).rem_euclid(360));
                }
            }
            save(d, dst)?;
        }
        "compress" => {
            let was = std::fs::metadata(one).map(|m| m.len()).unwrap_or(0);
            let mut d = load(one)?;
            let (side, q) = if data["quality"] == "small" { (1100, 55) } else { (1700, 72) };
            shrink(&mut d, side, q);
            d.prune_objects();
            d.compress();
            save(d, dst)?;
            let is = std::fs::metadata(dst).map(|m| m.len()).unwrap_or(0);
            if is * 100 >= was * 97 {
                let _ = std::fs::remove_file(dst);
                return Err("הקובץ כבר קטן, ולא נמצא בו מה להקטין".into());
            }
            return Ok(serde_json::json!({"before": was, "after": is}));
        }
        "images" => from_images(&files, dst)?,
        _ => return Err("פעולת PDF לא מוכרת".into()),
    }
    Ok(serde_json::json!({"pages": count(dst)?}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn tools() {
        let t = std::env::temp_dir().join(format!("sadrana-pdf-{}", std::process::id()));
        std::fs::create_dir_all(&t).unwrap();
        let f = |n: &str| t.join(n).to_string_lossy().to_string();
        let mut img = image::RgbImage::new(2600, 1800);
        for (x, y, p) in img.enumerate_pixels_mut() {
            p.0 = [(x * 7 % 251) as u8, (y * 3 % 241) as u8, ((x ^ y) % 256) as u8];
        }
        img.save(f("a.png")).unwrap();
        image::imageops::rotate90(&img).save(f("b.png")).unwrap();
        run("", &f("i.pdf"), &json!({"action": "images", "files": [f("a.png"), f("b.png")]})).unwrap();
        assert_eq!(count(&f("i.pdf")).unwrap(), 2);
        assert_eq!(run("", &f("m.pdf"), &json!({"action": "merge", "files": [f("i.pdf"), f("i.pdf")]})).unwrap()["pages"], 4);
        assert_eq!(run(&f("m.pdf"), &f("x.pdf"), &json!({"action": "extract", "pages": "4,1-2"})).unwrap()["pages"], 3);
        assert_eq!(run(&f("m.pdf"), &f("r.pdf"), &json!({"action": "remove", "pages": "2-"})).unwrap()["pages"], 1);
        assert_eq!(run(&f("m.pdf"), &f("s"), &json!({"action": "split"})).unwrap()["files"], 4);
        run(&f("m.pdf"), &f("t.pdf"), &json!({"action": "rotate", "degrees": 90, "pages": "1"})).unwrap();
        let d = load(&f("t.pdf")).unwrap();
        assert_eq!(d.get_dictionary(d.get_pages()[&1]).unwrap().get(b"Rotate").unwrap().as_i64().unwrap(), 90);
        let c = run(&f("m.pdf"), &f("c.pdf"), &json!({"action": "compress", "quality": "small"})).unwrap();
        assert!(c["after"].as_u64() < c["before"].as_u64());
        assert!(pages("9", 4).is_err() && pages("a", 4).is_err());
        assert_eq!(jpegs(&f("i.pdf"), 9).unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(t);
    }
}
