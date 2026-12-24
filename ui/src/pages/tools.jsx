import { useState } from "preact/hooks";
import { ago, api, ask, count, fail, go, link, num, nFiles, run, toast, useData } from "../lib.js";
import { Btn, Check, confirm, Empty, Field, FolderInput, Head, I, Load, Menu, Modal, RunBody, Select, Tabs, View } from "../ui.jsx";
import { Code, Steps, STEPS } from "../steps.jsx";
import { exportPack, importPack, Runs } from "./automations.jsx";
import { showDry } from "../shell.jsx";

const T = [
  { icon: "table", name: "רשימת קבצים לפי סוג", description: "דוח מסודר של כל הקבצים מסוג מסוים בתיקייה", mode: "flow", spec: { inputs: [{ key: "folder", label: "תיקייה", type: "folder", required: true }, { key: "ext", label: "סיומת", type: "text", default: "pdf" }], steps: [{ type: "source", folder: "{{folder}}", exts: ["{{ext}}"] }, { type: "sort", by: "modified", desc: true }, { type: "report", title: "רשימת קבצים", columns: ["name", "size", "modified", "project", "dir"] }] } },
  { icon: "music-notes", name: "רצועות חסרות באלבומים", description: "בודק מספרי רצועות ומוצא חוסרים", mode: "flow", spec: { inputs: [], steps: [{ type: "source", kinds: ["audio"] }, { type: "gaps", group: "{artist} – {album}", number: "track" }] } },
  { icon: "pencil-simple", name: "שינוי שמות אחיד", description: "מוסיף תאריך לתחילת שם הקובץ", mode: "flow", spec: { inputs: [{ key: "folder", label: "תיקייה", type: "folder", required: true }], steps: [{ type: "source", folder: "{{folder}}" }, { type: "rename", name: "{date} {stem}" }] } },
  { icon: "columns", name: "מה יש כאן ואין שם", description: "קבצים בתיקייה אחת ששמם אינו מופיע באחרת", mode: "code", spec: { inputs: [{ key: "a", label: "תיקייה לבדיקה", type: "folder", required: true }, { key: "b", label: "תיקייה להשוואה", type: "folder", required: true }], code: `const { a, b } = sadrana.inputs;
const there = new Set(sadrana.files({ folder: b }).map(f => f.name.toLowerCase()));
const missing = sadrana.files({ folder: a }).filter(f => !there.has(f.name.toLowerCase()));
sadrana.report("קבצים שחסרים", ["שם", "נתיב"], missing.map(f => [f.name, f.path]));` } },
  { icon: "archive", name: "ארכוב קבצים ישנים", description: "מציע להעביר לארכיון קבצים שלא השתנו זמן רב", mode: "flow", spec: { inputs: [{ key: "folder", label: "תיקייה", type: "folder", required: true }, { key: "days", label: "ימים ללא שינוי", type: "number", default: 365 }], steps: [{ type: "source", folder: "{{folder}}" }, { type: "filter", match: "all", conditions: [{ field: "age_days", op: "gt", value: "{{days}}" }] }, { type: "move", dest: "documents/ארכיון/{year}" }] } },
];
const API = [["files({folder, kinds, exts, text})", "רשימת קבצים מהאינדקס"], ["read(path)", "הטקסט שחולץ מקובץ"], ["report(title, columns, rows)", "טבלה בפלט"], ["print(text)", "שורת טקסט בפלט"], ["move(src, dst, reason)", "הצעת העברה"], ["copy, rename, trash, tag, assign, zip, write", "פעולות נוספות, תמיד לאישור"], ["pdf(files, dst, {action})", "כלי PDF"], ["convert(src, dst, {side})", "המרת תמונה"], ["ai(prompt, schema?)", "שאלה ל-Gemini"], ["projects(), folders(), duplicates(folder)", "מידע מסדרנא"], ["inputs.key", "ערכי השדות"]];

