import { useState } from "preact/hooks";
import { ago, api, ask, count, dateTime, fail, go, link, num, run, toast, useData, useStore } from "../lib.js";
import { Btn, Check, confirm, dialog, Empty, Field, FolderList, Head, I, Menu, Modal, pickFile, Pill, reveal, RunPill, Select, showRun, Switch, Tabs, View } from "../ui.jsx";
import { Conds, Steps } from "../steps.jsx";
import { showDry } from "../shell.jsx";


const DAYS = ["ראשון", "שני", "שלישי", "רביעי", "חמישי", "שישי", "שבת"].map((d, i) => [i, "יום " + d]);
export const trigText = (t = {}) => ({
  new_file: "כשנוסף קובץ", changed_file: "כשקובץ נוסף או משתנה", manual: "בהפעלה ידנית", drive: t.drive ? `כשמתחבר הכונן ${t.drive}` : "כשמתחבר כונן נייד",
  schedule: { hour: t.interval > 1 ? `כל ${t.interval} שעות` : "כל שעה", day: `כל יום בשעה ${t.time || "09:00"}`, week: `בכל ${DAYS[t.weekday || 0]?.[1]} בשעה ${t.time || "09:00"}`, month: `ב־${t.day || 1} בכל חודש, בשעה ${t.time || "09:00"}` }[t.every || "day"],
}[t.type] || "");
const ICON = { new_file: "file-plus", changed_file: "file-text", schedule: "calendar-check", drive: "usb", manual: "hand-tap" };

const T = [
  { icon: "receipt", name: "מיון חשבוניות", d: "מזהה חשבוניות וקבלות בהורדות ומעביר לפי שנה", spec: { trigger: { type: "new_file", folders: ["downloads"] }, conditions: [{ field: "kind", op: "equals", value: "document" }, { field: "content", op: "contains", value: "חשבונית,קבלה,invoice,receipt" }], steps: [{ type: "move", dest: "documents/חשבוניות/{year}" }] } },
  { icon: "kanban", name: "קבצים חדשים לפרויקט המתאים", d: "מזהה את הפרויקט ומציע העברה אליו", spec: { trigger: { type: "new_file", folders: ["downloads"] }, conditions: [], steps: [{ type: "ai_project", only_matched: true }, { type: "move_to_project" }] } },
  { icon: "images", name: "סידור תמונות לפי נושא", d: "Gemini מסווג תמונות חדשות לקטגוריות", spec: { trigger: { type: "new_file", folders: ["pictures"] }, conditions: [{ field: "kind", op: "equals", value: "image" }], steps: [{ type: "ai_classify", instruction: "סווג לפי מה שרואים בתמונה", categories: ["נוף", "מסמכים וצילומי מסך", "עבודה", "אירועים"], only_matched: true }, { type: "move", dest: "pictures/{category}" }] } },
  { icon: "chart-bar", name: "דוח שבועי", d: "סיכום מצב המחשב וקבצים חדשים", spec: { trigger: { type: "schedule", every: "week", weekday: 0, time: "08:50" }, steps: [{ type: "stats" }, { type: "source", new_days: 7 }, { type: "report", title: "קבצים חדשים השבוע", columns: ["name", "type", "size", "project", "dir"] }, { type: "notify", message: "הדוח השבועי מוכן" }] } },
  { icon: "copy", name: "איתור כפילויות חדשות", d: "בדיקה שבועית והצעה מה להסיר", spec: { trigger: { type: "schedule", every: "week", weekday: 4, time: "20:10" }, steps: [{ type: "duplicates", action: "trash" }] } },
  { icon: "hard-drives", name: "גיבוי מסמכים", d: "גיבוי יומי מצטבר לכונן אחר", spec: { trigger: { type: "schedule", every: "day", time: "21:20" }, approval: "auto", steps: [{ type: "backup", source: "documents", dest: "" }] } },
  { icon: "list-magnifying-glass", name: "בדיקת קבצים חסרים", d: "קובצי חובה וחוסרים ברצף בכל הפרויקטים", spec: { trigger: { type: "schedule", every: "week", weekday: 0, time: "09:10" }, steps: [{ type: "missing" }] } },
  { icon: "usb", name: "ייבוא תמונות מכונן", d: "כשמחברים כונן, התמונות מועתקות למחשב לפי תאריך", spec: { trigger: { type: "drive", drive: "" }, conditions: [{ field: "kind", op: "equals", value: "image" }], steps: [{ type: "source", folder: "{{drive}}" }, { type: "copy", dest: "pictures/{year}/{month}" }] } },
  { icon: "table", name: "חשבוניות לטבלה", d: "חילוץ תאריך, ספק וסכום לקובץ אחד שמצטבר", spec: { trigger: { type: "new_file", folders: ["downloads"] }, conditions: [{ field: "content", op: "contains", value: "חשבונית,קבלה,invoice,receipt" }], steps: [{ type: "read_text" }, { type: "extract", fields: ["תאריך", "ספק", "סכום"], append_to: "documents/חשבוניות.csv", title: "חשבוניות" }] } },
  { icon: "stack", name: "גרסאות חדשות", d: "איתור מסמכים שהצטברו להם כמה גרסאות", spec: { trigger: { type: "schedule", every: "week", weekday: 2, time: "18:20" }, steps: [{ type: "versions" }] } },
];

