import "./style.css";
import { render } from "preact";
import { useEffect, useRef, useState } from "preact/hooks";
import { api, ask, count, go, link, num, nFiles, pump, reboot, route, run, store, touch, useStore } from "./lib.js";
import { Btn, dialog, Dialogs, FileIcon, I, Load, Modal, Path, Pill, showFile, Toasts } from "./ui.jsx";
import { parent } from "./lib.js";
import Home from "./pages/home.jsx";
import Chat from "./pages/chat.jsx";
import Files from "./pages/files.jsx";
import Projects from "./pages/projects.jsx";
import Automations from "./pages/automations.jsx";
import Tools from "./pages/tools.jsx";
import Knowledge from "./pages/knowledge.jsx";
import Reports from "./pages/reports.jsx";
import History from "./pages/history.jsx";
import Settings from "./pages/settings.jsx";
import Onboarding from "./pages/onboarding.jsx";
import { Lock, Quick, Tour, updateDialog, useIdleLock, useShellEvents } from "./shell.jsx";

const NAV = [
  { id: "home", t: "בית", icon: "house", C: Home }, { id: "chat", t: "שיחה", icon: "chats", C: Chat }, { id: "files", t: "קבצים", icon: "folders", C: Files },
  { id: "projects", t: "פרויקטים", icon: "kanban", C: Projects }, { id: "automations", t: "אוטומציות", icon: "lightning", C: Automations }, { id: "tools", t: "כלים", icon: "wrench", C: Tools },
  { id: "knowledge", t: "ידע", icon: "graph", C: Knowledge }, { id: "reports", t: "דוחות", icon: "chart-bar", C: Reports }, { id: "history", t: "היסטוריה ושחזור", icon: "clock-counter-clockwise", C: History },
  { id: "settings", t: "הגדרות", icon: "gear-six", C: Settings },
];

function Search() {
  const [t, setT] = useState("");
  const [r, setR] = useState(null);
  const [open, setOpen] = useState(false);
  const [i, setI] = useState(-1);
  const box = useRef(), inp = useRef(), n = useRef(0);
  useEffect(() => {
    const k = (e) => { if ((e.ctrlKey || e.metaKey) && e.code === "KeyK") { e.preventDefault(); inp.current.focus(); inp.current.select(); } };
    const c = (e) => !box.current.contains(e.target) && setOpen(false);
    addEventListener("keydown", k); addEventListener("mousedown", c);
    return () => { removeEventListener("keydown", k); removeEventListener("mousedown", c); };
  }, []);
  useEffect(() => {
    const id = ++n.current;
    if (!t.trim()) { setR(null); return; }
    const h = setTimeout(() => api("search", { text: t, natural: true, limit: 7 }).then((x) => id === n.current && setR(x), () => {}), 160);
    return () => clearTimeout(h);
  }, [t]);
  const close = () => { setOpen(false); inp.current.blur(); };
  const all = () => { go("files", { tab: "search", q: t }); close(); };
  const chat = () => { ask(t); setT(""); close(); };
  const items = r?.items || [];
  const key = (e) => {
    const m = items.length + 2;
    if (e.key === "ArrowDown") { e.preventDefault(); setI((i + 1) % m); }
    if (e.key === "ArrowUp") { e.preventDefault(); setI((i - 1 + m) % m); }
    if (e.key === "Escape") close();
    if (e.key === "Enter" && t.trim()) { if (i >= 0 && i < items.length) { showFile(items[i]); close(); } else if (i === items.length + 1) chat(); else all(); }
  };
  return (
    <div class="search" ref={box}>
      <I n="magnifying-glass" /><input ref={inp} value={t} placeholder="חיפוש קבצים, תוכן ונושאים, או שאלה לסדרנא" aria-label="חיפוש מרכזי" onFocus={() => setOpen(true)} onInput={(e) => { setT(e.currentTarget.value); setOpen(true); setI(-1); }} onKeyDown={key} />
      {t ? <button type="button" class="x" aria-label="ניקוי" onClick={() => { setT(""); inp.current.focus(); }}><I n="x" s={16} /></button> : <kbd dir="ltr">{store.boot?.os === "mac" ? "Cmd K" : "Ctrl K"}</kbd>}
      {open && t.trim() && (
        <div class="drop">
          {r?.understood?.length > 0 && <div class="under">{r.understood.map((u) => <span key={u}>{u}</span>)}</div>}
          {r?.corrected && <div class="under">מוצגות תוצאות עבור <b>{r.corrected}</b></div>}
          {items.map((f, k) => <button type="button" key={f.path} class={k === i ? "on" : ""} onClick={() => { showFile(f); close(); }}><FileIcon f={f} s={34} /><span class="grow"><b dir="auto">{f.name}</b><Path p={parent(f.path)} /></span></button>)}
          {r && !items.length && <p class="muted pad">לא נמצאו קבצים מתאימים</p>}
          <hr />
          <button type="button" class={i === items.length ? "on" : ""} onClick={all}><I n="list-magnifying-glass" /><span class="grow">{r?.total ? `כל התוצאות (${num(r.total)})` : "חיפוש מלא"}</span></button>
          <button type="button" class={i === items.length + 1 ? "on" : ""} onClick={chat}><I n="chats" /><span class="grow">שאלת סדרנא: <bdi>{t}</bdi></span></button>
        </div>
      )}
    </div>
  );
}