function Editor({ id, tpl }) {
  const [v, setV] = useState(() => ({ name: "", description: "", mode: "flow", ...tpl, spec: { inputs: [], steps: [], code: "", ...(tpl?.spec || {}) } }));
  const sp = v.spec;
  const set = (o) => setV({ ...v, spec: { ...sp, ...o } });
  const inp = (i, o) => set({ inputs: sp.inputs.map((x, k) => (k === i ? { ...x, ...o } : x)) });
  const save = (go1) => api("tool_save", { id, name: v.name, description: v.description, mode: v.mode, spec: { inputs: sp.inputs, ...(v.mode === "code" ? { code: sp.code } : { steps: sp.steps }) } }).then((r) => { toast("הכלי נשמר"); go("tools", go1 ? { run: r.id } : {}); }, fail);
  const ok = v.name.trim() && (v.mode === "code" ? sp.code.trim() : sp.steps.length);
  return (
    <div class="page narrow">
      <Head title={id ? "עריכת כלי" : "כלי חדש"}><Btn kind="pri" icon="play" disabled={!ok} onClick={() => save(true)}>שמירה והפעלה</Btn><Btn disabled={!ok} onClick={() => save()}>שמירה</Btn><Btn onClick={() => history.back()}>ביטול</Btn></Head>
      <div class="grid2"><Field label="שם"><input value={v.name} onInput={(e) => setV({ ...v, name: e.currentTarget.value })} /></Field><Field label="תיאור"><input value={v.description} onInput={(e) => setV({ ...v, description: e.currentTarget.value })} /></Field></div>
      <h2>שדות למילוי בהפעלה</h2>
      <div class="conds">{sp.inputs.map((x, i) => <div key={i}><input aria-label="שם השדה" placeholder="שם השדה" value={x.label || ""} onInput={(e) => inp(i, { label: e.currentTarget.value })} /><input aria-label="מזהה" dir="ltr" placeholder="key" value={x.key} onInput={(e) => inp(i, { key: e.currentTarget.value.replace(/[^A-Za-z0-9_]/g, "") })} /><Select aria-label="סוג" value={x.type || "text"} set={(type) => inp(i, { type })} options={[["text", "טקסט"], ["folder", "תיקייה"], ["number", "מספר"], ["checkbox", "כן/לא"]]} /><input aria-label="ברירת מחדל" placeholder="ברירת מחדל" value={x.default ?? ""} onInput={(e) => inp(i, { default: e.currentTarget.value })} /><Check on={x.required} set={(required) => inp(i, { required })}>חובה</Check><Btn icon="x" kind="ghost sm" title="הסרה" onClick={() => set({ inputs: sp.inputs.filter((_, k) => k !== i) })} /></div>)}
        <Btn icon="plus" kind="ghost" onClick={() => set({ inputs: [...sp.inputs, { key: "field" + (sp.inputs.length + 1), label: "", type: "text" }] })}>הוספת שדה</Btn></div>
      {sp.inputs.length > 0 && <p class="muted">{v.mode === "code" ? "בקוד:" : "בשלבים:"} {sp.inputs.map((x) => <code dir="ltr">{v.mode === "code" ? `sadrana.inputs.${x.key}` : `{{${x.key}}}`}</code>)}</p>}
      <Tabs value={v.mode} set={(mode) => setV({ ...v, mode })} items={[["flow", "בנייה חזותית"], ["code", "קוד"]]} />
      {v.mode === "flow" ? <Steps value={sp.steps} set={(steps) => set({ steps })} start={{ icon: "play", text: "הפעלת הכלי" }} />
        : <div class="codewrap"><Code value={sp.code} set={(code) => set({ code })} rows={20} /><aside><h4>מה זמין בקוד</h4><p class="muted">הקוד רץ בסביבה מבודדת, ללא גישה ישירה לדיסק או לרשת. כל הפונקציות נקראות דרך <code>sadrana</code>.</p><dl>{API.map(([a, b]) => <><dt dir="ltr">{a}</dt><dd>{b}</dd></>)}</dl></aside></div>}
    </div>
  );
}

function RunTool({ t, close }) {
  const ins = t.spec.inputs || [];
  const [v, setV] = useState(() => Object.fromEntries(ins.map((i) => [i.key, i.type === "checkbox" ? i.default === true || i.default === "true" : i.default ?? ""])));
  const [r, setR] = useState(null), [busy, setBusy] = useState(false);
  const start = () => { setBusy(true); setR(null); return api("tool_run", { id: t.id, inputs: v }).then((x) => setR(x.run), fail).finally(() => setBusy(false)); };
  return (
    <Modal title={t.name} sub={t.description} close={() => close()} wide="mid" foot={<><Btn kind="pri" icon="play" busy={busy} disabled={ins.some((i) => i.required && v[i.key] === "")} onClick={start}>{r ? "הפעלה נוספת" : "הפעלה"}</Btn><Btn icon="test-tube" disabled={busy || ins.some((i) => i.required && v[i.key] === "")} onClick={() => showDry(t.name, "tool_dry", { ...t, inputs: v })}>הרצת ניסיון</Btn><Btn onClick={() => close()}>סגירה</Btn></>}>
      {ins.map((i) => i.type === "checkbox" ? <Check key={i.key} on={v[i.key]} set={(x) => setV({ ...v, [i.key]: x })}>{i.label || i.key}</Check> : <Field key={i.key} label={i.label || i.key}>{i.type === "folder" ? <FolderInput value={v[i.key]} set={(x) => setV({ ...v, [i.key]: x })} /> : <input type={i.type === "number" ? "number" : "text"} value={v[i.key]} onInput={(e) => setV({ ...v, [i.key]: e.currentTarget.value })} />}</Field>)}
      {!ins.length && !r && !busy && <p class="muted">הכלי מוכן להפעלה. שינויים בקבצים יוצגו לאישור לפני ביצוע.</p>}
      {busy && <Load />}{r && <RunBody key={r} id={r} />}
    </Modal>
  );
}