export const exportPack = (automations, tools) => api("pack_export", { automations, tools }).then((r) => toast("הקובץ נשמר בתיקיית המסמכים", "ok", ["הצגה בתיקייה", () => reveal(r.path)]), fail);
export const importPack = async () => {
  const path = await pickFile("json", "בחירת קובץ של אוטומציות וכלים");
  if (!path) return;
  let r;
  try { r = await api("pack_read", { path }); } catch (e) { return fail(e); }
  return dialog(({ close }) => {
    const [sel, setSel] = useState(new Set(r.items.map((_, i) => i)));
    const go1 = () => api("pack_import", { path, pick: [...sel] }).then((x) => { toast(count(x.added, "נוסף פריט אחד", "פריטים נוספו")); x.errors.forEach((e) => toast(e, "bad")); close(true); }, fail);
    return (
      <Modal title="ייבוא אוטומציות וכלים" close={() => close(null)} wide="mid" foot={<><Btn kind="pri" disabled={!sel.size} onClick={go1}>הוספה</Btn><Btn onClick={() => close(null)}>ביטול</Btn></>}>
        <div class="note"><I n="shield-check" /><span>אוטומציות מיובאות נוספות כבויות, וכל פעולה שלהן תוצג לאישור. עברו עליהן לפני ההפעלה.</span></div>
        {r.items.map((x, i) => <div class="lrow" key={i}><Check on={sel.has(i)} title="בחירה" set={(on) => { const n = new Set(sel); on ? n.add(i) : n.delete(i); setSel(n); }} /><I n={x.type === "tool" ? "wrench" : "lightning"} /><span class="grow"><b dir="auto">{x.name}</b><small class="muted" dir="auto">{x.description}</small></span><Pill>{x.type === "tool" ? (x.mode === "code" ? "כלי בקוד" : "כלי") : "אוטומציה"}</Pill></div>)}
      </Modal>
    );
  });
};

