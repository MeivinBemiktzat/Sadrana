import { useEffect, useRef, useState } from "preact/hooks";
import { en, lang, setSystem, tr } from "./i18n.js";

/* באנדרואיד הבקשות עוברות ישירות לליבה, בלי שרת ובלי פורט פתוח */
const native = window.SadranaNative, wait = new Map();
let seq = 0;
window.sadranaReply = (id, s) => { wait.get(id)?.(JSON.parse(s)); wait.delete(id); };
const send = (cmd, body) => new Promise((res) => { wait.set(++seq, res); native.post(seq, cmd, JSON.stringify(body)); });

export async function api(cmd, body = {}) {
  let r;
  try {
    r = native ? await send(cmd, body) : await (await fetch("/api/" + cmd, { method: "POST", body: JSON.stringify(body) })).json();
  } catch {
    throw new Error("אין תקשורת עם רכיב הרקע של סדרנא");
  }
  if (r.error) throw new Error(r.error);
  return r.ok;
}

/* ---------- מצב כללי ואירועים ---------- */
export const store = { boot: null, index: {}, progress: {}, stages: {}, parts: {}, toasts: [] };
const subs = new Set();
const bus = {};
let queued = false;
export function touch() {
  if (queued) return;
  queued = true;
  requestAnimationFrame(() => { queued = false; subs.forEach((f) => f()); });
}
export function useStore() {
  const [, set] = useState(0);
  useEffect(() => { const f = () => set((x) => x + 1); subs.add(f); return () => subs.delete(f); }, []);
  return store;
}
export function on(type, f) {
  (bus[type] ??= new Set()).add(f);
  return () => bus[type].delete(f);
}
/* מראה: ערכת צבעים, צבע מוביל ושפה. נשמרים גם מקומית כדי שהחלון ייפתח נכון מיד */
export function look(x = {}) {
  const e = document.documentElement;
  const dark = x.theme === "dark" || (x.theme === "system" && matchMedia("(prefers-color-scheme: dark)").matches);
  e.dataset.theme = dark ? "dark" : "light";
  e.dataset.accent = x.accent || "teal";
  localStorage.look = JSON.stringify({ theme: x.theme, accent: x.accent });
  if ((x.lang || "he") !== lang) { localStorage.lang = x.lang || "he"; location.reload(); }
}
try { look({ ...JSON.parse(localStorage.look || "{}"), lang }); } catch { look({ lang }); }
matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => store.boot && look(store.boot.settings));
export async function reboot() {
  store.boot = await api("boot");
  setSystem({ os: store.boot.os, name: store.boot.os_name, local: store.boot.local?.on });
  look(store.boot.settings);
  if (!store.boot.locked) store.index = store.boot.index;
  touch();
}

let tid = 0;
export function toast(text, kind = "ok", action) {
  const t = { id: ++tid, text, kind, action };
  store.toasts = [...store.toasts.filter((x) => x.text !== text), t].slice(-4);
  touch();
  setTimeout(() => dismiss(t.id), action ? 9000 : kind === "bad" ? 7000 : 4000);
}
export function dismiss(id) { store.toasts = store.toasts.filter((x) => x.id !== id); touch(); }
export const fail = (e) => toast(e.message || String(e), "bad");
export const copyText = (t) => (navigator.clipboard?.writeText(t) || Promise.reject()).catch(() => {
  const a = document.createElement("textarea");
  a.value = t; a.style.position = "fixed"; a.style.opacity = "0"; document.body.appendChild(a); a.select();
  const ok = document.execCommand("copy"); a.remove();
  if (!ok) throw new Error("copy");
});
export const isPhone = () => store.boot?.os === "android";
export const revealText = () => ({ windows: "הצגה בסייר Windows", mac: "הצגה ב-Finder", linux: "הצגה במנהל הקבצים", android: "הצגה באפליקציית הקבצים" })[store.boot.os];
export const run = (cmd, body, okText) => api(cmd, body).then((r) => { if (okText) toast(okText); return r; }, (e) => { fail(e); return null; });

