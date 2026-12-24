import { useState } from "preact/hooks";
import { ago, api, CHANGE, count, dayShort, fail, go, kindHe, link, num, nFiles, projColor, run, size, useData } from "../lib.js";
import { base } from "../lib.js";
import { Btn, confirm, dialog, Empty, Field, FileLine, FolderList, Head, I, Md, Menu, Modal, Path, Select, Tabs, TagInput, View } from "../ui.jsx";
import { Shelf } from "../charts.jsx";
import { editTask, Tasks } from "../shell.jsx";
import { job, store } from "../lib.js";

function Sum({ p, reload }) {
  if (!store.boot.ai_ready && !p.summary) return null;
  return <section class="block"><div class="blockhead"><h2>סיכום הפרויקט</h2>{p.summary && <small class="muted">{ago(p.summary.ts)}</small>}</div>{p.summary ? <Md t={p.summary.text} /> : <p class="muted">Gemini יסכם על מה הפרויקט, מה השתנה לאחרונה ומה כדאי לעשות. נשלחים קטעים מהמסמכים האחרונים של הפרויקט.</p>}{store.boot.ai_ready && <div class="row"><Btn icon="sparkle" onClick={() => job("project_summary", { id: p.id }, "summary").then(reload, fail)}>{p.summary ? "עדכון הסיכום" : "הכנת סיכום"}</Btn></div>}</section>;
}
const LINE = { new: ["נוסף", "plus-circle"], modified: ["שונה", "pencil-simple"], removed: ["הוסר", "minus-circle"], moved: ["הועבר", "arrow-bend-up-left"], task: ["הושלמה המשימה", "check-circle"] };
const NUMS = { new: ["נוסף קובץ", "נוספו"], modified: ["שונה קובץ", "שונו"], removed: ["הוסר קובץ", "הוסרו"], moved: ["הועבר קובץ", "הועברו"], task: ["הושלמה משימה", "משימות הושלמו"] };
function Timeline({ id }) {
  const [days, setDays] = useState(90);
  const q = useData("timeline", { id, days }, ["files", "tasks"]);
  return <><div class="row"><Select value={days} aria-label="תקופה" set={(x) => setDays(+x)} options={[[30, "30 הימים האחרונים"], [90, "90 הימים האחרונים"], [365, "השנה האחרונה"]]} /></div><View q={q}>{(v) => v.length ? <ol class="tline">{v.map((d) => <li key={d.day}><h3>{dayShort(d.day)}</h3><p class="muted">{Object.entries(d.counts).map(([k, n]) => count(n, NUMS[k]?.[0], NUMS[k]?.[1])).join(", ")}</p>
    <ul class="log">{d.items.slice(0, 12).map((x, i) => <li key={i}><I n={LINE[x.kind]?.[1] || "circle"} s={16} /><span class="grow">{LINE[x.kind]?.[0]} <b dir="auto">{x.name}</b>{x.old_path && <Path p={x.old_path} />}</span></li>)}</ul></li>)}</ol> : <Empty icon="clock-counter-clockwise" title="לא נרשמו שינויים בתקופה הזו" />}</View></>;
}

export const editProject = (p = {}) => dialog(({ close }) => {
  const [v, setV] = useState({ name: p.name || "", description: p.description || "", roots: p.roots || [], keywords: p.project_keywords || p.keywords || [], required: p.required || [] });
  const set = (k) => (x) => setV({ ...v, [k]: x });
  const save = () => api("project_save", { id: p.id, ...v }).then((r) => close(r.id), fail);
  return (
    <Modal title={p.id ? "עריכת פרויקט" : "פרויקט חדש"} wide="mid" close={() => close(null)} foot={<><Btn kind="pri" disabled={!v.name.trim()} onClick={save}>שמירה</Btn><Btn onClick={() => close(null)}>ביטול</Btn></>}>
      <Field label="שם"><input autofocus value={v.name} onInput={(e) => set("name")(e.currentTarget.value)} /></Field>
      <Field label="תיאור" hint="עוזר לזהות קבצים ששייכים לפרויקט"><textarea rows="2" value={v.description} onInput={(e) => set("description")(e.currentTarget.value)} /></Field>
      <div class="field"><span class="lbl">תיקיות הפרויקט</span><FolderList value={v.roots} set={set("roots")} /><small>אפשר לשלב תיקיות מכמה כוננים. התיקייה הראשונה היא היעד להעברת קבצים חדשים.</small></div>
      <Field label="מילות זיהוי" hint="קבצים מחוץ לתיקיות שמכילים את המילים האלה ישויכו לפרויקט"><TagInput value={v.keywords} set={set("keywords")} placeholder="הקלידו מילה ולחצו Enter" /></Field>
      <Field label="קבצים שחייבים להיות" hint="שם מדויק או תבנית, למשל README* או *.pdf. חוסר יוצג במסך הפרויקט ובאוטומציות."><TagInput value={v.required} set={set("required")} placeholder="הוספת קובץ חובה" /></Field>
    </Modal>
  );
});

