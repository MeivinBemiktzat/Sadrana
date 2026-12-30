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
/* התאמת הניסוח למערכת: "Windows" ו"מחשב" נכתבים בקוד, ומוחלפים בשם המערכת והמכשיר */
let sys = { os: "windows", name: "Windows", local: false };
const done = new Map();
export function setSystem(x) {
  if (x.os === sys.os && x.local === sys.local) return;
  sys = x; done.clear();
}
export function fit(s) {
  const phone = sys.os === "android", ai = sys.local && !location.hash.startsWith("#/settings");
  if (typeof s !== "string" || (sys.os === "windows" && !ai)) return s;
  const k = ai ? "l" + s : s;
  let v = done.get(k);
  if (v == null) {
    v = sys.os === "windows" ? s : s.replace(/Windows(?! 1[01])/g, sys.name);
    if (phone) v = v.replace(/(^|[^\u05d0-\u05ea])([ובלהמכש]{0,3})מחשב(?![\u05d0-\u05ea])/g, "$1$2מכשיר").replace(/\bcomputer\b/g, "device").replace(/\bComputer\b/g, "Device");
    if (ai && !/לעבור ל-Gemini|דרך Gemini|switch to Gemini|via Gemini/.test(v)) v = en ? v.replace(/Gemini/g, "the local model") : v.replace(/([לבמ])-Gemini/g, (_, c) => ({ ל: "למודל המקומי", ב: "במודל המקומי", מ: "מהמודל המקומי" })[c]).replace(/Gemini/g, "המודל המקומי");
    if (done.size > 5000) done.clear();
    done.set(k, v);
  }
  return v;
}
if (en) document.title = "Sadrana";
{
  const say = (s) => fit(tr(s));
  const kids = (c) => (typeof c === "string" ? say(c) : Array.isArray(c) ? c.map(kids) : c);
  const old = options.vnode;
  const cap = (o, n) => (typeof n === "string" && n !== o ? n.replace(/^[a-z]/, (c) => c.toUpperCase()) : n);
  // כותרות וכפתורים מתחילים באות גדולה
  const big = (o, n) => { if (!Array.isArray(o)) return cap(o, n); const i = n.findIndex((x) => typeof x === "string"); if (i >= 0) n[i] = cap(o[i], n[i]); return n; };
  options.vnode = (v) => {
    const p = v.props;
    if (v.type === Fragment && p) p.children = kids(p.children);
    if (typeof v.type === "string" && p) {
      for (const k of ["title", "aria-label", "placeholder", "alt"]) if (p[k]) p[k] = say(p[k]);
      // תוכן של המשתמש (שמות קבצים, הודעות) מסומן ב-dir=auto ואינו מתורגם
      if (p.children != null && p.dir !== "auto" && !["bdi", "code", "textarea", "pre"].includes(v.type)) {
        const o = p.children;
        p.children = kids(o);
        if (en && /^(h[1-3]|button|a|option|th|label)$/.test(v.type) || p.class === "nt") p.children = big(o, p.children);
      }
    }
    old?.(v);
  };
}
