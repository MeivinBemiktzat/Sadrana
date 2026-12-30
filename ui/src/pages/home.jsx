import { useState } from "preact/hooks";
import { ago, ask, count, go, link, num, nFiles, projColor, size, store, useData, useStore } from "../lib.js";
import { Btn, Empty, FileLine, I, pickFolder, reviewPlan, RunPill, View, showRun } from "../ui.jsx";
import { Shelf } from "../charts.jsx";
import { api, fail, reboot, run } from "../lib.js";
import { dialog, Modal, Switch } from "../ui.jsx";
import { editTask, Tasks } from "../shell.jsx";
import { en } from "../i18n.js";

/* כרטיסי דף הבית: המשתמש בוחר אילו יוצגו ובאיזה סדר */
const CARDS = { picture: "תמונת המחשב", recent: "קבצים אחרונים", projects: "פרויקטים", tasks: "משימות", runs: "פעילות אוטומציות", saved: "חיפושים שמורים", tries: "הצעות לבקשות" };
const layout = () => { const h = store.boot.settings.home_cards || []; const k = h.filter((x) => CARDS[x.id]); return [...k, ...Object.keys(CARDS).filter((c) => !k.some((x) => x.id === c)).map((id) => ({ id, on: id !== "saved" }))]; };
const arrange = () => dialog(({ close }) => {
  const [v, setV] = useState(layout());
  const mv = (i, d) => { const x = [...v]; [x[i], x[i + d]] = [x[i + d], x[i]]; setV(x); };
  const save = (x) => run("setting", { key: "home_cards", value: x }).then(reboot).then(() => close());
  return <Modal title="עריכת דף הבית" sub="בחרו מה יוצג ובאיזה סדר" close={() => close()} foot={<><Btn kind="pri" onClick={() => save(v)}>שמירה</Btn><Btn onClick={() => save(null)}>חזרה לברירת המחדל</Btn></>}>
    <div>{v.map((c, i) => <div class="lrow" key={c.id}><Switch on={c.on} label={CARDS[c.id]} set={(on) => setV(v.map((x) => (x === c ? { ...c, on } : x)))} /><b class="grow">{CARDS[c.id]}</b>{c.id !== "tries" && <><Btn icon="arrow-up" kind="ghost sm" title="העלאה" disabled={!i} onClick={() => mv(i, -1)} /><Btn icon="arrow-down" kind="ghost sm" title="הורדה" disabled={i === v.length - 1} onClick={() => mv(i, 1)} /></>}</div>)}</div></Modal>;
});
function Cards({ v }) {
  const l = layout().filter((c) => c.on && v[c.id]);
  // תמונת המחשב תופסת שורה שלמה; השאר מתחלקים לשני טורים לפי הסדר
  const out = [];
  let g = [];
  const flush = () => { if (g.length) { const x = g; out.push(<div class="two"><div>{x.filter((_, i) => i % 2 === 0).map((c) => v[c.id]())}</div>{x.length > 1 && <div>{x.filter((_, i) => i % 2).map((c) => v[c.id]())}</div>}</div>); g = []; } };
  for (const c of l) if (c.id === "picture") { flush(); out.push(v.picture()); } else g.push(c);
  flush();
  return <>{out}</>;
}