function Editor({ id, tpl }) {
  const s = useStore();
  const [v, setV] = useState(() => ({ name: "", description: "", ...tpl, spec: { trigger: { type: "new_file", folders: [], recursive: false }, match: "all", conditions: [], exceptions: [], steps: [], approval: "ask", ...(tpl?.spec || {}) } }));
  const sp = v.spec, t = sp.trigger;
  const set = (o) => setV({ ...v, spec: { ...sp, ...o } });
  const trig = (o) => set({ trigger: { ...t, ...o } });
  const isFile = t.type === "new_file" || t.type === "changed_file";
  const res = (p) => s.boot.places.find((x) => x.place === p)?.path || p;
  const full = () => ({ ...sp, trigger: { ...t, folders: t.folders?.map(res) } });
  const save = () => api("automation_save", { id, name: v.name, description: v.description, spec: full() }).then((r) => { toast("האוטומציה נשמרה"); go("automations", { id: r.id }); }, fail);
  return (
    <div class="page narrow">
      <Head title={id ? "עריכת אוטומציה" : "אוטומציה חדשה"}><Btn icon="test-tube" disabled={!sp.steps.length} onClick={() => showDry(v.name || "אוטומציה חדשה", "automation_dry", { name: v.name || "ניסיון", spec: full() })}>הרצת ניסיון</Btn><Btn kind="pri" disabled={!v.name.trim() || !sp.steps.length} onClick={save}>שמירה</Btn><Btn onClick={() => history.back()}>ביטול</Btn></Head>
      <div class="grid2"><Field label="שם"><input value={v.name} onInput={(e) => setV({ ...v, name: e.currentTarget.value })} /></Field><Field label="תיאור"><input value={v.description} onInput={(e) => setV({ ...v, description: e.currentTarget.value })} /></Field></div>
      <h2>מתי להפעיל</h2>
      <div class="opts">{[["new_file", "קובץ חדש"], ["changed_file", "קובץ חדש או שינוי"], ["schedule", "לפי לוח זמנים"], ["drive", "חיבור כונן"], ["manual", "ידנית"]].map(([k, x]) => <button type="button" key={k} aria-pressed={t.type === k} onClick={() => trig({ type: k, ...(k === "schedule" && !t.every ? { every: "day", time: "09:00" } : {}) })}><I n={ICON[k]} s={22} />{x}</button>)}</div>
      {isFile && <><FolderList value={(t.folders || []).map(res)} set={(folders) => trig({ folders })} add="הוספת תיקייה למעקב" /><Check on={t.recursive} set={(recursive) => trig({ recursive })}>כולל תתי־תיקיות</Check></>}
      {t.type === "drive" && <Field label="איזה כונן" hint="שם הכונן או האות שלו. ריק: כל כונן נייד. בשלבים, {{drive}} מוחלף בכונן שחובר."><input dir="auto" value={t.drive || ""} onInput={(e) => trig({ drive: e.currentTarget.value })} /></Field>}
      {t.type === "schedule" && <div class="row wrap sched"><Select value={t.every || "day"} aria-label="תדירות" set={(every) => trig({ every })} options={[["hour", "כל כמה שעות"], ["day", "כל יום"], ["week", "כל שבוע"], ["month", "כל חודש"]]} />
        {t.every === "hour" && <Field label="מספר שעות"><input type="number" min="1" max="24" value={t.interval || 1} onInput={(e) => trig({ interval: +e.currentTarget.value })} /></Field>}{t.every === "week" && <Select value={t.weekday || 0} aria-label="יום" set={(x) => trig({ weekday: +x })} options={DAYS} />}{t.every === "month" && <Field label="יום בחודש"><input type="number" min="1" max="28" value={t.day || 1} onInput={(e) => trig({ day: +e.currentTarget.value })} /></Field>}
        {t.every !== "hour" && <input type="time" aria-label="שעה" value={t.time || "09:00"} onInput={(e) => trig({ time: e.currentTarget.value })} />}</div>}
      {(isFile || sp.steps[0]?.type === "source") && <>
        <h2>אילו קבצים</h2>
        {(sp.conditions || []).length > 1 && <Select value={sp.match || "all"} aria-label="התאמה" set={(match) => set({ match })} options={[["all", "כל התנאים מתקיימים"], ["any", "לפחות תנאי אחד מתקיים"]]} />}
        <Conds value={sp.conditions} set={(conditions) => set({ conditions })} />
        <h3>חריגים</h3><p class="muted">קובץ שעונה לאחד החריגים יידלג</p><Conds value={sp.exceptions} set={(exceptions) => set({ exceptions })} add="הוספת חריג" /></>}
      <h2>מה לעשות</h2>
      <Steps value={sp.steps} set={(steps) => set({ steps })} start={{ icon: ICON[t.type], text: trigText(t) }} />
      <h2>אישור</h2>
      <div class="opts two2"><button type="button" aria-pressed={sp.approval !== "auto"} onClick={() => set({ approval: "ask" })}><I n="shield-check" s={22} /><span><b>לשאול בכל פעם</b><small>השינויים ימתינו לאישורכם</small></span></button><button type="button" aria-pressed={sp.approval === "auto"} onClick={() => set({ approval: "auto" })}><I n="lightning" s={22} /><span><b>לבצע מיד</b><small>השינויים נרשמים ואפשר לבטל אותם</small></span></button></div>
      {sp.approval === "auto" && <Check on={sp.allow_delete} set={(allow_delete) => set({ allow_delete })}>להתיר גם העברה לסל השחזור ללא אישור</Check>}
    </div>
  );
}
function Edit({ id }) { const q = useData("automations", {}, []); return <View q={q}>{(v) => { const a = v.find((x) => x.id === id); return a ? <Editor id={id} tpl={a} /> : <Empty icon="lightning" title="האוטומציה לא נמצאה" />; }}</View>; }

export const Runs = ({ kind, id, names }) => {
  const q = useData("runs", { kind, id }, ["runs", "plans"]);
  return <View q={q}>{(v) => v.length ? <div>{v.map((r) => <button type="button" class="fline" key={r.id} onClick={() => showRun(r.id, names?.[r.owner_id])}><span class="grow">{names && <b>{names[r.owner_id] || ""}</b>}<span>{r.summary}</span><small class="muted">{r.trigger}</small></span><RunPill s={r.status} /><span class="muted nowrap">{dateTime(r.ts)}</span></button>)}</div> : <p class="muted">עדיין לא היו הפעלות</p>}</View>;
};