export default function Tools({ q }) {
  const d = useData("tools", {}, ["tools", "runs", "ops", "plans"]);
  const [text, setText] = useState("");
  if (q.new) return <Editor key={q.new} tpl={T[+q.new - 1]} />;
  if (q.edit) return <View q={d}>{(v) => { const t = v.find((x) => x.id === +q.edit); return t ? <Editor key={t.id} id={t.id} tpl={t} /> : <Empty icon="wrench" title="הכלי לא נמצא" />; }}</View>;
  const del = async (t) => { if (await confirm("מחיקת כלי", `הכלי "${t.name}" יימחק.`, "מחיקה", true)) { await run("tool_delete", { id: t.id }); d.reload(); } };
  const cards = <div class="tpls">{T.map((t, i) => <a key={t.name} href={link("tools", { new: i + 1 })}><I n={t.icon} s={26} /><b>{t.name}</b><span>{t.description}</span></a>)}</div>;
  const cur = q.run && d.data?.find((t) => t.id === +q.run);
  return (
    <div class="page">
      <Head title="הכלים שלי" sub="פעולות משלכם, שאפשר להריץ שוב ושוב"><Btn icon="upload-simple" onClick={() => importPack()}>ייבוא</Btn><Btn kind="pri" icon="plus" onClick={() => go("tools", { new: "x" })}>כלי חדש</Btn></Head>
      <form class="describe" onSubmit={(e) => { e.preventDefault(); if (text.trim()) ask("בנה לי כלי אישי: " + text.trim()); }}><I n="chats" /><input value={text} aria-label="תיאור כלי" onInput={(e) => setText(e.currentTarget.value)} placeholder="תארו כלי במילים, למשל: כלי שסורק את תיקיית המוזיקה ומוצא שירים חסרים" /><Btn type="submit" disabled={!text.trim()}>בנייה בשיחה</Btn></form>
      <Tabs value={q.tab || ""} set={(x) => go("tools", x ? { tab: x } : {})} items={[["", "הכלים שלי", d.data?.length], ["templates", "תבניות"], ["runs", "היסטוריית הפעלות"]]} />
      <View q={d}>{(v) => q.tab === "runs" ? <Runs kind="tool" names={Object.fromEntries(v.map((t) => [t.id, t.name]))} /> : q.tab === "templates" ? cards : !v.length ? <><Empty icon="wrench" title="עוד אין כלים" text="תארו כלי במילים, בנו תהליך משלבים, או כתבו קוד." />{cards}</>
        : <div class="toolgrid">{v.map((t) => <section key={t.id}><header><I n={t.mode === "code" ? "code" : "flow-arrow"} s={24} /><h3 dir="auto">{t.name}</h3><Menu items={[["pencil-simple", "עריכה", () => go("tools", { edit: t.id })], ["chats", "שינוי בשיחה", () => go("chat", { ctx: `כלי: ${t.name}` })], ["export", "ייצוא לקובץ", () => exportPack([], [t.id])], ["trash", "מחיקה", () => del(t), "danger"]]} /></header><p>{t.description}</p>{t.mode !== "code" && <div class="mini-steps">{t.spec.steps.map((s, i) => <I key={i} n={STEPS[s.type]?.icon || "gear"} s={18} title={STEPS[s.type]?.t} />)}</div>}<footer><Btn icon="play" onClick={() => go("tools", { run: t.id })}>הפעלה</Btn><small class="muted">{t.runs ? `${count(t.runs, "הפעלה אחת", "הפעלות")}, ${ago(t.last_run)}` : "טרם הופעל"}</small></footer></section>)}</div>}</View>
      {cur && <RunTool key={cur.id} t={cur} close={() => { if (location.hash.startsWith("#/tools")) go("tools"); }} />}
    </div>
  );
}
