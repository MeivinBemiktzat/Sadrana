import { useState } from "preact/hooks";
import { count, ago, api, base, dateTime, fail, go, kindColor, link, num, nFiles, OPS, PAL, projColor, run, size, toast, useData } from "../lib.js";
import { Btn, confirm, FileLine, Head, I, openFile, Path, Pill, Select, Tabs, View } from "../ui.jsx";
import { Bars, Shelf, Time } from "../charts.jsx";

export default function Reports({ q }) {
  const [days, setDays] = useState(30);
  const d = useData("report", { days }, ["files", "ops", "runs"]);
  const tab = q.tab || "storage";
  const save = (format) => api("report_export", { format }).then((r) => toast("הדוח נשמר בתיקיית המסמכים", "ok", ["פתיחה", () => openFile(r.path)]), fail);
  return (
    <div class="page">
      <Head title="דוחות"><Select value={days} aria-label="תקופה" set={(x) => setDays(+x)} options={[[7, "שבוע אחרון"], [30, "30 יום"], [90, "90 יום"], [365, "שנה"]]} /><Btn icon="file-html" onClick={() => save("html")}>שמירת דוח</Btn><Btn icon="file-csv" onClick={() => save("csv")}>Excel</Btn></Head>
      <Tabs value={tab} set={(x) => go("reports", { tab: x })} items={[["storage", "אחסון"], ["activity", "פעילות"], ["automations", "אוטומציות"], ["ai", "שימוש ב-AI"], ["backups", "גיבויים"]]} />
      <View q={d}>{(r) => ({
        storage: () => (<>
          <div class="facts"><span><b>{num(r.totals.files)}</b>קבצים</span><span><b>{size(r.totals.bytes)}</b>נפח</span><a href={link("files", { tab: "dups" })}><b>{size(r.duplicates.bytes)}</b>בכפילויות ({count(r.duplicates.files, "עותק אחד", "עותקים")})</a><a href={link("files", { tab: "search", unassigned: 1 })}><b>{num(r.totals.unassigned)}</b>ללא פרויקט</a><span><b>{num(r.totals.understood)}</b>קבצים שתוכנם נקרא</span></div>
          <section class="block"><h2>נפח לפי סוג</h2><Shelf kinds={r.kinds} pick={(kind) => go("files", { tab: "search", kind })} /></section>
          <div class="two"><section class="block"><h2>נפח לאורך זמן</h2><Time rows={r.trend} series={[{ k: "bytes", t: "נפח", c: PAL[0] }]} fmt={size} bytes /></section><section class="block"><h2>מספר הקבצים לאורך זמן</h2><Time rows={r.trend} series={[{ k: "files", t: "קבצים", c: PAL[0] }]} /></section></div>
          <div class="two"><section class="block"><h2>פרויקטים</h2><Bars rows={r.top_projects} label={(x) => x.name} pick={(x) => go("projects", { id: x.id })} sub={(x) => `${nFiles(x.files)}`} /></section><section class="block"><h2>תיקיות גדולות</h2><Bars rows={r.top_folders} label={(x) => base(x.dir)} pick={(x) => go("files", { path: x.dir })} sub={(x) => x.dir} /></section></div>
          <div class="two"><section class="block"><h2>הקבצים הגדולים</h2>{r.biggest.slice(0, 10).map((f) => <FileLine key={f.id} f={f} right={size(f.size)} />)}</section><section class="block"><h2>קבצים ללא פרויקט</h2>{r.unassigned.length ? r.unassigned.slice(0, 10).map((f) => <FileLine key={f.id} f={f} right={ago(f.mtime)} />) : <p class="muted">כל הקבצים משויכים</p>}</section></div></>),
        activity: () => (<>
          <div class="facts"><span><b>{num(r.totals.new_week)}</b>חדשים השבוע</span><span><b>{num(r.totals.changed_week)}</b>שונו השבוע</span></div>
          <section class="block"><h2>שינויים בקבצים</h2><Time kind="bars" h={240} rows={r.activity} series={[{ k: "added", t: "נוספו", c: PAL[0] }, { k: "modified", t: "שונו", c: PAL[1] }, { k: "moved", t: "הועברו", c: PAL[2] }, { k: "removed", t: "הוסרו", c: PAL[3] }]} /></section>
          <section class="block"><div class="blockhead"><h2>פעולות של סדרנא</h2><a href={link("history")}>להיסטוריה</a></div><Bars rows={r.ops} value={(x) => x.n} fmt={num} label={(x) => OPS[x.kind]?.[0] || x.kind} sub={(x) => `${num(x.undone)} בוטלו, ${num(x.failed)} נכשלו`} /></section></>),
        automations: () => (<>
          <div class="facts"><span><b>{num(r.automations.enabled)}</b>פעילות מתוך {num(r.automations.total)}</span><span><b>{num(r.run_totals.total)}</b>הפעלות</span><span><b>{num(r.run_totals.ok)}</b>הושלמו</span><span><b>{num(r.run_totals.failed)}</b>נכשלו</span><span><b>{num(r.run_totals.items)}</b>קבצים נבדקו</span></div>
          <section class="block"><h2>הפעלות לפי יום</h2><Time kind="bars" h={240} rows={r.runs} series={[{ k: "ok", t: "הושלמו", c: PAL[0] }, { k: "waiting", t: "המתינו לאישור", c: PAL[1] }, { k: "failed", t: "נכשלו", c: PAL[7] }]} /></section></>),
        ai: () => (<>
          <div class="facts"><span><b>{num(r.ai.totals.calls)}</b>פניות ל-Gemini</span><span><b>{num(r.ai.totals.tokens_in + r.ai.totals.tokens_out)}</b>טוקנים</span><span><b>{size(r.ai.totals.bytes)}</b>נשלחו</span><span><b>{num(r.ai.totals.failed)}</b>נכשלו</span></div>
          <div class="two"><section class="block"><h2>טוקנים לפי יום</h2><Time kind="bars" rows={r.ai.days} series={[{ k: "tokens", t: "טוקנים", c: PAL[0] }]} /></section><section class="block"><h2>לפי מטרה</h2><Bars rows={r.ai.purposes} value={(x) => x.n} fmt={num} label={(x) => x.purpose} sub={(x) => `${num(x.tokens)} טוקנים`} /></section></div>
          <section class="block"><div class="blockhead"><h2>מה נשלח לענן</h2>{r.ai.log.length > 0 && <button type="button" class="linkbtn" onClick={async () => { if (await confirm("ניקוי היומן", "רישום הפניות ל-Gemini יימחק מהמחשב.", "ניקוי")) run("ai_log_clear").then(d.reload); }}>ניקוי</button>}</div>
            {r.ai.log.length ? r.ai.log.map((l, i) => <details class="ailog" key={i}><summary><span class="grow">{l.purpose}</span><bdi class="muted">{l.model}</bdi><span class="muted">{size(l.bytes)}</span>{!l.ok && <Pill tone="bad">נכשל</Pill>}<span class="muted nowrap">{dateTime(l.ts)}</span></summary>{l.error && <p class="t-bad">{l.error}</p>}{l.shared?.length ? <><p>קבצים שמידע מתוכם נכלל בפנייה:</p>{l.shared.map((p) => <Path key={p} p={p} />)}</> : <p class="muted">לא נכלל תוכן של קבצים</p>}</details>) : <p class="muted">לא היו פניות</p>}</section></>),
        backups: () => r.backups.length ? r.backups.map((b) => <section class="lrow tall" key={b.id}><I n="hard-drives" s={26} /><div class="grow"><b>{base(b.source)}</b><span class="fromto"><Path p={b.source} /><I n="arrow-left" s={14} /><Path p={b.dest} /></span><small class="muted">{b.message}</small></div><Pill tone={b.status === "ok" ? "good" : "bad"} icon={b.status === "ok" ? "check-circle" : "warning-circle"}>{b.status === "ok" ? "תקין" : "דורש בדיקה"}</Pill><span class="muted nowrap">{ago(b.last_run)}</span></section>)
          : <div class="empty"><I n="hard-drives" s={44} /><h3>עוד לא בוצעו גיבויים</h3><p>צרו אוטומציית גיבוי. בכל הפעלה מועתק רק מה שהשתנה, וגרסאות קודמות נשמרות.</p><Btn kind="pri" onClick={() => go("automations", { new: 6 })}>יצירת גיבוי</Btn></div>,
      }[tab] || (() => null))()}</View>
    </div>
  );
}