export default function Automations({ q }) {
  const s = useStore();
  const d = useData("automations", {}, ["automations", "runs"]);
  const [text, setText] = useState("");
  if (q.new) return <Editor key={q.new} tpl={T[+q.new - 1] && { ...T[+q.new - 1], description: T[+q.new - 1].d }} />;
  if (q.edit) return <Edit id={+q.edit} />;
  const start = (a) => run("automation_run", { id: a.id }).then((r) => r && showRun(r.run, a.name));
  const del = async (a) => { if (await confirm("מחיקת אוטומציה", `"${a.name}" והיסטוריית ההפעלות שלה יימחקו. קבצים שכבר טופלו לא ישתנו.`, "מחיקה", true)) { await run("automation_delete", { id: a.id }); go("automations"); d.reload(); } };
  const paused = s.boot.settings.automations_paused === true;
  const tab = q.tab || "";
  return (
    <div class="page">
      <Head title="אוטומציות" sub="משימות שסדרנא מבצעת לבד, גם כשהחלון סגור"><label class="row">{paused ? "מושהות" : "פעילות"}<Switch on={!paused} label="הפעלת כל האוטומציות" set={(v) => run("setting", { key: "automations_paused", value: !v })} /></label><Menu kind="" items={[["upload-simple", "ייבוא מקובץ", () => importPack()], d.data?.length > 0 && ["export", "ייצוא של הכול", () => exportPack(d.data.map((a) => a.id), [])]]} /><Btn kind="pri" icon="plus" onClick={() => go("automations", { new: "x" })}>אוטומציה חדשה</Btn></Head>
      <form class="describe" onSubmit={(e) => { e.preventDefault(); if (text.trim()) ask("צור אוטומציה: " + text.trim()); }}><I n="chats" /><input value={text} onInput={(e) => setText(e.currentTarget.value)} aria-label="תיאור אוטומציה" placeholder="תארו במילים מה תרצו שיקרה, וסדרנא תבנה את האוטומציה" /><Btn type="submit" disabled={!text.trim()}>בנייה בשיחה</Btn></form>
      <Tabs value={tab} set={(x) => go("automations", x ? { tab: x } : {})} items={[["", "האוטומציות שלי", d.data?.length], ["templates", "תבניות"], ["runs", "היסטוריית הפעלות"]]} />
      <View q={d}>{(v) => {
        if (tab === "runs") return <Runs kind="automation" names={Object.fromEntries(v.map((a) => [a.id, a.name]))} />;
        const cards = <div class="tpls">{T.map((t, i) => <a key={t.name} href={link("automations", { new: i + 1 })}><I n={t.icon} s={26} /><b>{t.name}</b><span>{t.d}</span></a>)}</div>;
        if (tab === "templates") return cards;
        if (!v.length) return <><Empty icon="lightning" title="עוד אין אוטומציות" text="תארו אחת במילים, או התחילו מתבנית מוכנה." />{cards}</>;
        return v.map((a) => (
          <section class={"auto" + (a.enabled ? "" : " offx")} key={a.id}>
            <header><Switch on={a.enabled} label={"הפעלת " + a.name} set={(on) => run("automation_toggle", { id: a.id, on }).then(d.reload)} />
              <a class="grow" href={link("automations", String(q.id) === String(a.id) ? {} : { id: a.id })}><b>{a.name}</b><small>{a.description}</small></a>
              <Btn icon="play" onClick={() => start(a)}>הפעלה</Btn><Menu items={[["test-tube", "הרצת ניסיון", () => showDry(a.name, "automation_dry", { name: a.name, spec: a.spec })], ["pencil-simple", "עריכה", () => go("automations", { edit: a.id })], ["chats", "שינוי בשיחה", () => go("chat", { ctx: `אוטומציה: ${a.name}` })], ["export", "ייצוא לקובץ", () => exportPack([a.id], [])], ["trash", "מחיקה", () => del(a), "danger"]]} /></header>
            <div class="row wrap meta"><span><I n={ICON[a.spec.trigger.type]} s={16} />{trigText(a.spec.trigger)}</span><span><I n={a.spec.approval === "auto" ? "lightning" : "shield-check"} s={16} />{a.spec.approval === "auto" ? "ביצוע מיידי" : "ממתין לאישור"}</span>{!!a.enabled && a.next_run && <span><I n="clock" s={16} />הבאה: {ago(a.next_run)}</span>}{a.last_run && <span>אחרונה: {ago(a.last_run)}</span>}{a.last_status && <RunPill s={a.last_status} />}{a.runs > 0 && <span class="muted">{count(a.ok_runs, "הצלחה אחת", "הצלחות")}, {count(a.bad_runs, "כישלון אחד", "כישלונות")} מתוך {num(a.runs)}</span>}</div>
            {String(q.id) === String(a.id) && <div class="exp"><h4>הפעלות אחרונות</h4><Runs kind="automation" id={a.id} /></div>}
          </section>));
      }}</View>
    </div>
  );
}