const TRY = ["ארגן את תיקיית ההורדות לפי נושאים", "אילו קבצים נוספו השבוע?", "מצא קבצים כפולים והצע מה להשאיר", "סכם לי מה יש בתיקיית המסמכים"];
export default function Home() {
  const s = useStore();
  const q = useData("home", {}, ["files", "plans", "runs", "ops", "automations", "roots", "index", "tasks"]);
  const [t, setT] = useState("");
  const send = () => t.trim() && ask(t.trim());
  return (
    <div class="page">
      <section class="askbox">
        <div class="blockhead"><h1>מה לסדר היום?</h1><Btn icon="sliders-horizontal" kind="ghost" onClick={arrange}>עריכת הדף</Btn></div>
        <div class="asker"><input value={t} aria-label="בקשה לסדרנא" placeholder="כתבו בקשה במילים שלכם" onInput={(e) => setT(e.currentTarget.value)} onKeyDown={(e) => e.key === "Enter" && send()} /><Btn kind="pri" icon="paper-plane-right-fill" class="flip" title="שליחה" disabled={!t.trim()} onClick={send} /></div>
        {layout().find((c) => c.id === "tries").on && <div class="tries">{TRY.map((x) => <button type="button" key={x} onClick={() => ask(x)}>{x}</button>)}</div>}
      </section>
      <View q={q}>{(d) => d.roots.length === 0 ? (
        <Empty icon="folder-open" title="עדיין לא נבחרו תיקיות" text="בחרו תיקיות או כוננים שסדרנא תכיר. הקבצים נשארים במקומם ובמחשב שלכם."><Btn kind="pri" icon="folder-plus" onClick={() => pickFolder().then((p) => p && run("root_add", { path: p }))}>בחירת תיקייה</Btn></Empty>
      ) : (<>
        {d.plans.length > 0 && <section class="alert"><I n="hourglass" s={24} /><div class="grow"><b>{count(d.pending, "פעולה אחת ממתינה לאישורכם", "הצעות ממתינות לאישורכם")}</b>
          <div class="row wrap">{d.plans.slice(0, 3).map((p) => <button type="button" class="linkbtn" key={p.id} onClick={() => api("plan", { id: p.id }).then(reviewPlan, fail)}>{p.title}</button>)}</div></div><Btn onClick={() => go("history", { tab: "pending" })}>לכל ההצעות</Btn></section>}
<Cards v={{
          picture: () => (<section class="block">
          <div class="blockhead"><h2>תמונת המחשב</h2><span class="muted">{nFiles(d.totals.files)}, {size(d.totals.bytes)}</span></div>
          <Shelf kinds={d.kinds} pick={(k) => go("files", { tab: "search", kind: k })} />
          <div class="facts">
            <a href={link("files", { tab: "search", new: 7 })}><b>{num(d.totals.new_week)}</b>חדשים השבוע</a>
            <a href={link("files", { tab: "dups" })}><b>{d.duplicates.scanned ? size(d.duplicates.bytes) : "לא נבדק"}</b>{d.duplicates.scanned ? "תפוסים בכפילויות" : "כפילויות"}</a>
            <a href={link("files", { tab: "search", unassigned: 1 })}><b>{num(d.totals.unassigned)}</b>ללא פרויקט</a>
            <a href={link("automations")}><b>{num(d.automations.enabled)}</b>אוטומציות פעילות</a>
            {d.drives.filter((x) => x.total).map((x) => <a key={x.path} href={link("files", { path: x.path })}><b>{size(x.free)}</b>פנויים ב־{en && "\u00a0"}{x.name}<span class="meter"><i class={x.free / x.total < 0.1 ? "low" : ""} style={{ width: `${(1 - x.free / x.total) * 100}%` }} /></span></a>)}
          </div>
        </section>),
          recent: () => <section class="block"><div class="blockhead"><h2>קבצים אחרונים</h2><a href={link("files", { tab: "search", sort: "mtime" })}>הכול</a></div>
            {d.recent.length ? d.recent.map((f) => <FileLine key={f.id} f={f} right={ago(Math.max(f.mtime, 0))} />) : <p class="muted">{s.index.running ? "הסריקה בעיצומה" : "אין עדיין קבצים"}</p>}</section>,
          projects: () => <section class="block"><div class="blockhead"><h2>פרויקטים</h2><a href={link("projects")}>הכול</a></div>
              {d.project_list.length ? <div class="books">{d.project_list.map((p) => <a key={p.id} href={link("projects", { id: p.id })} style={{ "--c": projColor(p.color) }}><b dir="auto">{p.name}</b><small>{nFiles(p.files)}{p.new_files ? `, ${num(p.new_files)} חדשים` : ""}</small></a>)}</div>
                : <p class="muted">סדרנא מזהה פרויקטים מתוך התיקיות. <a href={link("projects")}>להצעות</a></p>}</section>,
          tasks: () => <section class="block"><div class="blockhead"><h2>משימות</h2><Btn icon="plus" kind="ghost" onClick={() => editTask()}>משימה חדשה</Btn></div>{d.tasks.length ? <div><Tasks list={d.tasks} showProject /></div> : <p class="muted">אין משימות פתוחות. למשימה אפשר לקבוע מועד ותזכורת.</p>}</section>,
          runs: () => <section class="block"><div class="blockhead"><h2>פעילות אוטומציות</h2><a href={link("automations", { tab: "runs" })}>הכול</a></div>
              {d.runs.length ? d.runs.map((r) => <button type="button" class="fline" key={r.id} onClick={() => showRun(r.id, r.name)}><span class="grow"><b>{r.name}</b><small class="muted">{r.summary}</small></span><RunPill s={r.status} /><span class="muted nowrap">{ago(r.ts)}</span></button>)
                : <p class="muted">אוטומציה מטפלת בקבצים חדשים או רצה לפי לוח זמנים. <a href={link("automations")}>יצירת אוטומציה ראשונה</a></p>}</section>,
          saved: () => <section class="block"><div class="blockhead"><h2>חיפושים שמורים</h2></div>{s.boot.saved.some((x) => x.kind === "search") ? <div class="chips">{s.boot.saved.filter((x) => x.kind === "search").map((x) => <a key={x.id} href={link("files", { ...x.data, tab: "search" })} dir="auto">{x.name}</a>)}</div> : <p class="muted">אפשר לשמור כל חיפוש, ממסך <a href={link("files", { tab: "search" })}>החיפוש</a></p>}</section>,
        }} />
      </>)}</View>
    </div>
  );
}