function Detail({ id, tab }) {
  const q = useData("project", { id }, ["files", "ops", "tasks"]);
  return <View q={q}>{(p) => {
    const m = p.missing || {};
    const bad = (m.required || []).filter((x) => !x.ok);
    const del = async () => { if (await confirm("הסרת הפרויקט", `הפרויקט "${p.name}" יוסר מסדרנא. הקבצים עצמם לא ישתנו.`, "הסרה", true)) { await run("project_delete", { id }); go("projects"); } };
    return (
      <div class="pd" style={{ "--c": projColor(p.color) }}>
        <div class="phead"><Btn icon="arrow-right" kind="ghost" title="לכל הפרויקטים" onClick={() => go("projects")} /><i /><div class="grow"><h1 dir="auto">{p.name}</h1>{p.description && <p class="muted">{p.description}</p>}</div>
          <Btn kind="pri" icon="chats" onClick={() => go("chat", { ctx: `פרויקט: ${p.name}` })}>שאלה על הפרויקט</Btn><Btn icon="graph" onClick={() => go("knowledge", { project: id })}>גרף קשרים</Btn><Menu items={[["pencil-simple", "עריכה", () => editProject(p).then((r) => r && q.reload())], ["list-magnifying-glass", "כל הקבצים", () => go("files", { tab: "search", project: id })], ["trash", "הסרת הפרויקט", del, "danger"]]} /></div>
        <div class="facts"><span><b>{num(p.files)}</b>קבצים</span><span><b>{size(p.bytes)}</b>נפח</span><span><b>{num(p.new_files)}</b>חדשים השבוע</span><span><b>{ago(p.last_change) || "אין"}</b>שינוי אחרון</span></div>
        <Tabs value={tab} set={(t) => go("projects", { id, tab: t })} items={[["", "סקירה"], ["time", "ציר זמן"]]} />
        {tab === "time" ? <Timeline id={id} /> : <>
        {p.kinds?.length > 0 && <section class="block"><Shelf kinds={p.kinds} pick={(kind) => go("files", { tab: "search", project: id, kind })} /></section>}
        <div class="two">
          <div>
            <section class="block"><div class="blockhead"><h2>משימות</h2><Btn icon="plus" kind="ghost" onClick={() => editTask({ project_id: id })}>משימה חדשה</Btn></div>{p.tasks?.length ? <div><Tasks list={p.tasks} /></div> : <p class="muted">אין משימות פתוחות</p>}</section>
            <Sum p={p} reload={q.reload} />
            <section class="block"><div class="blockhead"><h2>קבצים אחרונים</h2><a href={link("files", { tab: "search", project: id })}>הכול</a></div>{p.recent.length ? p.recent.map((f) => <FileLine key={f.id} f={f} right={ago(f.mtime)} />) : <p class="muted">עדיין לא שויכו קבצים</p>}</section>
            <section class="block"><h2>שינויים</h2>{p.changes?.length ? <ul class="log">{p.changes.slice(0, 12).map((c, i) => <li key={i}><I n={CHANGE[c.kind]?.[1] || "circle"} s={16} /><span class="grow">{CHANGE[c.kind]?.[0]} <b dir="auto">{base(c.path)}</b>{c.old_path && <Path p={c.old_path} />}</span><small class="muted">{ago(c.ts)}</small></li>)}</ul> : <p class="muted">לא נרשמו שינויים</p>}</section>
          </div>
          <div>
            <section class="block"><h2>מה חסר</h2>
              {!m.count ? <p class="t-good row"><I n="check-circle" />לא זוהו חוסרים</p> : <ul class="log">
                {bad.map((r) => <li key={r.pattern}><I n="warning" s={16} /><span>קובץ חובה לא נמצא: <b dir="auto">{r.pattern}</b></span></li>)}
                {m.gaps?.map((g) => <li key={g.dir + g.base}><I n="warning" s={16} /><span>חוסר ברצף <b dir="auto">{g.base}</b>: {g.missing.join(", ")}<Path p={g.dir} /></span></li>)}
                {m.broken?.map((g, i) => <li key={i}><I n="link-break" s={16} /><span><b dir="auto">{g.name}</b> מוזכר ב־<bdi>{base(g.in)}</bdi> ולא נמצא</span></li>)}
                {m.removed?.slice(0, 8).map((g) => <li key={g.path}><I n="minus-circle" s={16} /><span>הוסר <b dir="auto">{base(g.path)}</b></span><small class="muted">{ago(g.ts)}</small></li>)}</ul>}</section>
            {p.topics?.length > 0 && <section class="block"><h2>נושאים</h2><div class="chips">{p.topics.map(([t, n]) => <a key={t} href={link("files", { tab: "search", q: t, project: id })} title={`${n} קבצים`}>{t}</a>)}</div></section>}
            <section class="block"><h2>מיקומים</h2>{p.locations.slice(0, 10).map((l) => <a class="lrow" key={l.dir} href={link("files", { path: l.dir })}><I n="folder-simple" s={18} /><Path p={l.dir} c="grow" /><small class="muted nowrap">{num(l.files)}</small></a>)}</section>
          </div>
        </div></>}
      </div>
    );
  }}</View>;
}

