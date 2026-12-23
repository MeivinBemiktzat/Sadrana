import { useState } from "preact/hooks";
import { ago, ask, count, go, link, num, nFiles, projColor, size, store, useData, useStore } from "../lib.js";
import { Btn, Empty, FileLine, I, pickFolder, reviewPlan, RunPill, View, showRun } from "../ui.jsx";
import { Shelf } from "../charts.jsx";
import { api, fail, run } from "../lib.js";

const TRY = ["ארגן את תיקיית ההורדות לפי נושאים", "אילו קבצים נוספו השבוע?", "מצא קבצים כפולים והצע מה להשאיר", "סכם לי מה יש בתיקיית המסמכים"];
export default function Home() {
  const s = useStore();
  const q = useData("home", {}, ["files", "plans", "runs", "ops", "automations", "roots", "index"]);
  const [t, setT] = useState("");
  const send = () => t.trim() && ask(t.trim());
  return (
    <div class="page">
      <section class="askbox">
        <h1>מה לסדר היום?</h1>
        <div class="asker"><input value={t} aria-label="בקשה לסדרנא" placeholder="כתבו בקשה במילים שלכם" onInput={(e) => setT(e.currentTarget.value)} onKeyDown={(e) => e.key === "Enter" && send()} /><Btn kind="pri" icon="paper-plane-right-fill" class="flip" title="שליחה" disabled={!t.trim()} onClick={send} /></div>
        <div class="tries">{TRY.map((x) => <button type="button" key={x} onClick={() => ask(x)}>{x}</button>)}</div>
      </section>
      <View q={q}>{(d) => d.roots.length === 0 ? (
        <Empty icon="folder-open" title="עדיין לא נבחרו תיקיות" text="בחרו תיקיות או כוננים שסדרנא תכיר. הקבצים נשארים במקומם ובמחשב שלכם."><Btn kind="pri" icon="folder-plus" onClick={() => pickFolder().then((p) => p && run("root_add", { path: p }))}>בחירת תיקייה</Btn></Empty>
      ) : (<>
        {d.plans.length > 0 && <section class="alert"><I n="hourglass" s={24} /><div class="grow"><b>{count(d.pending, "פעולה אחת ממתינה לאישורכם", "הצעות ממתינות לאישורכם")}</b>
          <div class="row wrap">{d.plans.slice(0, 3).map((p) => <button type="button" class="linkbtn" key={p.id} onClick={() => api("plan", { id: p.id }).then(reviewPlan, fail)}>{p.title}</button>)}</div></div><Btn onClick={() => go("history", { tab: "pending" })}>לכל ההצעות</Btn></section>}
        <section class="block">
          <div class="blockhead"><h2>תמונת המחשב</h2><span class="muted">{nFiles(d.totals.files)}, {size(d.totals.bytes)}</span></div>
          <Shelf kinds={d.kinds} pick={(k) => go("files", { tab: "search", kind: k })} />
          <div class="facts">
            <a href={link("files", { tab: "search", new: 7 })}><b>{num(d.totals.new_week)}</b>חדשים השבוע</a>
            <a href={link("files", { tab: "dups" })}><b>{d.duplicates.scanned ? size(d.duplicates.bytes) : "לא נבדק"}</b>{d.duplicates.scanned ? "תפוסים בכפילויות" : "כפילויות"}</a>
            <a href={link("files", { tab: "search", unassigned: 1 })}><b>{num(d.totals.unassigned)}</b>ללא פרויקט</a>
            <a href={link("automations")}><b>{num(d.automations.enabled)}</b>אוטומציות פעילות</a>
            {d.drives.filter((x) => x.total).map((x) => <a key={x.path} href={link("files", { path: x.path })}><b>{size(x.free)}</b>פנויים ב־{x.name}<span class="meter"><i class={x.free / x.total < 0.1 ? "low" : ""} style={{ width: `${(1 - x.free / x.total) * 100}%` }} /></span></a>)}
          </div>
        </section>
        <div class="two">
          <section class="block"><div class="blockhead"><h2>קבצים אחרונים</h2><a href={link("files", { tab: "search", sort: "mtime" })}>הכול</a></div>
            {d.recent.length ? d.recent.map((f) => <FileLine key={f.id} f={f} right={ago(Math.max(f.mtime, 0))} />) : <p class="muted">{s.index.running ? "הסריקה בעיצומה" : "אין עדיין קבצים"}</p>}</section>
          <div>
            <section class="block"><div class="blockhead"><h2>פרויקטים</h2><a href={link("projects")}>הכול</a></div>
              {d.project_list.length ? <div class="books">{d.project_list.map((p) => <a key={p.id} href={link("projects", { id: p.id })} style={{ "--c": projColor(p.color) }}><b dir="auto">{p.name}</b><small>{nFiles(p.files)}{p.new_files ? `, ${num(p.new_files)} חדשים` : ""}</small></a>)}</div>
                : <p class="muted">סדרנא מזהה פרויקטים מתוך התיקיות. <a href={link("projects")}>להצעות</a></p>}</section>
            <section class="block"><div class="blockhead"><h2>פעילות אוטומציות</h2><a href={link("automations", { tab: "runs" })}>הכול</a></div>
              {d.runs.length ? d.runs.map((r) => <button type="button" class="fline" key={r.id} onClick={() => showRun(r.id, r.name)}><span class="grow"><b>{r.name}</b><small class="muted">{r.summary}</small></span><RunPill s={r.status} /><span class="muted nowrap">{ago(r.ts)}</span></button>)
                : <p class="muted">אוטומציה מטפלת בקבצים חדשים או רצה לפי לוח זמנים. <a href={link("automations")}>יצירת אוטומציה ראשונה</a></p>}</section>
          </div>
        </div>
      </>)}</View>
    </div>
  );
}