/** עבודת רקע: ממתין לסיומה ומחזיר את התוצאה. */
export async function job(cmd, body, name = cmd) {
  let off;
  const p = new Promise((res, rej) => { off = on("job", (d) => d.name === name && (d.error ? rej(new Error(d.error)) : res(d.result))); });
  waiting.add(name);
  try { await api(cmd, body); return await p; } finally { off(); setTimeout(() => waiting.delete(name), 50); p.catch(() => {}); }
}
const waiting = new Set();
const JOBS = { dups: "איתור הכפילויות", images: "ניתוח התמונות", knowledge: "בניית מפת הידע", models: "עדכון רשימת המודלים", sensitive: "איתור מידע רגיש", update_check: "בדיקת עדכונים" };
export async function pump() {
  let since = 0;
  for (;;) {
    try {
      const r = await api("poll", { since });
      const first = since === 0;
      since = r.last;
      for (const e of r.events) {
        const d = e.data || {};
        if (e.type === "index") { store.index = d; touch(); }
        if (e.type === "progress") { if (d.done >= d.total) delete store.progress[d.name]; else store.progress[d.name] = d; touch(); }
        if (e.type === "chat_stage") { store.stages[d.conv] = d.text; store.parts[d.conv] = d.part || ""; touch(); }
        if (e.type === "chat_done") { delete store.stages[d.conv]; delete store.parts[d.conv]; touch(); }
        if (!first) {
          if (e.type === "error") toast(d.text, "bad");
          if (e.type === "notice") toast(d.title ? `${d.title}: ${d.text}` : d.text, "info");
          if (e.type === "job") { delete store.progress[d.name]; if (d.error && !waiting.has(d.name)) toast(`${JOBS[d.name] || "הפעולה נכשלה"}: ${d.error}`, "bad"); touch(); }
        }
        if (["roots", "settings", "plans", "models", "lock", "saved", "update"].includes(e.type)) reboot().catch(() => {});
        if (!first || !["navigate", "do", "drag", "apply", "job"].includes(e.type)) bus[e.type]?.forEach((f) => f(d));
      }
    } catch { await new Promise((r) => setTimeout(r, 1500)); }
  }
}

/** טוען נתונים ומרענן אותם באירועים מהרקע. */
export function useData(cmd, body, events = [], deps = []) {
  const [s, set] = useState({ data: null, error: null, loading: true });
  const n = useRef(0), last = useRef("");
  const load = () => {
    if (!cmd) return Promise.resolve();
    const k = ++n.current;
    return api(cmd, body).then((data) => {
      if (k !== n.current) return;
      const j = JSON.stringify(data);
      if (j !== last.current) { last.current = j; set({ data, error: null, loading: false }); } else set((x) => (x.loading || x.error ? { ...x, loading: false, error: null } : x));
    }, (e) => k === n.current && set((x) => ({ ...x, error: e.message, loading: false })));
  };
  useEffect(() => { last.current = ""; set((x) => ({ ...x, loading: true })); load(); return () => { n.current++; }; }, [cmd, JSON.stringify(body), ...deps]);
  useEffect(() => {
    let t = 0;
    const off = events.map((e) => on(e, () => { clearTimeout(t); t = setTimeout(load, 350); }));
    return () => { clearTimeout(t); off.forEach((f) => f()); };
  }, [cmd, JSON.stringify(body)]);
  return { ...s, reload: load };
}

