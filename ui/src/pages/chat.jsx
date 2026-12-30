import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { ago, api, copyText, count, fail, go, link, nFiles, num, on, run, size, store, toast, useData, useStore } from "../lib.js";
import { Btn, confirm, Empty, FileLine, I, Md, Menu, Path, PlanCard, prompt, RunBody, Pill, undo, dialog, Modal } from "../ui.jsx";
import { Shelf } from "../charts.jsx";
import { ATT, Chips, SavedPrompts, Voice } from "../shell.jsx";
import { base } from "../lib.js";
import { Table } from "../ui.jsx";

const SET = { theme: ["ערכת הצבעים", { light: "בהירה", dark: "כהה", system: "לפי Windows" }], accent: ["הצבע המוביל", { teal: "טורקיז", blue: "כחול", green: "ירוק", purple: "סגול", orange: "כתום", graphite: "אפור" }], font_size: ["גודל הטקסט", { small: "קטן", normal: "רגיל", large: "גדול", huge: "גדול מאוד" }], lang: ["השפה", { he: "עברית", en: "English" }], notifications: ["התראות Windows"], keep_tray: ["פעולה ברקע"], automations_paused: ["השהיית האוטומציות"], update_check: ["בדיקת עדכונים"] };
function SettingCard({ c }) {
  const s = useStore(), [n, v] = SET[c.key] || [c.key], cur = s.boot.settings[c.key];
  const t = v?.[c.new] || (c.new === true ? "פועל" : c.new === false ? "כבוי" : String(c.new));
  return <div class="card row"><I n="sliders-horizontal" s={24} /><div class="grow"><h3>{n}</h3><p class="muted">{t}</p></div>{cur === c.new && <Btn icon="arrow-counter-clockwise" onClick={() => run("setting", { key: c.key, value: c.old })}>החזרה למצב הקודם</Btn>}</div>;
}

const IDEAS = [
  ["folders", "סידור", "עבור על תיקיית ההורדות וארגן אותה לפי נושאים. הצג לי מה ישתנה"],
  ["copy", "פינוי מקום", "אילו קבצים כפולים או מיותרים תופסים הכי הרבה מקום?"],
  ["lightning", "אוטומציה", "צור אוטומציה: כל קובץ PDF חדש בהורדות שהוא חשבונית, העבר לתיקייה חשבוניות לפי שנה"],
  ["kanban", "פרויקט", "מה מצב הפרויקט הפעיל ביותר שלי, ומה חסר בו?"],
  ["wrench", "כלי", "בנה לי כלי שמשווה בין שתי תיקיות ומחזיר דוח הבדלים"],
  ["magnifying-glass", "איתור", "מצא את המסמך האחרון שעבדתי עליו בנושא תקציב"],
];