const PH = { dups: "איתור כפילויות", images: "ניתוח תמונות", knowledge: "בניית מפת ידע", ops: "ביצוע פעולות", sensitive: "איתור מידע רגיש", read_text: "קריאת טקסט", table: "חילוץ נתונים", update: "הורדת העדכון", make: "הכנת קובץ" };
function Status() {
  const s = useStore(), x = s.index || {};
  const p = Object.values(s.progress)[0];
  if (p) return <div class="stat"><span><I n="circle-notch" c="spin" s={16} />{PH[p.name] || "עבודה"}</span><div class="bar"><i style={{ width: `${(p.done / Math.max(p.total, 1)) * 100}%` }} /></div></div>;
  if (x.running) return (
    <div class="stat"><span><I n="circle-notch" c="spin" s={16} />{x.phase === "scan" ? `סריקה: ${nFiles(x.found)}` : `קריאת תוכן: ${num(x.done)} מתוך ${num(x.total)}`}</span>
      {x.phase === "content" && <div class="bar"><i style={{ width: `${(x.done / Math.max(x.total, 1)) * 100}%` }} /></div>}
      <button type="button" class="linkbtn" onClick={() => run("pause_index", { on: true }, "האינדוקס הושהה")}>השהיה</button></div>
  );
  if (x.phase === "paused") return <div class="stat"><span><I n="pause" s={16} />האינדוקס מושהה</span><button type="button" class="linkbtn" onClick={() => run("pause_index", { on: false })}>המשך</button></div>;
  return <div class="stat"><span><I n="check-circle" s={16} />האינדקס מעודכן</span></div>;
}

/* במסך צר מוצגים ארבעת המסכים העיקריים, והשאר תחת "עוד" */
const PHONE = ["home", "chat", "files", "automations"];
const moreMenu = () => dialog(({ close }) => <Modal title="עוד" close={() => close()}><div class="morelist">{NAV.filter((n) => !PHONE.includes(n.id)).map((n) => <a key={n.id} href={link(n.id)} onClick={() => close()}><I n={n.icon} s={24} />{n.t}{n.id === "history" && store.boot.pending > 0 && <Pill tone="info">{num(store.boot.pending)}</Pill>}</a>)}</div><Status /></Modal>);
/* כפתור החזרה באנדרואיד: סוגר תפריט או חלון, ואז חוזר במסכים */
window.sadranaBack = () => {
  const open = document.querySelector(".menu,.modal,.tour,.chat aside.show");
  if (!open) return false;
  if (open.matches("aside")) document.querySelector(".listbtn")?.click();
  else (document.activeElement || document.body).dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
  return true;
};

