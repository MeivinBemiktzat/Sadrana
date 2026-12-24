//! תרגום לאנגלית של הודעות Windows, מאותו מילון שמשמש את הממשק.
use serde_json::Value;
use std::sync::OnceLock;

struct Dict {
    exact: serde_json::Map<String, Value>,
    /// חלקים קבועים, והתרגום שלהם עם {0}, {1}
    forms: Vec<(Vec<String>, String)>,
}
fn dict() -> &'static Dict {
    static D: OnceLock<Dict> = OnceLock::new();
    D.get_or_init(|| {
        let exact: serde_json::Map<String, Value> = serde_json::from_str(include_str!("../../ui/src/en.json")).unwrap_or_default();
        let mut forms: Vec<(Vec<String>, String)> = exact.iter().filter(|(k, _)| k.contains("{0}")).map(|(k, v)| (k.split('{').enumerate().map(|(i, p)| if i == 0 { p.into() } else { p.split_once('}').map(|x| x.1).unwrap_or("").into() }).collect(), v.as_str().unwrap_or("").into())).collect();
        forms.sort_by_key(|f| std::cmp::Reverse(f.0.iter().map(|p| p.len()).sum::<usize>()));
        Dict { exact, forms }
    })
}
fn fit<'a>(parts: &[String], t: &'a str) -> Option<Vec<&'a str>> {
    let mut rest = t.strip_prefix(parts[0].as_str())?;
    let mut out = vec![];
    for (i, p) in parts.iter().enumerate().skip(1) {
        if i == parts.len() - 1 {
            out.push(rest.strip_suffix(p.as_str())?);
            break;
        }
        let at = rest.find(p.as_str())?;
        out.push(&rest[..at]);
        rest = &rest[at + p.len()..];
    }
    Some(out)
}
pub fn en(t: &str) -> String {
    if !t.chars().any(|c| ('א'..='ת').contains(&c)) {
        return t.into();
    }
    let d = dict();
    if let Some(v) = d.exact.get(t).and_then(|v| v.as_str()) {
        return v.into();
    }
    for (p, v) in &d.forms {
        if let Some(a) = fit(p, t) {
            let mut o = v.clone();
            for (i, x) in a.iter().enumerate() {
                o = o.replace(&format!("{{{i}}}"), &en(x));
            }
            return o;
        }
    }
    t.into()
}