function Card({ c }) {
  if (c.type === "plan") return <PlanCard id={c.id} />;
  if (c.type === "run") return <div class="card"><RunBody id={c.id} /></div>;
  if (c.type === "files") return <FilesCard c={c} />;
  if (c.type === "memory") return <div class="note"><I n="brain" /><span>נשמר בזיכרון: {c.text}</span></div>;
  if (c.type === "undo") return <UndoCard id={c.batch} />;
  if (c.type === "dups") return <div class="card"><h3>כפילויות</h3><p class="muted">{count(c.totals.files, "עותק מיותר אחד", "עותקים מיותרים")}, {size(c.totals.bytes)}</p>{c.groups.slice(0, 4).map((g, i) => <div key={i}><FileLine f={g.files.find((f) => f.keep) || g.files[0]} right={`${g.count} עותקים, ${size(g.waste)} מיותרים`} /></div>)}<div class="row"><Btn icon="copy" onClick={() => go("files", { tab: "dups" })}>סקירה וטיפול</Btn></div></div>;
  if (c.type === "compare") return <div class="card"><h3>השוואת תיקיות</h3><Path p={c.a} /><Path p={c.b} /><div class="facts mini"><span><b>{num(c.counts[0])}</b>רק בראשונה</span><span><b>{num(c.counts[1])}</b>רק בשנייה</span><span><b>{num(c.counts[2])}</b>שונים</span><span><b>{num(c.counts[3])}</b>זהים</span></div><div class="row"><Btn icon="columns" onClick={() => go("files", { tab: "compare", a: c.a, b: c.b })}>פירוט ההבדלים</Btn></div></div>;
  if (c.type === "folder") return <div class="card"><h3><Path p={c.path} /></h3><p class="muted">{nFiles(c.data.totals?.files)}, {size(c.data.totals?.bytes)}</p>{c.data.kinds?.length > 0 && <Shelf kinds={c.data.kinds} />}<div class="row"><Btn icon="folder-open" onClick={() => go("files", { path: c.path })}>פתיחה בסייר</Btn></div></div>;
  if (c.type === "screen") return <div class="note"><I n="app-window" /><span class="grow">{c.label}</span><Btn onClick={() => { location.hash = c.hash; }}>פתיחה</Btn></div>;
  if (c.type === "setting") return <SettingCard c={c} />;
  if (c.type === "task") return <div class="card row"><I n="check-square" s={24} /><div class="grow"><h3 dir="auto">{c.title}</h3>{c.due && <p class="muted">{ago(c.due)}</p>}</div><Btn icon="x" onClick={() => run("task_delete", { id: c.id }, "המשימה בוטלה")}>ביטול</Btn></div>;
  if (c.type === "table") return <div class="card"><h3 dir="auto">{c.table.title}</h3><Table cols={c.table.columns} rows={c.table.rows} /></div>;
  return null;
}
function UndoCard({ id }) {
  const q = useData("batch", { id }, ["ops"]);
  const n = q.data?.filter((o) => o.status === "done").length;
  return <div class="card row"><I n="arrow-counter-clockwise" s={24} /><div class="grow"><h3>ביטול פעולה קודמת</h3><p class="muted">{q.data ? (n ? `${count(n, "פעולה אחת", "פעולות")} ישוחזרו למצב הקודם` : "הפעולות כבר בוטלו") : ""}</p></div>{n > 0 && <Btn kind="pri" onClick={() => undo(id)}>ביטול ושחזור</Btn>}</div>;
}
function FilesCard({ c }) {
  const [n, set] = useState(6);
  return <div class="card"><h3>{c.title} <span class="muted">{num(c.total)}</span></h3>{c.items.slice(0, n).map((f) => <FileLine key={f.path} f={f} right={size(f.size)} />)}{c.items.length > n && <Btn kind="ghost" icon="caret-down" onClick={() => set(60)}>עוד {num(c.items.length - n)}</Btn>}</div>;
}

function Msg({ m }) {
  const d = m.data || {};
  if (m.role === "user") return <div class="msg me"><div dir="auto">{m.text}</div>{d.context && <small><I n="paperclip" s={14} />{d.context.startsWith(ATT) ? <bdi>{d.context.slice(ATT.length).split(" ; ").map(base).join(", ")}</bdi> : d.context}</small>}</div>;
  return (
    <div class={"msg" + (d.error ? " err" : "")}>
      {d.trace?.length > 0 && <details class="trace"><summary><I n="list-checks" s={16} />{d.trace.length === 1 ? "בוצע צעד אחד" : `בוצעו ${d.trace.length} צעדים`}</summary><ol>{d.trace.map((t, i) => <li key={i} class={t.ok ? "" : "bad"}>{t.label}{t.detail && <bdi>{t.detail}</bdi>}{t.error && <em>{t.error}</em>}</li>)}</ol></details>}
      {d.note && <div class="note"><I n="warning" /><span>{d.note} התשובה הופקה מקומית.</span></div>}
      {d.error ? <div class="note bad"><I n="warning-circle" /><span>{m.text}</span></div> : <Md t={m.text} />}
      {d.cards?.map((c, i) => <Card key={i} c={c} />)}
      {d.local && !d.note && <small class="muted">מענה מקומי, ללא Gemini</small>}
      {!d.error && m.text.length > 80 && <button type="button" class="linkbtn copy" onClick={() => copyText(m.text).then(() => toast("הועתק"), () => toast("ההעתקה נכשלה", "bad"))}><I n="copy" s={14} />העתקה</button>}
    </div>
  );
}