function App() {
  const s = useStore();
  const [r, setR] = useState(route());
  const main = useRef();
  const drop = useShellEvents();
  useIdleLock();
  useEffect(() => { const f = () => { setR(route()); }; addEventListener("hashchange", f); return () => removeEventListener("hashchange", f); }, []);
  useEffect(() => { if (main.current) main.current.scrollTop = 0; }, [r.page, r.q.id, r.q.tab]);
  if (!s.boot) return s.fatal ? <div class="splash"><I n="warning-circle" s={40} /><p>{s.fatal}</p><Btn onClick={start}>ניסיון נוסף</Btn></div> : <div class="splash"><img src="/logo.png" width="72" height="72" alt="" /><Load /></div>;
  if (s.boot.locked) return <><Lock /><Toasts /></>;
  if (s.boot.settings.onboarded !== true) return <><Onboarding /><Dialogs /><Toasts /></>;
  const cur = NAV.find((n) => n.id === r.page) || NAV[0];
  return (
    <div class="shell">
      <nav aria-label="ניווט ראשי">
        <a class="brand" href="#/home"><img src="/logo.png" width="34" height="34" alt="" /><span>סדרנא</span></a>
        <div class="links">{NAV.map((n) => (
          <a key={n.id} href={link(n.id)} aria-current={cur === n ? "page" : undefined} title={n.t} class={"nv" + (n.id === "settings" ? " last" : "") + (PHONE.includes(n.id) ? " main" : "")}><I n={cur === n ? n.icon + "-fill" : n.icon} s={22} /><span class="nt">{n.t}</span>
            {n.id === "history" && s.boot.pending > 0 && <b title="ממתינות לאישור">{num(s.boot.pending)}</b>}</a>
        ))}
          <button type="button" class="nv more" aria-current={PHONE.includes(cur.id) ? undefined : "page"} onClick={moreMenu}><I n="dots-three-outline" s={22} /><span class="nt">עוד</span>{s.boot.pending > 0 && <b>{num(s.boot.pending)}</b>}</button></div>
        <Status />
      </nav>
      <div class="col">
        <div class="top"><Search />
          {s.boot.update?.available && <button type="button" class="chip info" onClick={updateDialog}><I n="download-simple" s={16} />גרסה {s.boot.update.available.version} זמינה</button>}
          {s.boot.settings.automations_paused === true && <button type="button" class="chip warn" onClick={() => run("setting", { key: "automations_paused", value: false }, "האוטומציות פעילות")}><I n="pause" s={16} />האוטומציות מושהות</button>}
          {s.boot.local.on ? <a class={"chip " + (s.boot.ai_ready ? "good" : "warn")} href={link("settings", { tab: "ai" })} title="המודל הפעיל"><I n={s.boot.ai_ready ? "cpu" : "warning"} s={16} /><bdi>{s.boot.ai_ready ? s.boot.local.model.name : "המודל המקומי אינו זמין"}</bdi></a> : !s.boot.has_key ? <a class="chip" href={link("settings", { tab: "ai" })}><I n="plugs" s={16} />חיבור Gemini</a> : !s.boot.ai_ready ? <a class="chip warn" href={link("settings", { tab: "ai" })}><I n="warning" s={16} />Gemini אינו זמין</a> : <a class="chip good" href={link("settings", { tab: "ai" })} title="המודל הפעיל"><I n="plugs-connected" s={16} /><bdi>{s.boot.models.models.find((m) => m.id === s.boot.models.selected)?.name || "Gemini"}</bdi></a>}
          {s.boot.has_lock && <Btn icon="lock" kind="ghost" title="נעילת סדרנא" onClick={() => api("lock_now")} />}
        </div>
        <main ref={main} class={"p-" + cur.id}><cur.C key={cur.id} q={r.q} /></main>
      </div>
      <Dialogs /><Toasts /><Tour />{drop}
    </div>
  );
}
/* שמות האייקונים המלאים של הסרגל, לחילוץ בזמן הבנייה */
export const NAV_FILL = ["house-fill", "chats-fill", "folders-fill", "kanban-fill", "lightning-fill", "wrench-fill", "graph-fill", "chart-bar-fill", "clock-counter-clockwise-fill", "gear-six-fill"];

function start() {
  store.fatal = null; touch();
  reboot().then(() => { if (!store.pumping) { store.pumping = true; pump(); } }, (e) => { store.fatal = e.message; touch(); });
}
start();
// קובץ שנגרר לחלון לא יחליף את הממשק
["dragover", "drop"].forEach((t) => addEventListener(t, (e) => !e.defaultPrevented && e.preventDefault()));
addEventListener("contextmenu", (e) => !e.target.closest("input,textarea,.sel") && !getSelection().toString() && e.preventDefault());
const quick = location.pathname === "/quick";
document.body.classList.toggle("q", quick);
render(quick ? <Quick /> : <App />, document.getElementById("app"));
