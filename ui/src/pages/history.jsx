import { useState } from "preact/hooks";
import { ago, api, base, count, dateTime, fail, go, num, OPS, ORIGIN, parent, run, size, useData } from "../lib.js";
import { Btn, Check, confirm, Empty, FileIcon, Head, I, Path, Pill, PlanCard, Tabs, undo, View } from "../ui.jsx";

const ST = { done: ["בוצעה", "good"], failed: ["נכשלה", "bad"], undone: ["שוחזרה", "mute"] };
function Batch({ id }) {
  const q = useData("batch", { id }, ["ops"]);
  return <View q={q}>{(v) => <ul class="log">{v.slice(0, 400).map((o) => <li key={o.id}><I n={OPS[o.kind]?.[1] || "gear"} s={18} title={OPS[o.kind]?.[0]} /><span class="grow"><b dir="auto">{base(o.src || o.dst)}</b>{o.src && o.dst && !["trash", "assign"].includes(o.kind) ? <span class="fromto"><Path p={parent(o.src)} /><I n="arrow-left" s={14} />{o.kind === "rename" ? <bdi>{base(o.dst)}</bdi> : <Path p={parent(o.dst)} />}</span> : <Path p={o.src || o.dst} />}{o.reason && <small class="why">{o.reason}</small>}{o.error && <small class="t-bad">{o.error}</small>}</span><Pill tone={ST[o.status]?.[1]}>{ST[o.status]?.[0]}</Pill>{o.status === "done" && v.length > 1 && <Btn icon="arrow-counter-clockwise" kind="ghost" title="ביטול הפעולה הזו" onClick={() => undo(id, o.id).then(q.reload)} />}</li>)}</ul>}</View>;
}
function Log({ q }) {
  const d = useData("history", {}, ["ops"]);
  return <View q={d}>{(v) => v.length ? v.map((b) => { const open = String(b.id) === q.batch; return (
    <section class="auto" key={b.id}><header><button type="button" class="grow hbtn" aria-expanded={open} onClick={() => go("history", open ? {} : { batch: b.id })}><I n={open ? "caret-down" : "caret-left"} s={16} /><span class="grow"><b dir="auto">{b.title}</b><small>{[ORIGIN[b.origin], count(b.ok, "פעולה אחת", "פעולות"), b.failed ? `${b.failed} נכשלו` : ""].filter(Boolean).join(", ")}</small></span><span class="muted nowrap">{dateTime(b.ts)}</span></button>
      {b.undone === 2 ? <Pill icon="arrow-counter-clockwise">בוטל</Pill> : b.ok > 0 && <Btn icon="arrow-counter-clockwise" onClick={() => undo(b.id).then(d.reload)}>{b.undone ? "ביטול היתר" : "ביטול הפעולה"}</Btn>}</header>{open && <div class="exp">{b.reason && <p class="muted">{b.reason}</p>}<Batch id={b.id} /></div>}</section>); })
    : <Empty icon="clock-counter-clockwise" title="עוד לא בוצעו פעולות" text="כל שינוי שסדרנא מבצעת נרשם כאן, ואפשר לבטל אותו." />}</View>;
}
function Pending() {
  const d = useData("plans", {}, ["plans", "ops"]);
  return <View q={d}>{(v) => v.length ? v.map((p) => <PlanCard key={p.id} id={p.id} />) : <Empty icon="check-circle" title="אין הצעות שממתינות" />}</View>;
}
function Vault() {
  const d = useData("vault", {}, ["ops"]);
  const [sel, setSel] = useState(new Set());
  const purge = async (ids, text) => { if (await confirm("מחיקה לצמיתות", text, "מחיקה לצמיתות", true)) { await run("purge", ids ? { ids } : {}, "הקבצים נמחקו לצמיתות"); setSel(new Set()); d.reload(); } };
  const restore = async () => { for (const o of d.data.items.filter((o) => sel.has(o.id))) await undo(o.batch_id, o.id); setSel(new Set()); d.reload(); };
  return <View q={d}>{(v) => v.items.length ? <><div class="lead2"><div class="grow"><b>{count(v.items.length, "פריט אחד", "פריטים")}</b>, {size(v.bytes)}. הפריטים נשמרים עד שתמחקו אותם.</div><Btn icon="trash" onClick={() => purge(null, `כל ${num(v.items.length)} הפריטים בסל יימחקו מהמחשב. לא ניתן לשחזר אותם לאחר מכן.`)}>ריקון הסל</Btn></div>
    {sel.size > 0 && <div class="selbar"><b>נבחרו {num(sel.size)}</b><span class="grow" /><Btn icon="arrow-counter-clockwise" onClick={restore}>שחזור למקום המקורי</Btn><Btn icon="trash" kind="ghost" onClick={() => purge([...sel], `${count(sel.size, "פריט אחד יימחק", "פריטים יימחקו")} מהמחשב. לא ניתן לשחזר לאחר מכן.`)}>מחיקה לצמיתות</Btn></div>}
    {v.items.map((o) => <div class="lrow" key={o.id}><Check on={sel.has(o.id)} title={"בחירת " + o.name} set={(x) => { const n = new Set(sel); x ? n.add(o.id) : n.delete(o.id); setSel(n); }} /><div class="grow"><b dir="auto">{base(o.src)}</b><Path p={parent(o.src)} /></div><span class="muted nowrap">{size(o.size)}</span><span class="muted nowrap">{ago(o.ts)}</span><Btn icon="arrow-counter-clockwise" onClick={() => undo(o.batch_id, o.id).then(d.reload)}>שחזור</Btn></div>)}</>
    : <Empty icon="trash" title="סל השחזור ריק" text="קבצים שתסירו דרך סדרנא יישמרו כאן עד למחיקה סופית." />}</View>;
}
export default function History({ q }) {
  const t = q.tab || "";
  return <div class="page"><Head title="היסטוריה ושחזור" /><Tabs value={t} set={(x) => go("history", x ? { tab: x } : {})} items={[["", "פעולות שבוצעו"], ["pending", "ממתינות לאישור"], ["vault", "סל השחזור"]]} />{t === "pending" ? <Pending /> : t === "vault" ? <Vault /> : <Log q={q} />}</div>;
}
