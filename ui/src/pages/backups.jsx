import { useState } from "preact/hooks";
import { ago, api, base, count, dateTime, fail, go, job, nFiles, run, size, toast, useData } from "../lib.js";
import { Btn, Check, confirm, dialog, Empty, Field, FolderInput, I, Menu, Modal, Path, pickFolder, Pill, reviewPlan, View } from "../ui.jsx";

const pass = (b) => dialog(({ close }) => {
  const [p, setP] = useState(""), [err, setErr] = useState("");
  const ok = () => { setErr(""); return api("backup_open", { path: b.target, password: p }).then(() => close(true), (e) => setErr(e.message)); };
  return <Modal title="סיסמת הגיבוי" sub={<Path p={b.target} />} close={() => close(null)} foot={<><Btn kind="pri" disabled={!p} onClick={ok}>פתיחה</Btn><Btn onClick={() => close(null)}>ביטול</Btn></>}><Field label="סיסמה"><input type="password" autofocus value={p} onInput={(e) => setP(e.currentTarget.value)} onKeyDown={(e) => e.key === "Enter" && p && ok()} /></Field>{err && <p class="t-bad row"><I n="warning-circle" />{err}</p>}</Modal>;
});
const edit = (b = {}) => dialog(({ close }) => {
  const [v, setV] = useState({ source: b.source || "", dest: b.dest || "", encrypted: false, password: "", again: "" }), [busy, setBusy] = useState(false);
  const set = (k) => (x) => setV({ ...v, [k]: x });
  const ok = v.source && v.dest && (!v.encrypted || (v.password.length >= 8 && v.password === v.again));
  const go1 = () => { setBusy(true); return job("backup_run", v, "backup").then(() => { toast("הגיבוי הושלם"); close(true); }, (e) => { fail(e); setBusy(false); }); };
  return (
    <Modal title="גיבוי חדש" close={() => close(null)} wide="mid" foot={<><Btn kind="pri" busy={busy} disabled={!ok} onClick={go1}>גיבוי עכשיו</Btn><Btn onClick={() => close(null)}>ביטול</Btn></>}>
      <Field label="מה לגבות"><FolderInput value={v.source} set={set("source")} /></Field><Field label="לאן" hint="מומלץ כונן אחר. בכל גיבוי מועתק רק מה שהשתנה, וגרסאות קודמות נשמרות."><FolderInput value={v.dest} set={set("dest")} /></Field>
      <Check on={v.encrypted} set={set("encrypted")}>הצפנה בסיסמה</Check>
      {v.encrypted && <><div class="grid2"><Field label="סיסמה" hint="לפחות 8 תווים"><input type="password" value={v.password} onInput={(e) => set("password")(e.currentTarget.value)} /></Field><Field label="אותה סיסמה שוב"><input type="password" value={v.again} onInput={(e) => set("again")(e.currentTarget.value)} /></Field></div><div class="note"><I n="warning" /><span>בלי הסיסמה אי אפשר לפתוח את הגיבוי, גם לא באמצעות סדרנא. שמרו אותה במקום בטוח.</span></div></>}
    </Modal>
  );
});
const versions = (b, f, restore) => dialog(({ close }) => {
  const q = useData("backup_versions", { id: b.id, rel: f.rel });
  return <Modal title={<bdi>{f.name}</bdi>} sub="גרסאות שנשמרו בגיבוי" close={() => close()}><View q={q}>{(v) => v.map((x) => <div class="lrow" key={x.stamp}><span class="grow"><b>{dateTime(x.mtime)}</b><small class="muted">{size(x.size)}</small></span>{x.current && <Pill tone="good">האחרונה</Pill>}<Btn onClick={() => { close(); restore([{ rel: f.rel, stamp: x.stamp }]); }}>שחזור</Btn></div>)}</View></Modal>;
});
const browse = (b) => dialog(({ close }) => {
  const [path, setPath] = useState(""), [t, setT] = useState(""), [sel, setSel] = useState(new Map());
  const q = useData("backup_browse", { id: b.id, path, q: t });
  const restore = async (items, to = "") => { try { if (await reviewPlan(await api("backup_restore", { id: b.id, items, to }))) close(true); } catch (e) { fail(e); } };
  const tog = (k, x) => { const m = new Map(sel); m.has(k) ? m.delete(k) : m.set(k, x); setSel(m); };
  const items = () => (sel.size ? [...sel.values()] : [{ rel: path, dir: true }]);
  const what = sel.size ? count(sel.size, "פריט אחד", "פריטים") : path ? "התיקייה הזו" : "הכול";
  const up = path.includes("/") ? path.replace(/\/[^/]*$/, "") : "";
  return (
    <Modal title={`שחזור: ${base(b.source)}`} sub={<Path p={b.target} />} close={() => close()} wide="big" foot={<><Btn kind="pri" icon="clock-counter-clockwise" onClick={() => restore(items())}>שחזור למקום המקורי: {what}</Btn><Btn icon="folder-open" onClick={() => pickFolder("", "לאיזו תיקייה לשחזר?").then((to) => to && restore(items(), to))}>לתיקייה אחרת</Btn></>}>
      <div class="bar2">{path && <Btn icon="arrow-up" title="לתיקייה שמעל" onClick={() => { setPath(up); setSel(new Map()); }} />}<b class="grow" dir="auto">{path || base(b.source)}</b><input class="mini" type="search" placeholder="חיפוש בגיבוי" value={t} onInput={(e) => setT(e.currentTarget.value)} /></div>
      <View q={q}>{(d) => <div>
        {d.dirs.map((x) => <div class="lrow" key={x.rel}><Check on={sel.has(x.rel)} title="בחירה" set={() => tog(x.rel, { rel: x.rel, dir: true })} /><button type="button" class="grow row" onClick={() => { setPath(x.rel); setT(""); setSel(new Map()); }}><I n="folder-simple" /><b dir="auto">{x.name}</b></button><span class="muted">{nFiles(x.files)}</span></div>)}
        {d.files.map((x) => <div class="lrow" key={x.rel}><Check on={sel.has(x.rel)} title="בחירה" set={() => tog(x.rel, { rel: x.rel })} /><I n="file" /><span class="grow"><b dir="auto">{x.name}</b>{t && <Path p={x.rel} />}</span><span class="muted nowrap">{size(x.size)}</span><span class="muted nowrap">{ago(x.mtime)}</span>{x.versions > 0 ? <Btn kind="ghost" icon="stack" onClick={() => versions(b, x, restore)}>{count(x.versions, "גרסה קודמת", "גרסאות קודמות")}</Btn> : null}</div>)}
        {!d.dirs.length && !d.files.length && <p class="muted pad">אין פריטים להצגה</p>}</div>}</View>
    </Modal>
  );
});
export default function Backups() {
  const d = useData("backups", {}, ["ops", "runs", "job"]);
  const [busy, setBusy] = useState(0);
  const re = (r) => r && d.reload();
  const again = (b) => { setBusy(b.id); return job("backup_run", { source: b.source, dest: b.dest, encrypted: b.encrypted }, "backup").then(() => toast("הגיבוי הושלם"), fail).finally(() => { setBusy(0); d.reload(); }); };
  const open = async (b) => { try { await api("backup_browse", { id: b.id, path: "" }); } catch (e) { if (!b.encrypted) return fail(e); if (!(await pass(b))) return; } browse(b); };
  const del = async (b) => { if (await confirm("הסרה מהרשימה", "הגיבוי יוסר מהרשימה של סדרנא. הקבצים שכבר גובו נשארים במקומם.", "הסרה")) run("backup_forget", { id: b.id }).then(d.reload); };
  const other = async () => { const p = await pickFolder("", "בחרו את תיקיית הגיבוי המוצפן"); if (p && (await pass({ target: p }))) { toast("הגיבוי נוסף לרשימה"); d.reload(); } };
  const auto = () => go("automations", { new: 6 });
  return <View q={d}>{(v) => v.length ? <>
    <div class="row"><Btn kind="pri" icon="plus" onClick={() => edit().then(re)}>גיבוי חדש</Btn><Btn icon="lightning" onClick={auto}>גיבוי אוטומטי</Btn><Btn kind="ghost" icon="lock-key-open" onClick={other}>פתיחת גיבוי מוצפן קיים</Btn></div>
    <section class="block">{v.map((b) => <div class="lrow tall" key={b.id}><I n={b.encrypted ? "lock-key" : "hard-drives"} s={26} /><div class="grow"><b dir="auto">{base(b.source)}</b><span class="fromto"><Path p={b.source} /><I n="arrow-left" s={14} /><Path p={b.dest} /></span><small class="muted">{b.message}</small></div>{b.encrypted && <Pill icon="lock">מוצפן</Pill>}<Pill tone={b.status === "ok" ? "good" : "bad"} icon={b.status === "ok" ? "check-circle" : "warning-circle"}>{b.status === "ok" ? "תקין" : "דורש בדיקה"}</Pill><span class="muted nowrap">{ago(b.last_run)}</span><Btn icon="clock-counter-clockwise" onClick={() => open(b)}>שחזור</Btn><Menu items={[["play", "גיבוי עכשיו", () => again(b)], ["x", "הסרה מהרשימה", () => del(b)]]} />{busy === b.id && <I n="circle-notch" c="spin" />}</div>)}</section></>
    : <Empty icon="hard-drives" title="עוד לא בוצעו גיבויים" text="בכל גיבוי מועתק רק מה שהשתנה, וגרסאות קודמות נשמרות. אפשר לגבות עכשיו, או להגדיר גיבוי אוטומטי."><Btn kind="pri" onClick={() => edit().then(re)}>גיבוי עכשיו</Btn><Btn onClick={auto}>גיבוי אוטומטי</Btn><Btn kind="ghost" onClick={other}>פתיחת גיבוי מוצפן קיים</Btn></Empty>}</View>;
}