export default function Projects({ q }) {
  const d = useData(q.id ? null : "projects", {}, ["files", "roots", "job"]);
  if (q.id) return <div class="page"><Detail key={q.id} id={+q.id} tab={q.tab || ""} /></div>;
  const add = (p) => editProject(p).then((id) => { if (id) { d.reload(); go("projects", { id }); } });
  return (
    <div class="page">
      <Head title="פרויקטים" sub="קבצים ששייכים לאותה עבודה, גם כשהם בתיקיות ובכוננים שונים"><Btn kind="pri" icon="plus" onClick={() => add()}>פרויקט חדש</Btn></Head>
      <View q={d}>{(r) => (<>
        {r.projects.length > 0 ? <div class="shelfgrid">{r.projects.map((p) => <a key={p.id} href={link("projects", { id: p.id })} style={{ "--c": projColor(p.color) }}><h3 dir="auto">{p.name}</h3><p class="muted">{nFiles(p.files)}, {size(p.bytes)}</p><p class="muted">{p.kinds.slice(0, 3).map((k) => kindHe(k.kind)).join(", ")}</p><footer>{p.dirs > 1 && <span>{num(p.dirs)} תיקיות</span>}<span>{p.last_change ? `עודכן ${ago(p.last_change)}` : ""}</span></footer></a>)}</div>
          : <Empty icon="kanban" title="עוד אין פרויקטים" text={r.suggestions.length ? "סדרנא זיהתה תיקיות שנראות כפרויקטים. אשרו את המתאימות, או צרו פרויקט משלכם." : "צרו פרויקט ובחרו את התיקיות ששייכות אליו."} />}
        {r.unassigned > 0 && r.projects.length > 0 && <p><a href={link("files", { tab: "search", unassigned: 1 })}>{nFiles(r.unassigned)} אינם משויכים לפרויקט</a></p>}
        {r.suggestions.length > 0 && <section class="block"><h2>הצעות לפרויקטים</h2>{r.suggestions.map((s) => <div class="lrow tall" key={s.path}><I n="folder-simple-star" s={24} /><div class="grow"><b dir="auto">{s.name}</b><Path p={s.path} /><small class="muted">{s.reason}. {nFiles(s.files)}, {size(s.bytes)}</small></div><Btn icon="check" onClick={() => run("project_save", { name: s.name, roots: [s.path] }, "הפרויקט נוצר").then(d.reload)}>יצירה</Btn><Btn kind="ghost" onClick={() => run("suggestion_ignore", { path: s.path }).then(d.reload)}>לא פרויקט</Btn></div>)}</section>}
      </>)}</View>
    </div>
  );
}
