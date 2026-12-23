//! עיבוד שפה מקומי: פירוק למילים, גזירה קלה לעברית, מושגים נרדפים ודמיון.
use std::collections::{HashMap, HashSet};

fn is_heb(c: char) -> bool {
    ('\u{05D0}'..='\u{05EA}').contains(&c)
}

/// מסיר ניקוד וטעמים.
pub fn strip_nikud(s: &str) -> String {
    s.chars().filter(|c| !('\u{0591}'..='\u{05C7}').contains(c) || *c == '\u{05BE}').map(|c| if c == '\u{05BE}' { ' ' } else { c }).collect()
}

pub fn tokens(s: &str) -> Vec<String> {
    let s = strip_nikud(s);
    let mut out = vec![];
    let mut cur = String::new();
    let mut prev = ' ';
    for c in s.chars() {
        // גרש/גרשיים בתוך מילה עברית נחשבים חלק ממנה (חו"ל)
        if (c == '"' || c == '\'' || c == '״' || c == '׳') && is_heb(prev) {
            continue;
        }
        let camel = c.is_uppercase() && prev.is_lowercase();
        let kind_switch = (c.is_ascii_digit() && prev.is_alphabetic()) || (c.is_alphabetic() && prev.is_ascii_digit());
        if !c.is_alphanumeric() || camel || kind_switch {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        }
        if c.is_alphanumeric() {
            cur.extend(c.to_lowercase());
        }
        prev = c;
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn definal(s: &str) -> String {
    let mut v: Vec<char> = s.chars().collect();
    if let Some(l) = v.last_mut() {
        *l = match *l { 'ם' => 'מ', 'ן' => 'נ', 'ץ' => 'צ', 'ף' => 'פ', 'ך' => 'כ', c => c };
    }
    v.into_iter().collect()
}

/// צורות בסיס אפשריות: הסרת אותיות שימוש וסיומות רבים.
pub fn stems(w: &str) -> Vec<String> {
    let ch: Vec<char> = w.chars().collect();
    let mut out: Vec<String> = vec![];
    if ch.iter().all(|c| is_heb(*c)) && ch.len() >= 3 {
        let mut bases = vec![ch.clone()];
        let mut i = 0;
        while i < 3 && ch.len() - i > 3 && "והבלמשכ".contains(ch[i]) {
            i += 1;
            bases.push(ch[i..].to_vec());
        }
        for b in bases {
            let s: String = b.iter().collect();
            out.push(definal(&s));
            for suf in ["יות", "ים", "ות", "ית", "ה", "ת", "י"] {
                if let Some(x) = s.strip_suffix(suf) {
                    if x.chars().count() >= 3 {
                        out.push(definal(x));
                    }
                }
            }
        }
    } else if w.is_ascii() && w.len() > 3 {
        for suf in ["ies", "es", "s", "ing", "ed"] {
            if let Some(x) = w.strip_suffix(suf) {
                if x.len() >= 3 {
                    out.push(if suf == "ies" { format!("{x}y") } else { x.to_string() });
                }
            }
        }
    }
    let mut seen = HashSet::new();
    out.retain(|x| x != w && seen.insert(x.clone()));
    out
}

/// קבוצות מושגים דו־לשוניות – מאפשרות חיפוש לפי משמעות גם ללא חיבור לאינטרנט.
const CONCEPTS: &[&str] = &[
    "חשבונית invoice קבלה receipt חיוב billing חשבון bill",
    "חוזה contract הסכם agreement",
    "מכונית car רכב vehicle auto אוטו",
    "מרוץ race racing מרוצים",
    "קורות cv resume",
    "תקציב budget הוצאות expenses הכנסות",
    "דוח report סיכום summary",
    "מצגת presentation slides שקופיות",
    "תמונה photo image picture צילום pic img",
    "סרטון video סרט movie clip",
    "מוזיקה music שיר song שירים songs אלבום album",
    "הקלטה recording audio שמע",
    "מכתב letter",
    "הצעה proposal quote",
    "מחיר price עלות cost תמחור pricing",
    "לקוח client customer",
    "ספק supplier vendor",
    "עובד employee עובדים staff",
    "משכורת salary שכר payroll תלוש payslip",
    "מס tax מיסים מעמ vat",
    "בנק bank",
    "ביטוח insurance פוליסה policy",
    "בית house home דירה apartment",
    "שכירות rent rental lease",
    "משכנתא mortgage הלוואה loan",
    "טיול trip travel נסיעה חופשה vacation",
    "טיסה flight כרטיס ticket",
    "חתונה wedding",
    "משפחה family",
    "ילד child kid ילדים kids children",
    "לימוד study לימודים studies שיעור lesson",
    "מבחן exam test בחינה",
    "ספר book ספרים books",
    "תורה torah פרשה parasha",
    "עבודה work job",
    "פרויקט project",
    "עיצוב design",
    "לוגו logo סמליל",
    "אייקון icon סמל",
    "קוד code תוכנה software",
    "אתר website site web",
    "משחק game משחקים games",
    "גיבוי backup",
    "הגדרות settings config configuration",
    "מדריך guide tutorial manual הוראות instructions",
    "תוכנית plan תכנון planning",
    "רשימה list",
    "פגישה meeting פרוטוקול minutes",
    "אדום red אדומה",
    "כחול blue כחולה",
    "ירוק green ירוקה",
    "צהוב yellow צהובה",
    "שחור black שחורה",
    "לבן white לבנה",
    "כתום orange כתומה",
    "סגול purple סגולה",
    "ורוד pink ורודה",
    "אפור gray grey אפורה",
    "חום brown חומה",
    "תעודה certificate",
    "רישיון license",
    "דרכון passport",
    "רפואי medical רופא doctor",
    "מתכון recipe אוכל food",
    "כלב dog",
    "חתול cat",
    "ים sea beach חוף",
    "הר mountain הרים",
    "עץ tree יער forest",
    "עיר city",
    "מפה map",
    "לוח calendar יומן schedule לוז",
    "סיסמה password",
    "טופס form",
    "שיווק marketing פרסום advertising",
    "מכירות sales מכירה sale",
    "מלאי inventory",
    "הזמנה order הזמנות orders",
    "משלוח shipping delivery",
    "טורבו turbo",
    "קארט kart קארטינג karting",
];

fn concept_map() -> &'static HashMap<&'static str, Vec<usize>> {
    static M: std::sync::OnceLock<HashMap<&'static str, Vec<usize>>> = std::sync::OnceLock::new();
    M.get_or_init(|| {
        let mut m: HashMap<&str, Vec<usize>> = HashMap::new();
        for (i, l) in CONCEPTS.iter().enumerate() {
            for w in l.split(' ') {
                m.entry(w).or_default().push(i);
            }
        }
        m
    })
}

/// נרדפים של מילה (כולל בין עברית לאנגלית).
pub fn synonyms(w: &str) -> Vec<String> {
    let m = concept_map();
    let mut out = vec![];
    for f in std::iter::once(w.to_string()).chain(stems(w)) {
        if let Some(ix) = m.get(f.as_str()) {
            for i in ix {
                out.extend(CONCEPTS[*i].split(' ').filter(|x| *x != w).map(String::from));
            }
            break;
        }
    }
    out
}

const STOP: &str = " הבא הבאה בנושא לכבוד לשבוע כולל עבור סופי בחירת עדכן img xlsx docx pdf new copy של את על עם אל מן או גם כי לא יש אין זה זו זאת הוא היא הם הן אני אתה אנחנו כל כדי אם אבל רק עוד מה מי איך איפה שלי שלך שלו שלה שלנו היה היו להיות לפי אחר אחרי לפני בין יותר מאוד כמו אשר the a an of to in on for and or is are was were be by with at from as it this that these those not no we you he she they i my your our its if then else true false null none new return import const let var function class public private static void int string def self end use using none http https www com org ";

pub fn is_stop(w: &str) -> bool {
    w.chars().count() < 2 || STOP.contains(&format!(" {w} "))
}

/// מילים משמעותיות לשימוש בזיהוי נושאים.
pub fn terms(s: &str, cap: usize) -> Vec<String> {
    tokens(s)
        .into_iter()
        .filter(|w| !is_stop(w) && w.chars().count() <= 24 && w.chars().any(|c| c.is_alphabetic()) && w.chars().count() > 2)
        .take(cap)
        .map(|w| {
            // מאחד צורות עם ה"א הידיעה/וי"ו החיבור לצורה הקצרה
            let c: Vec<char> = w.chars().collect();
            if c.len() > 4 && is_heb(c[0]) && "וה".contains(c[0]) { c[1..].iter().collect() } else { w }
        })
        .collect()
}

/// עמודת הגזעים לאינדקס: צורות בסיס של שם, נתיב ותוכן.
pub fn stem_column(name: &str, dir: &str, body: &str) -> String {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = String::new();
    for t in tokens(name).into_iter().chain(tokens(dir)).chain(tokens(body).into_iter().take(20000)) {
        for s in stems(&t).into_iter().chain(std::iter::once(t)) {
            if seen.len() > 6000 {
                return out;
            }
            if !seen.contains(&s) {
                out.push_str(&s);
                out.push(' ');
                seen.insert(s);
            }
        }
    }
    out
}

/// טקסט עברי שחולץ בסדר חזותי (נפוץ ב-PDF) מזוהה לפי אותיות סופיות בתחילת מילים, ומתוקן.
pub fn fix_visual_hebrew(s: &str) -> String {
    let (mut start, mut end) = (0, 0);
    for w in s.split_whitespace() {
        let c: Vec<char> = w.chars().filter(|c| is_heb(*c)).collect();
        if c.len() < 2 {
            continue;
        }
        if "םןץףך".contains(c[0]) {
            start += 1;
        }
        if "םןץףך".contains(c[c.len() - 1]) {
            end += 1;
        }
    }
    if start <= 2 || start <= end * 2 {
        return s.to_string();
    }
    s.lines()
        .map(|l| {
            if !l.chars().any(is_heb) {
                return l.to_string();
            }
            let rev: Vec<char> = l.chars().rev().map(|c| match c { '(' => ')', ')' => '(', '[' => ']', ']' => '[', c => c }).collect();
            // מספרים ולועזית חוזרים לכיוונם המקורי
            let mut out = String::new();
            let mut run: Vec<char> = vec![];
            for c in rev {
                if c.is_ascii_alphanumeric() || (!run.is_empty() && ".,/:-@_%".contains(c)) {
                    run.push(c);
                } else {
                    flush(&mut run, &mut out);
                    out.push(c);
                }
            }
            flush(&mut run, &mut out);
            out
        })
        .collect::<Vec<_>>()
        .join("\n")
}
fn flush(run: &mut Vec<char>, out: &mut String) {
    let mut tail = vec![];
    while run.last().is_some_and(|c| !c.is_ascii_alphanumeric() && *c != '%') {
        tail.push(run.pop().unwrap());
    }
    out.extend(run.drain(..).rev());
    out.extend(tail.into_iter().rev());
}

/// בסיס שם ללא סימני גרסה – "דוח סופי v2 (1)" ו"דוח" מקבלים אותו בסיס.
pub fn version_base(stem: &str) -> (String, i64) {
    let mut n = 0i64;
    let mut ver = false;
    let mut out = vec![];
    let toks = tokens(stem);
    for (i, t) in toks.iter().enumerate() {
        if matches!(t.as_str(), "v" | "ver" | "version" | "rev" | "גרסה" | "גירסה" | "copy" | "עותק" | "final" | "סופי" | "סופית" | "חדש" | "new" | "old" | "ישן" | "draft" | "טיוטה" | "backup" | "גיבוי" | "מתוקן" | "fixed" | "updated" | "מעודכן") && i > 0 {
            ver = true;
            if matches!(t.as_str(), "final" | "סופי" | "סופית") {
                n += 1000;
            }
            continue;
        }
        if t.chars().all(|c| c.is_ascii_digit()) && t.len() <= 3 && i > 0 {
            let marked = ver || (i == toks.len() - 1 && stem.trim_end().ends_with(')'));
            if marked {
                n += t.parse::<i64>().unwrap_or(0);
                continue;
            }
        }
        out.push(t.clone());
    }
    (out.join(" "), n)
}

pub fn levenshtein(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut p: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut prev = p[0];
        p[0] = i;
        for j in 1..=b.len() {
            let t = p[j];
            p[j] = (prev + (a[i - 1] != b[j - 1]) as usize).min(p[j] + 1).min(p[j - 1] + 1);
            prev = t;
        }
    }
    p[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hebrew() {
        assert_eq!(tokens("TurboKart_v2-דוח חו\"ל"), ["turbo", "kart", "v", "2", "דוח", "חול"]);
        assert!(stems("והמכונית").contains(&"מכונית".to_string()));
        assert!(stems("חשבוניות").contains(&"חשבונ".to_string()));
        assert!(synonyms("המכונית").contains(&"car".to_string()));
        assert_eq!(fix_visual_hebrew("םולש םלוע ןאכ םימי 2024"), "2024 ימים כאן עולם שלום");
        assert_eq!(version_base("דוח שנתי סופי v2").0, version_base("דוח שנתי").0);
        assert_eq!(version_base("report (1)").0, "report");
        assert_ne!(version_base("פרק 1").0, version_base("פרק 2").0);
        assert_eq!(levenshtein("חשבונית", "חשבנית"), 1);
    }
}