const drafts = {};
export default function Chat({ q }) {
  const s = useStore();
  const id = q.id ? +q.id : null;
  const chats = useData("chats", {}, ["chat", "chat_done"]);
  const [c, setC] = useState(null);
  const [t, setT] = useState(drafts[id] || q.text || "");
  const [list, setList] = useState(false);
  const end = useRef(), box = useRef();
  const load = () => id && api("chat", { id }).then((r) => setC({ id, ...r }), fail);
  useEffect(() => {
    setC(null); setT(drafts[id] || q.text || ""); load(); setList(false);
    const f = [on("chat", (d) => d.conv === id && load()), on("chat_done", (d) => d.conv === id && load())];
    return () => f.forEach((x) => x());
  }, [id]);
  useEffect(() => { if (q.text) setT(q.text); }, [q.text]);
  useLayoutEffect(() => { end.current?.scrollIntoView({ block: "end" }); }, [c?.messages?.length, c?.busy]);
  useEffect(() => { const e = box.current; if (e) { e.style.height = "auto"; e.style.height = Math.min(e.scrollHeight, 180) + "px"; } drafts[id] = t; }, [t]);
  const busy = c?.id === id && c?.busy;
  const send = (x = t) => {
    if (!x.trim() || busy) return;
    const context = [store.attach.length && ATT + store.attach.join(" ; "), q.ctx].filter(Boolean).join(" ; ") || undefined;
    return api("chat_send", { id: id || undefined, text: x.trim(), context }).then((r) => { drafts[id] = ""; setT(""); store.attach = []; if (r.conv !== id) go("chat", { id: r.conv }); else load(); }, fail);
  };
  const add = (x, all) => { setT((o) => (all || !o.trim() ? x : o.trimEnd() + " " + x)); box.current?.focus(); };
  const del = async (x) => { if (await confirm("מחיקת שיחה", `השיחה "${x.title}" תימחק. פעולות שבוצעו במהלכה יישארו בהיסטוריה.`, "מחיקה", true)) { await run("chat_delete", { id: x.id }); chats.reload(); if (x.id === id) go("chat"); } };
  const ren = async (x) => { const n = await prompt("שינוי שם השיחה", "שם", x.title); if (n) { await run("chat_rename", { id: x.id, title: n }); chats.reload(); } };
  return (
    <div class="chat">
      <aside class={list ? "show" : ""}><Btn icon="plus" class="wide" onClick={() => go("chat")}>שיחה חדשה</Btn>
        <div class="clist">{chats.data?.map((x) => <div key={x.id} class={"citem" + (x.id === id ? " on" : "")}><a href={link("chat", { id: x.id })}><b dir="auto">{x.title}</b><small>{ago(x.updated)}</small></a><Menu items={[["pencil-simple", "שינוי שם", () => ren(x)], ["trash", "מחיקה", () => del(x), "danger"]]} /></div>)}</div></aside>
      <div class="conv">
        <Btn class="listbtn" icon="list" kind="ghost" onClick={() => setList(!list)}>שיחות</Btn>
        <div class="msgs">
          {!id ? (
            <div class="hello"><h1>שיחה עם סדרנא</h1><p class="muted">אפשר לבקש כל דבר שקשור לקבצים. כל שינוי יוצג לאישור לפני ביצוע, ואפשר לבטל אותו גם אחר כך.</p>
              {!s.boot.has_key && !s.boot.local.on && <div class="note"><I n="plugs" /><span>ללא חיבור ל-Gemini זמינים חיפוש, כפילויות, ארגון לפי סוג ומצב המחשב. <a href={link("settings", { tab: "ai" })}>חיבור מפתח או בחירת מודל מקומי</a></span></div>}
              <div class="ideas">{IDEAS.map(([i, h, x]) => <button type="button" key={h} onClick={() => { setT(x); box.current.focus(); }}><I n={i} s={22} /><b>{h}</b><span>{x}</span></button>)}</div></div>
          ) : !c ? null : c.messages.map((m) => <Msg key={m.id} m={m} />)}
          {busy && <div class="msg"><div class="think"><I n="circle-notch" c="spin" s={18} />{s.stages[id] || "חושב על הבקשה"}</div>{s.parts[id] && <Md t={s.parts[id]} />}</div>}
          <div ref={end} />
        </div>
        <form class="composer" onSubmit={(e) => { e.preventDefault(); send(); }}>
          {q.ctx && !id && <Pill icon="paperclip">{q.ctx}</Pill>}<Chips />
          <div><textarea ref={box} rows="1" dir="auto" autofocus value={t} placeholder="כתבו לסדרנא" aria-label="הודעה" onInput={(e) => setT(e.currentTarget.value)} onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey && !e.isComposing) { e.preventDefault(); send(); } }} />
            <SavedPrompts text={t} put={add} />{s.boot.ai_ready && s.boot.settings.voice !== false && <Voice put={add} />}
            {busy ? <Btn icon="stop-fill" title="עצירה" onClick={() => run("chat_stop", { id })} /> : <Btn kind="pri" icon="paper-plane-right-fill" class="flip" title="שליחה" disabled={!t.trim()} onClick={() => send()} />}</div>
        </form>
      </div>
    </div>
  );
}
