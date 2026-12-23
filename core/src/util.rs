//! עזרי נתיבים, זמן ושגיאות.
use std::path::{Path, PathBuf, MAIN_SEPARATOR};
use std::time::{SystemTime, UNIX_EPOCH};

pub type R<T> = Result<T, String>;

pub trait ErrStr<T> {
    fn es(self) -> R<T>;
}
impl<T, E: std::fmt::Display> ErrStr<T> for Result<T, E> {
    fn es(self) -> R<T> {
        self.map_err(|e| e.to_string())
    }
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub fn mtime_of(md: &std::fs::Metadata) -> i64 {
    md.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0)
}
pub fn ctime_of(md: &std::fs::Metadata) -> i64 {
    md.created().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or_else(|| mtime_of(md))
}

/// הודעת שגיאה בעברית לשגיאות מערכת קבצים נפוצות.
pub fn io_he(e: &std::io::Error) -> String {
    use std::io::ErrorKind::*;
    match e.kind() {
        NotFound => "הקובץ או התיקייה לא נמצאו".into(),
        PermissionDenied => "אין הרשאת גישה, או שהקובץ פתוח בתוכנה אחרת".into(),
        AlreadyExists => "כבר קיים פריט בשם הזה".into(),
        _ => match e.raw_os_error() {
            Some(32) | Some(33) if cfg!(windows) => "הקובץ פתוח כעת בתוכנה אחרת".into(),
            Some(112) if cfg!(windows) => "אין מספיק מקום פנוי בכונן".into(),
            Some(28) if !cfg!(windows) => "אין מספיק מקום פנוי בכונן".into(),
            _ => format!("שגיאת מערכת: {e}"),
        },
    }
}

/// מנקה נתיב: מאחד מפרידים, מסלק לוכסן מסיים, ופותר "." ו-"..".
pub fn clean_path(p: &str) -> String {
    let mut p = p.trim().trim_matches('"').to_string();
    if cfg!(windows) {
        p = p.replace('/', "\\");
        if let Some(rest) = p.strip_prefix("\\\\?\\") {
            p = rest.to_string();
        }
    }
    if let Some(rest) = p.strip_prefix('~') {
        if rest.is_empty() || rest.starts_with(['/', '\\']) {
            if let Some(h) = dirs::home_dir() {
                p = format!("{}{}", h.display(), rest);
            }
        }
    }
    let mut out = PathBuf::new();
    for c in Path::new(&p).components() {
        use std::path::Component::*;
        match c {
            CurDir => {}
            ParentDir => {
                out.pop();
            }
            _ => out.push(c.as_os_str()),
        }
    }
    let mut s = out.to_string_lossy().to_string();
    if cfg!(windows) && s.len() == 2 && s.ends_with(':') {
        s.push('\\');
    }
    s
}

pub fn is_abs(p: &str) -> bool {
    Path::new(p).is_absolute()
}

pub fn path_key(p: &str) -> String {
    if cfg!(windows) { p.to_lowercase() } else { p.to_string() }
}

pub fn same_path(a: &str, b: &str) -> bool {
    path_key(a) == path_key(b)
}

/// האם child נמצא בתוך parent (או שווה לו).
pub fn is_within(child: &str, parent: &str) -> bool {
    let (c, p) = (path_key(child), path_key(parent));
    let p = p.trim_end_matches(MAIN_SEPARATOR);
    c == p || c.strip_prefix(p).is_some_and(|r| r.starts_with(MAIN_SEPARATOR))
}

pub fn dir_prefix(p: &str) -> String {
    if p.ends_with(MAIN_SEPARATOR) { p.to_string() } else { format!("{p}{MAIN_SEPARATOR}") }
}

/// גבולות טווח לשאילתת "כל מה שמתחת לתיקייה" על עמודת path.
pub fn range_of(p: &str) -> (String, String) {
    let lo = dir_prefix(p);
    let mut hi = lo.clone();
    hi.pop();
    hi.push((MAIN_SEPARATOR as u8 + 1) as char);
    (lo, hi)
}

pub fn parent_of(p: &str) -> String {
    Path::new(p).parent().map(|x| x.to_string_lossy().to_string()).unwrap_or_default()
}
pub fn name_of(p: &str) -> String {
    Path::new(p).file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_else(|| p.to_string())
}
pub fn ext_of(name: &str) -> String {
    Path::new(name).extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default()
}
pub fn stem_of(name: &str) -> String {
    Path::new(name).file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default()
}
pub fn join(a: &str, b: &str) -> String {
    clean_path(&Path::new(a).join(b).to_string_lossy())
}

/// שם בטוח לקובץ/תיקייה ב-Windows, בלי מפרידי נתיב.
pub fn safe_name(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c })
        .collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let t = t.trim_matches(|c| c == '.' || c == ' ').to_string();
    let t: String = t.chars().take(120).collect();
    if t.is_empty() {
        return "ללא שם".into();
    }
    let up = stem_of(&t).to_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&up.as_str())
        || (up.len() == 4 && (up.starts_with("COM") || up.starts_with("LPT")) && up.as_bytes()[3].is_ascii_digit());
    if reserved { format!("_{t}") } else { t }
}

/// נתיב פנוי: מוסיף (2), (3)... אם היעד תפוס.
pub fn unique_path(p: &str) -> String {
    if !Path::new(p).exists() {
        return p.to_string();
    }
    let (dir, name) = (parent_of(p), name_of(p));
    let is_dir = Path::new(p).is_dir();
    let (stem, ext) = if is_dir { (name.clone(), String::new()) } else {
        let e = Path::new(&name).extension().map(|x| format!(".{}", x.to_string_lossy())).unwrap_or_default();
        (stem_of(&name), e)
    };
    for i in 2.. {
        let c = join(&dir, &format!("{stem} ({i}){ext}"));
        if !Path::new(&c).exists() {
            return c;
        }
    }
    unreachable!()
}

pub fn fmt_size(b: i64) -> String {
    let mut v = b as f64;
    for u in ["B", "KB", "MB", "GB"] {
        if v < 1024.0 {
            return if u == "B" { format!("{v:.0} {u}") } else { format!("{v:.1} {u}") };
        }
        v /= 1024.0;
    }
    format!("{v:.1} TB")
}

pub fn local(ts: i64) -> chrono::DateTime<chrono::Local> {
    use chrono::TimeZone;
    chrono::Local.timestamp_opt(ts, 0).single().unwrap_or_else(chrono::Local::now)
}
pub fn fmt_date(ts: i64) -> String {
    local(ts).format("%d/%m/%Y %H:%M").to_string()
}
pub fn day_key(ts: i64) -> String {
    local(ts).format("%Y-%m-%d").to_string()
}

pub fn cut(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { s.chars().take(n).collect::<String>() + "…" }
}

pub fn esc_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// מונע חלון מסוף מהבהב בהפעלת תהליך עזר.
#[cfg(windows)]
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        assert_eq!(safe_name("a/b\\..:c"), "a b .. c");
        assert_eq!(safe_name("../.."), "ללא שם");
        assert_eq!(safe_name("con.txt"), "_con.txt");
    }
    #[test]
    fn within() {
        let s = MAIN_SEPARATOR;
        assert!(is_within(&format!("{s}a{s}b"), &format!("{s}a")));
        assert!(!is_within(&format!("{s}ab"), &format!("{s}a")));
    }
}