/* ---------- ניווט ---------- */
export function route() {
  const [p, q = ""] = location.hash.replace(/^#\/?/, "").split("?");
  return { page: p || "home", q: Object.fromEntries(new URLSearchParams(q)) };
}
export const link = (page, q = {}) => {
  const s = new URLSearchParams(Object.entries(q).filter(([, v]) => v != null && v !== "")).toString();
  return "#/" + page + (s ? "?" + s : "");
};
export const go = (page, q) => { location.hash = link(page, q); };
export const ask = (text, context) => api("chat_send", { text, context }).then((r) => go("chat", { id: r.conv }), fail);

/* ---------- עיצוב ערכים ---------- */
const nf = new Intl.NumberFormat(en ? "en-US" : "he-IL");
export const num = (n) => nf.format(n || 0);
// בידוד כיוון הטקסט; רכיבי דפדפן ישנים הופכים את האותיות בתוך תווי הבידוד החדשים
export const [LRI, PDI] = CSS.supports("inset", "0") ? ["\u2066", "\u2069"] : ["\u202a", "\u202c"];
export function size(b) {
  b = b || 0;
  const u = ["B", "KB", "MB", "GB", "TB"];
  let i = 0;
  while (b >= 1024 && i < 4) { b /= 1024; i++; }
  return `${LRI}${b >= 100 || i === 0 ? Math.round(b) : b.toFixed(1).replace(/\.0$/, "")} ${u[i]}${PDI}`;
}
const D = (o) => new Intl.DateTimeFormat(en ? "en-GB" : "he-IL", o);
const f1 = D({ day: "numeric", month: "short", year: "numeric" }), f2 = D({ hour: "2-digit", minute: "2-digit" }), f3 = D({ day: "numeric", month: "short" }), f4 = D({ weekday: "long" });
export const date = (t) => (t ? f1.format(t * 1000) : "");
export const dateTime = (t) => (t ? `${f1.format(t * 1000)}, ${f2.format(t * 1000)}` : "");
export const dayShort = (d) => f3.format(new Date(d + "T12:00"));
export function ago(t) {
  if (!t) return "";
  const s = Date.now() / 1000 - t, d = new Date(t * 1000), n = new Date();
  const days = Math.round((new Date(n.getFullYear(), n.getMonth(), n.getDate()) - new Date(d.getFullYear(), d.getMonth(), d.getDate())) / 864e5);
  if (s >= 0 && s < 60) return "עכשיו";
  if (s >= 0 && s < 3600) { const m = Math.floor(s / 60); return m === 1 ? "לפני דקה" : `לפני ${m} דקות`; }
  if (days === 0) return `היום, ${f2.format(d)}`;
  if (days === 1) return `אתמול, ${f2.format(d)}`;
  if (days === -1) return `מחר, ${f2.format(d)}`;
  if (days > 1 && days < 7) return `לפני ${days === 2 ? "יומיים" : days + " ימים"}`;
  if (days < 0 && days > -7) return `${f4.format(d)}, ${f2.format(d)}`;
  return date(t);
}
export const count = (n, one, many) => (n === 1 ? one : `${num(n)} ${many}`);
export const sep = () => store.boot?.sep || "\\";
export const base = (p) => { const a = (p || "").replace(/[\\/]+$/, "").split(/[\\/]/); return a[a.length - 1] || p; };
export const parent = (p) => (p || "").replace(/[\\/]+$/, "").replace(/[\\/][^\\/]*$/, "") || p;
export const hex = (s) => [...new TextEncoder().encode(s)].map((b) => b.toString(16).padStart(2, "0")).join("");
export const thumb = (f, side = 240) => `/thumb/${hex(f.path)}/${side}?${f.mtime || 0}`;
export const hasThumb = (f) => /^(jpe?g|png|gif|webp|bmp)$/.test(f.ext || "") || (f.kind === "audio" && f.meta?.cover);

/* צבע שייך לסוג הקובץ ואינו משתנה לפי דירוג. מעבר לשמונה סוגים: "אחר". */
/* הגוונים עצמם, לבהיר ולכהה, מוגדרים ב-style.css */
export const PAL = [0, 1, 2, 3, 4, 5, 6, 7].map((i) => `var(--c${i})`);
export const OTHER = "var(--c8)";
export const KIND = {
  document: ["file-text", 0], image: ["image", 1], video: ["film-strip", 2], audio: ["music-notes", 3], archive: ["file-zip", 4],
  code: ["file-code", 5], spreadsheet: ["table", 6], presentation: ["presentation-chart", 7],
  ebook: ["book-open", -1], design: ["pen-nib", -1], app: ["app-window", -1], font: ["text-aa", -1], other: ["file", -1],
};
export const KIND_ONE = { document: "מסמך", image: "תמונה", video: "סרטון", audio: "שמע", archive: "ארכיון", code: "קוד", spreadsheet: "גיליון", presentation: "מצגת", ebook: "ספר", design: "עיצוב", app: "תוכנה", font: "גופן", other: "קובץ" };
export const kindColor = (k) => PAL[KIND[k]?.[1]] || OTHER;
export const kindHe = (k) => tr(store.boot?.kinds?.find((x) => x.id === k)?.label || "אחר");
export const projColor = (c) => PAL[(c || 0) % 8];

export const OPS = {
  move: ["העברה", "arrow-bend-up-left"], copy: ["העתקה", "copy"], rename: ["שינוי שם", "pencil-simple"], trash: ["לסל השחזור", "trash"], mkdir: ["תיקייה חדשה", "folder-plus"],
  write: ["יצירת קובץ", "file-plus"], zip: ["כיווץ", "file-zip"], unzip: ["חילוץ", "package"], backup: ["גיבוי", "hard-drives"], tag: ["תיוג", "tag"], assign: ["שיוך לפרויקט", "folder-user"],
  append: ["הוספת שורות לטבלה", "rows-plus-bottom"], pdf: ["כלי PDF", "file-pdf"], convert: ["המרת תמונה", "image-square"], restore: ["שחזור מגיבוי", "clock-counter-clockwise"],
  create_project: ["פרויקט חדש", "kanban"], create_automation: ["אוטומציה חדשה", "lightning"], create_tool: ["כלי חדש", "wrench"],
};
export const ORIGIN = { chat: "שיחה", automation: "אוטומציה", tool: "כלי אישי", manual: "ידני" };
export const RUN = { ok: ["הושלמה", "good"], failed: ["נכשלה", "bad"], partial: ["הושלמה חלקית", "warn"], waiting: ["ממתינה לאישור", "info"], rejected: ["נדחתה", "mute"] };
export const PDF = { merge: "איחוד", split: "פיצול לעמודים", extract: "עמודים נבחרים", remove: "הסרת עמודים", rotate: "סיבוב", compress: "הקטנת נפח", images: "PDF מתמונות" };
export const CHANGE = { new: ["נוסף", "plus-circle"], modified: ["שונה", "pencil-simple"], removed: ["הוסר", "minus-circle"], moved: ["הועבר", "arrow-bend-up-left"] };
export const nFiles = (n) => count(n || 0, "קובץ אחד", "קבצים");
