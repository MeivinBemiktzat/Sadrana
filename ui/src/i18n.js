// ממשק באנגלית: המחרוזות נכתבות בעברית, ומתורגמות בזמן יצירת הרכיבים לפי המילון en.json.
import { Fragment, options } from "preact";
import dict from "./en.json";

export const lang = localStorage.lang === "en" ? "en" : "he";
export const en = lang === "en";
document.documentElement.lang = lang;
document.documentElement.dir = en ? "ltr" : "rtl";
const HE = /[\u05d0-\u05ea]/;
const cache = new Map();
/* תבניות עם חלקים משתנים, מהספציפית לכללית */
const forms = !en ? [] : Object.keys(dict).filter((k) => k.includes("{0}")).map((k) => {
  const parts = k.split(/\{\d+\}/);
  return [new RegExp("^" + parts.map((p) => p.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("([\\s\\S]*?)") + "$"), dict[k], parts.join("").length];
}).sort((a, b) => b[2] - a[2]);
function find(s) {
  if (dict[s] != null) return dict[s];
  const n = s.match(/^([\d.,]+) (.+)$/); // מספר ושם עצם: "5 קבצים"
  if (n && dict[n[2]] != null) return n[1] + " " + dict[n[2]];
  for (const [r, v] of forms) { const m = s.match(r); if (m) return v.replace(/\{(\d+)\}/g, (_, i) => tr(m[+i + 1] ?? "")); }
  for (const c of ["\n", " · ", ". ", ", ", ": "]) if (s.includes(c)) {
    const p = s.split(c), q = p.map(tr);
    if (q.some((x, i) => x !== p[i])) return q.join(c);
  }
  return s;
}
export function tr(s) {
  if (!en || typeof s !== "string" || !HE.test(s)) return s;
  let v = cache.get(s);
  if (v == null) {
    const [, a, x, b] = s.match(/^(\s*)([\s\S]*?)(\s*)$/);
    v = a + find(x) + b;
    if (cache.size > 5000) cache.clear();
    cache.set(s, v);
  }
  return v;
}
if (en) {
  document.title = "Sadrana";
  const kids = (c) => (typeof c === "string" ? tr(c) : Array.isArray(c) ? c.map(kids) : c);
  const old = options.vnode;
  const cap = (o, n) => (typeof n === "string" && n !== o ? n.replace(/^[a-z]/, (c) => c.toUpperCase()) : n);
  // כותרות וכפתורים מתחילים באות גדולה
  const big = (o, n) => { if (!Array.isArray(o)) return cap(o, n); const i = n.findIndex((x) => typeof x === "string"); if (i >= 0) n[i] = cap(o[i], n[i]); return n; };
  options.vnode = (v) => {
    const p = v.props;
    if (v.type === Fragment && p) p.children = kids(p.children);
    if (typeof v.type === "string" && p) {
      for (const k of ["title", "aria-label", "placeholder", "alt"]) if (p[k]) p[k] = tr(p[k]);
      // תוכן של המשתמש (שמות קבצים, הודעות) מסומן ב-dir=auto ואינו מתורגם
      if (p.children != null && p.dir !== "auto" && !["bdi", "code", "textarea", "pre"].includes(v.type)) {
        const o = p.children;
        p.children = kids(o);
        if (/^(h[1-3]|button|a|option|th|label)$/.test(v.type) || p.class === "nt") p.children = big(o, p.children);
      }
    }
    old?.(v);
  };
}
