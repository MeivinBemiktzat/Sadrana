import { createPortal } from "preact/compat";
import { useEffect, useRef, useState } from "preact/hooks";
import icons from "icons";
import { api, base, count, dismiss, fail, go, hasThumb, KIND, kindColor, num, OPS, ORIGIN, parent, PDF, RUN, sep, size, store, thumb, toast, touch, useData, useStore } from "./lib.js";

export const I = ({ n, s = 20, c, title }) => (
  <svg class={"i " + (c || "")} width={s} height={s} viewBox="0 0 256 256" fill="currentColor" aria-hidden={!title} role={title ? "img" : undefined} aria-label={title} dangerouslySetInnerHTML={{ __html: icons[n] || icons.file }} />
);

export function Btn({ icon, kind = "", children, busy, onClick, ...p }) {
  const [w, setW] = useState(false);
  const alive = useRef(true);
  useEffect(() => () => { alive.current = false; }, []);
  const click = (e) => {
    const r = onClick?.(e);
    if (r?.then) { setW(true); r.finally(() => alive.current && setW(false)); }
  };
  const b = busy || w;
  return (
    <button type="button" {...p} class={`btn ${kind} ${children ? "" : "sq"} ${p.class || ""}`} disabled={p.disabled || b} onClick={click} aria-label={p.title}>
      {b ? <I n="circle-notch" c="spin" s={18} /> : icon && <I n={icon} s={18} />}
      {children && <span>{children}</span>}
    </button>
  );
}

export const Switch = ({ on, set, label, disabled }) => (
  <button type="button" role="switch" aria-checked={!!on} aria-label={label} title={label} disabled={disabled} class="switch" onClick={(e) => { e.stopPropagation(); set(!on); }}><i /></button>
);

export const Check = ({ on, set, children, title }) => (
  <label class="check" title={title} onClick={(e) => e.stopPropagation()}>
    <input type="checkbox" checked={!!on} onChange={(e) => set(e.currentTarget.checked)} aria-label={title} />
    {children && <span>{children}</span>}
  </label>
);

export const Field = ({ label, hint, children }) => (
  <label class="field"><span class="lbl">{label}</span>{children}{hint && <small>{hint}</small>}</label>
);

export const Select = ({ value, set, options, ...p }) => (
  <div class="select"><select {...p} value={value ?? ""} onChange={(e) => set(e.currentTarget.value)}>{options.map(([v, t]) => <option key={v} value={v}>{t}</option>)}</select><I n="caret-down" s={14} /></div>
);

export const Tabs = ({ items, value, set }) => (
  <div class="tabs" role="tablist">{items.map(([id, t, n]) => (
    <button key={id} type="button" role="tab" aria-selected={value === id} onClick={() => set(id)}>{t}{n ? <b>{num(n)}</b> : null}</button>
  ))}</div>
);

export const Empty = ({ icon, title, text, children }) => (
  <div class="empty"><I n={icon} s={44} /><h3>{title}</h3>{text && <p>{text}</p>}{children && <div class="row center">{children}</div>}</div>
);
export const Load = () => <div class="load"><I n="circle-notch" c="spin" s={26} /></div>;
export const Pill = ({ tone = "mute", icon, children }) => <span class={"pill " + tone}>{icon && <I n={icon} s={14} />}{children}</span>;
export const RunPill = ({ s }) => { const [t, tone] = RUN[s] || ["", "mute"]; return t ? <Pill tone={tone} icon={{ good: "check-circle", bad: "warning-circle", warn: "warning", info: "hourglass", mute: "prohibit" }[tone]}>{t}</Pill> : null; };
export const Path = ({ p, c = "" }) => <span class={"path " + c} title={p}><bdi dir="ltr">{p}</bdi></span>;

export function View({ q, children }) {
  if (q.error && !q.data) return <Empty icon="warning-circle" title="לא ניתן להציג את הנתונים" text={q.error}><Btn icon="arrow-clockwise" onClick={q.reload}>ניסיון נוסף</Btn></Empty>;
  if (!q.data) return <Load />;
  return children(q.data);
}

export function Head({ title, sub, children }) {
  return <div class="head"><div><h1>{title}</h1>{sub && <p>{sub}</p>}</div><div class="row">{children}</div></div>;
}

/* ---------- חלונות ---------- */
export function Modal({ title, sub, close, children, foot, wide }) {
  const ref = useRef();
  useEffect(() => {
    const prev = document.activeElement;
    const el = ref.current;
    (el.querySelector("[autofocus]") || el.querySelector(".mbody input,.mbody textarea,.mbody select") || el.querySelector(".mfoot .pri") || el).focus();
    const k = (e) => {
      if (![...document.querySelectorAll(".modal")].at(-1)?.isSameNode(el)) return;
      if (e.key === "Escape") { e.preventDefault(); close(); }
      if (e.key === "Tab") {
        const f = [...el.querySelectorAll("button:not(:disabled),input,textarea,select,a[href]")].filter((x) => x.offsetParent);
        const [a, z] = [f[0], f.at(-1)];
        if (e.shiftKey && document.activeElement === a) { e.preventDefault(); z.focus(); } else if (!e.shiftKey && document.activeElement === z) { e.preventDefault(); a.focus(); }
      }
    };
    document.addEventListener("keydown", k);
    return () => { document.removeEventListener("keydown", k); prev?.focus?.(); };
  }, []);
  return createPortal(
    <div class="scrim" onMouseDown={(e) => e.target === e.currentTarget && close()}>
      <div class={"modal " + (wide || "")} role="dialog" aria-modal="true" aria-label={title} tabIndex={-1} ref={ref}>
        <header><div><h2>{title}</h2>{sub && <p>{sub}</p>}</div><Btn icon="x" kind="ghost" title="סגירה" onClick={close} /></header>
        <div class="mbody">{children}</div>
        {foot && <footer class="mfoot">{foot}</footer>}
      </div>
    </div>, document.body);
}

store.dialogs = [];
export function dialog(render) {
  return new Promise((res) => {
    const d = { id: Math.random(), render, close: (v) => { store.dialogs = store.dialogs.filter((x) => x !== d); touch(); res(v ?? null); } };
    store.dialogs = [...store.dialogs, d];
    touch();
  });
}
export const Dialogs = () => useStore().dialogs.map((d) => <d.render key={d.id} close={d.close} />);

export const confirm = (title, text, yes = "אישור", danger) => dialog(({ close }) => (
  <Modal title={title} close={() => close(false)} foot={<><Btn kind={danger ? "danger" : "pri"} onClick={() => close(true)}>{yes}</Btn><Btn onClick={() => close(false)}>ביטול</Btn></>}><p class="lead">{text}</p></Modal>
));
export const prompt = (title, label, value = "", { hint, yes = "המשך", ltr } = {}) => dialog(({ close }) => {
  const [v, set] = useState(value);
  const ok = () => v.trim() && close(v.trim());
  return (
    <Modal title={title} close={() => close(null)} foot={<><Btn kind="pri" disabled={!v.trim()} onClick={ok}>{yes}</Btn><Btn onClick={() => close(null)}>ביטול</Btn></>}>
      <Field label={label} hint={hint}><input autofocus dir={ltr ? "ltr" : "auto"} value={v} onInput={(e) => set(e.currentTarget.value)} onKeyDown={(e) => e.key === "Enter" && ok()} /></Field>
    </Modal>
  );
});

const PLACE = { downloads: "download-simple", documents: "files", desktop: "desktop", pictures: "images", music: "music-notes", videos: "film-strip", drive: "hard-drive", usb: "usb" };
export const placeIcon = (p) => PLACE[p.place] || "folder-simple";

export const pickFolder = (start = "", title = "בחירת תיקייה") => dialog(({ close }) => {
  const [path, set] = useState(start || "");
  const q = useData("list", { path });
  const d = q.data;
  const add = async () => {
    const n = await prompt("תיקייה חדשה", "שם התיקייה");
    if (n) close(path.replace(/[\\/]+$/, "") + store.boot.sep + n);
  };
  return (
    <Modal title={title} sub={path ? <Path p={path} /> : "בחרו מיקום"} close={() => close(null)} wide="mid"
      foot={<><Btn kind="pri" disabled={!path || q.error} onClick={() => close(path)}>בחירת התיקייה הזו</Btn>{path && <Btn icon="folder-plus" onClick={add}>תיקייה חדשה</Btn>}<Btn onClick={() => close(null)}>ביטול</Btn></>}>
      <div class="picker">
        {path && <button type="button" onClick={() => set(d?.parent || "")}><I n="arrow-up" />{d?.parent ? "לתיקייה שמעל" : "לכל המיקומים"}</button>}
        {q.error ? <p class="muted pad">{q.error}</p> : !d ? <Load /> : d.dirs.length === 0 ? <p class="muted pad">אין כאן תיקיות נוספות</p> : d.dirs.map((x) => <button type="button" key={x.path} onClick={() => set(x.path)}><I n={path ? "folder-simple" : placeIcon(x)} />{x.name}</button>)}
      </div>
    </Modal>
  );
});

/** בחירת קובץ קיים, לפי סיומת. */
export const pickFile = async (ext, title, place) => {
  if (place) return chooseFile(ext, title, store.boot.places.find((p) => p.place === place)?.path || "");
  const docs = store.boot.places.find((p) => p.place === "documents")?.path || "";
  const saved = docs + sep() + "דוחות סדרנא"; // כאן נשמרים הקבצים שסדרנא מייצאת
  return chooseFile(ext, title, await api("list", { path: saved }).then(() => saved, () => docs));
};
const chooseFile = (ext, title, start) => dialog(({ close }) => {
  const [path, set] = useState(start);
  const q = useData("list", { path }), d = q.data;
  const files = (d?.files || []).filter((f) => f.name.toLowerCase().endsWith("." + ext));
  return (
    <Modal title={title} sub={path ? <Path p={path} /> : "בחרו מיקום"} close={() => close(null)} wide="mid">
      <div class="picker">
        {path && <button type="button" onClick={() => set(d?.parent || "")}><I n="arrow-up" />{d?.parent ? "לתיקייה שמעל" : "לכל המיקומים"}</button>}
        {q.error ? <p class="muted pad">{q.error}</p> : !d ? <Load /> : <>{d.dirs.map((x) => <button type="button" key={x.path} onClick={() => set(x.path)}><I n={path ? "folder-simple" : placeIcon(x)} /><span dir="auto">{x.name}</span></button>)}{files.map((x) => <button type="button" key={x.path} onClick={() => close(x.path)}><I n="file" /><b dir="auto">{x.name}</b>{x.size > 0 && <small class="muted">{size(x.size)}</small>}</button>)}{path && !files.length && <p class="muted pad">אין כאן קבצים מתאימים</p>}</>}
      </div>
    </Modal>
  );
});

export function FolderInput({ value, set, placeholder = "בחרו תיקייה" }) {
  return (
    <div class="folderin"><input dir="ltr" value={value || ""} placeholder={placeholder} onInput={(e) => set(e.currentTarget.value)} />
      <Btn icon="folder-open" title="עיון בתיקיות" onClick={() => { pickFolder(/[\\/]/.test(value || "") && !/[{]/.test(value) ? value : "").then((p) => p && set(p)); }} /></div>
  );
}
export function FolderList({ value = [], set, add = "הוספת תיקייה" }) {
  return (
    <div class="flist">{value.map((p) => <div key={p}><I n="folder-simple" s={18} /><Path p={p} /><Btn icon="x" kind="ghost sm" title="הסרה" onClick={() => set(value.filter((x) => x !== p))} /></div>)}
      <Btn icon="plus" onClick={() => { pickFolder().then((p) => p && !value.includes(p) && set([...value, p])); }}>{add}</Btn></div>
  );
}

export function TagInput({ value = [], set, placeholder }) {
  const [t, setT] = useState("");
  const add = () => { const v = t.split(",").map((x) => x.trim()).filter((x) => x && !value.includes(x)); if (v.length) set([...value, ...v]); setT(""); };
  return (
    <div class="tagin">{value.map((x) => <span key={x}>{x}<button type="button" aria-label={"הסרת " + x} onClick={() => set(value.filter((y) => y !== x))}><I n="x" s={12} /></button></span>)}
      <input value={t} placeholder={value.length ? "" : placeholder} onInput={(e) => setT(e.currentTarget.value)} onBlur={add}
        onKeyDown={(e) => { if (e.key === "Enter" || e.key === ",") { e.preventDefault(); add(); } if (e.key === "Backspace" && !t) set(value.slice(0, -1)); }} /></div>
  );
}

export function Menu({ items, icon = "dots-three-vertical", title = "פעולות נוספות", children, kind = "ghost" }) {
  const [pos, set] = useState(null);
  const ref = useRef();
  useEffect(() => {
    if (!pos) return;
    const f = (e) => { if (e.type === "keydown" && e.key !== "Escape") return; if (e.type === "mousedown" && e.target.closest?.(".menu")) return; set(null); };
    ["mousedown", "keydown", "resize"].forEach((t) => addEventListener(t, f));
    addEventListener("scroll", f, true);
    return () => { ["mousedown", "keydown", "resize"].forEach((t) => removeEventListener(t, f)); removeEventListener("scroll", f, true); };
  }, [pos]);
  const open = (e) => {
    e.stopPropagation();
    const r = ref.current.getBoundingClientRect(), h = Math.min(items.filter(Boolean).length * 39 + 14, innerHeight - 16);
    set({ left: Math.max(8, Math.min(r.left, innerWidth - 268)), top: r.bottom + h > innerHeight ? Math.max(8, r.top - h) : r.bottom + 4 });
  };
  return (
    <span ref={ref} class="menuwrap"><Btn icon={icon} title={children ? undefined : title} kind={kind} onClick={open}>{children}</Btn>
      {pos && createPortal(<div class="menu" role="menu" style={pos}>{items.filter(Boolean).map((m) => m === "-" ? <hr /> : <button type="button" role="menuitem" key={m[1]} class={m[3] || ""} onClick={(e) => { e.stopPropagation(); set(null); m[2](); }}><I n={m[0]} s={18} />{m[1]}</button>)}</div>, document.body)}</span>
  );
}

/* ---------- קבצים ---------- */
export function FileIcon({ f, s = 38 }) {
  const [bad, set] = useState(false);
  if (f.dir === true) return <span class="ficon dir" style={{ width: s, height: s }}><I n={f.place ? placeIcon(f) : "folder-simple-fill"} s={s * 0.62} /></span>;
  if (hasThumb(f) && !bad) return <img class="ficon" style={{ width: s, height: s }} src={thumb(f, s > 60 ? 320 : 96)} loading="lazy" alt="" onError={() => set(true)} />;
  return <span class="ficon" style={{ width: s, height: s, color: kindColor(f.kind) }}><I n={KIND[f.kind]?.[0] || "file"} s={s * 0.6} /></span>;
}
export const openFile = (p) => run1("open", p);
export const reveal = (p) => run1("reveal", p);
const run1 = (c, path) => api(c, { path }).catch(fail);
export const showFile = (f) => dialog(({ close }) => <FileDialog path={f.path} close={close} />);
let FileDialog = () => null;
export const setFileDialog = (c) => { FileDialog = c; };

export const FileLine = ({ f, right, sub }) => (
  <button type="button" class="fline" onClick={() => showFile(f)}><FileIcon f={f} /><span class="grow"><b dir="auto">{f.name || base(f.path)}</b>{sub || <Path p={parent(f.path)} />}</span>{right && <span class="muted nowrap">{right}</span>}</button>
);

/* ---------- תוכניות פעולה ---------- */
const TRIG = { new_file: "קובץ חדש", changed_file: "קובץ חדש או שינוי", schedule: "לפי לוח זמנים", drive: "חיבור כונן", manual: "ידנית" };
export function PlanBody({ p, skip, setSkip }) {
  const [all, setAll] = useState(false);
  const ops = all ? p.ops : p.ops.slice(0, 12);
  const pend = p.status === "pending";
  const pick = pend && setSkip && p.ops.length > 1;
  return (
    <div class="plan">
      <div class="counts">{Object.entries(p.counts).map(([k, n]) => <span key={k}><I n={OPS[k]?.[1] || "gear"} s={18} />{OPS[k]?.[0] || k} <b>{num(n)}</b></span>)}{pend && p.bytes > 0 && <span class="muted">{size(p.bytes)}</span>}</div>
      <ul>{ops.map((o) => {
        const sp = o.data?.spec;
        return (
          <li key={o.i} class={skip?.has(o.i) ? "off" : ""}>
            {pick && <Check on={!skip.has(o.i)} title="לכלול את הפעולה" set={(v) => { const s = new Set(skip); v ? s.delete(o.i) : s.add(o.i); setSkip(s); }} />}
            <I n={OPS[o.op]?.[1] || "gear"} s={18} c="muted" />
            <div class="grow">
              <b dir="auto">{o.op.startsWith("create_") ? o.data?.name : base((o.op === "restore" && o.dst) || o.src || (o.op === "pdf" && o.data?.files?.[0]) || o.dst)}</b>
              {["move", "copy"].includes(o.op) && <span class="fromto"><Path p={parent(o.src)} /><I n="arrow-left" s={14} /><Path p={parent(o.dst)} /></span>}
              {["rename", "convert", "pdf"].includes(o.op) && <span class="fromto"><I n="arrow-left" s={14} /><bdi>{base(o.dst)}</bdi></span>}
              {["backup", "unzip"].includes(o.op) && <span class="fromto"><Path p={o.src} /><I n="arrow-left" s={14} /><Path p={o.dst} /></span>}
              {["trash", "tag"].includes(o.op) && <Path p={parent(o.src)} />}
              {["mkdir", "zip", "write", "append", "restore"].includes(o.op) && <Path p={o.dst} />}
              {o.op === "pdf" && <small>{PDF[o.data?.action]}{o.data?.files?.length > 1 ? `, ${o.data.files.length} קבצים` : ""}{o.data?.pages ? `, עמודים ${o.data.pages}` : ""}</small>}
              {o.op === "zip" && <small>{count(o.data?.files?.length, "קובץ אחד", "קבצים")}</small>}
              {o.op === "tag" && <small>{[].concat(o.data?.tags || []).join(", ")}</small>}
              {o.op === "assign" && <small>{o.dst ? `פרויקט: ${o.dst}` : "ללא פרויקט"}</small>}
              {o.op === "create_automation" && sp && <small>הפעלה: {TRIG[sp.trigger?.type]}{sp.trigger?.folders?.length ? ` (${sp.trigger.folders.join(", ")})` : ""} · {count(sp.steps?.length, "שלב אחד", "שלבים")} · {sp.approval === "auto" ? "ביצוע ללא אישור" : "כל שינוי יוצג לאישור"}</small>}
              {o.op === "create_tool" && sp && <small>{o.data.mode === "code" ? "כלי בקוד" : count(sp.steps?.length, "שלב אחד", "שלבים")}{sp.inputs?.length ? ` · שדות: ${sp.inputs.map((x) => x.label || x.key).join(", ")}` : ""}</small>}
              {o.op === "create_project" && o.data?.roots?.map((r) => <Path p={r} />)}
              {(o.reason || o.data?.description) && <small class="why">{o.reason || o.data.description}</small>}
              {o.note && <small class="t-info"><I n="info" s={14} />{o.note}</small>}
              {o.warn && <small class="t-bad"><I n="warning" s={14} />{o.warn}</small>}
            </div>
          </li>
        );
      })}</ul>
      {p.ops.length > ops.length && <Btn kind="ghost" icon="caret-down" onClick={() => setAll(true)}>הצגת כל {num(p.ops.length)} הפעולות</Btn>}
      {p.errors?.length > 0 && <div class="note bad"><I n="warning-circle" />{p.errors.map((e) => <div>{base(e.src)}: {e.error}</div>)}</div>}
    </div>
  );
}

export const undo = (id, op) => api("undo", { id, op }).then((r) => {
  if (r.errors?.length) toast(`${r.ok ? `שוחזרו ${r.ok}. ` : ""}${r.errors[0]}`, "bad"); else toast(count(r.ok, "הפעולה בוטלה והמצב שוחזר", "פעולות בוטלו והמצב שוחזר"));
}, fail);

export async function decide(p, approve, skip = new Set()) {
  try {
    const r = await api("decide", { id: p.id, approve, skip: [...skip] });
    if (!approve) toast("ההצעה נדחתה. לא בוצע שינוי", "info");
    else if (r.batch) {
      const b = r.batch;
      toast(b.failed ? `בוצעו ${b.ok} פעולות, ${b.failed} נכשלו` : count(b.ok, "הפעולה בוצעה", "פעולות בוצעו"), b.failed ? "bad" : "ok", b.ok ? ["ביטול הפעולה", () => undo(b.id)] : null);
    }
    return r;
  } catch (e) { fail(e); return null; }
}

export function PlanActions({ p, skip, done }) {
  const n = p.ops.length - (skip?.size || 0);
  return <><Btn kind="pri" icon="check" disabled={!n} onClick={() => decide(p, true, skip).then(done)}>{p.ops.length > 1 ? `אישור וביצוע (${num(n)})` : "אישור וביצוע"}</Btn><Btn icon="x" onClick={() => decide(p, false).then(done)}>דחייה</Btn></>;
}

/** מציג תוכנית לאישור. מחזיר את התוכנית לאחר החלטה. */
export const reviewPlan = (plan) => dialog(({ close }) => {
  const [skip, setSkip] = useState(new Set());
  return (
    <Modal title={plan.title} sub={plan.reason || "בדקו את הפעולות לפני הביצוע. אפשר לבטל גם לאחר מכן, ממסך ההיסטוריה."} close={() => close(null)} wide="mid" foot={<PlanActions p={plan} skip={skip} done={close} />}>
      <PlanBody p={plan} skip={skip} setSkip={setSkip} />
    </Modal>
  );
});
export async function propose(title, ops, reason = "") {
  try {
    const p = await api("propose", { title, reason, ops });
    const r = await reviewPlan(p);
    if (!r) await api("decide", { id: p.id, approve: false });
    return r;
  } catch (e) { fail(e); return null; }
}

export function PlanCard({ id }) {
  const q = useData("plan", { id }, ["plans", "ops"]);
  const [skip, setSkip] = useState(new Set());
  const p = q.data;
  if (!p) return q.error ? <div class="card muted">{q.error}</div> : <div class="card"><Load /></div>;
  const pend = p.status === "pending", b = p.batch;
  return (
    <section class={"card plancard " + (pend ? "wait" : "")}>
      <header><div class="grow"><h3>{p.title}</h3>{p.reason && <p>{p.reason}</p>}</div>
        {pend ? <Pill tone="info" icon="hourglass">ממתין לאישור</Pill> : p.status === "rejected" ? <Pill icon="prohibit">נדחה</Pill> : b?.undone === 2 ? <Pill icon="arrow-counter-clockwise">בוטל ושוחזר</Pill> : <Pill tone={b?.failed ? "warn" : "good"} icon={b?.failed ? "warning" : "check-circle"}>{b?.failed ? `בוצעו ${b.ok}, נכשלו ${b.failed}` : "בוצע"}</Pill>}</header>
      <PlanBody p={p} skip={skip} setSkip={setSkip} />
      {pend ? <div class="row"><PlanActions p={p} skip={skip} done={q.reload} /></div>
        : b?.ok > 0 && b.undone !== 2 && <div class="row"><Btn icon="arrow-counter-clockwise" onClick={() => undo(b.id).then(q.reload)}>ביטול ושחזור</Btn><Btn kind="ghost" onClick={() => go("history", { batch: b.id })}>פירוט בהיסטוריה</Btn></div>}
    </section>
  );
}

/* ---------- פלט של כלים ואוטומציות ---------- */
export function Output({ run, ro }) {
  const out = run.output || [];
  const title = run.title || out.find((o) => o.title)?.title || "פלט";
  const save = (format) => api("export", { id: run.id, title, format }).then((r) => toast("הדוח נשמר בתיקיית המסמכים", "ok", ["פתיחה", () => openFile(r.path)]), fail);
  return (
    <div class="output">
      {out.map((o, i) => (
        <section key={i}>{o.title && <h4>{o.title}{o.type === "table" && <span class="muted"> {num(o.total ?? o.rows?.length)}</span>}</h4>}
          {o.type === "table" ? <Table cols={o.columns} rows={o.rows} /> : o.type === "markdown" ? <Md t={o.text} /> : <pre dir="auto">{typeof o.text === "string" ? o.text : JSON.stringify(o.text, null, 2)}</pre>}</section>
      ))}
      {out.length > 0 && !ro && <div class="row"><Btn icon="file-html" onClick={() => save("html")}>שמירה כדוח</Btn>{out.some((o) => o.type === "table") && <Btn icon="file-xls" onClick={() => save("xlsx")}>שמירה ל-Excel</Btn>}</div>}
    </div>
  );
}
export function RunBody({ id }) {
  const q = useData("run", { id }, ["plans"]);
  return <View q={q}>{(r) => (
    <div class="runbody">
      <div class="row wrap"><RunPill s={r.status} /><span class="muted">{r.trigger}</span><span class="muted">{(r.ms / 1000).toFixed(1)} שניות</span></div>
      <p class="lead">{r.summary}</p>
      {r.plan_id && r.status === "waiting" && <PlanCard id={r.plan_id} />}
      <Output run={r} />
      {r.log?.length > 0 && <details open={r.status === "failed"}><summary>יומן והסברים ({num(r.log.length)})</summary><ul class="log">{r.log.map((l, i) => <li key={i} class={l.kind || ""}>{l.item && <b dir="auto">{base(l.item)}</b>}<span>{l.text}</span></li>)}</ul></details>}
      {r.batch_id && <Btn icon="clock-counter-clockwise" onClick={() => { store.dialogs = []; go("history", { batch: r.batch_id }); }}>הפעולות שבוצעו וביטולן</Btn>}
    </div>
  )}</View>;
}
export const showRun = (id, title) => dialog(({ close }) => <Modal title={title || "תוצאות הריצה"} wide="mid" close={close}><RunBody id={id} /></Modal>);

export function Table({ cols = [], rows = [] }) {
  const [n, setN] = useState(100);
  const [so, setSo] = useState(null);
  let r = rows;
  if (so) r = [...rows].sort((a, b) => { const x = a[so[0]], y = b[so[0]]; return so[1] * (typeof x === "number" && typeof y === "number" ? x - y : String(x ?? "").localeCompare(String(y ?? ""), "he", { numeric: true })); });
  if (!rows.length) return <p class="muted">אין שורות להצגה</p>;
  return (
    <div class="tablewrap"><table><thead><tr>{cols.map((c, i) => <th key={i}><button type="button" onClick={() => setSo(so?.[0] === i ? [i, -so[1]] : [i, 1])}>{String(c)}{so?.[0] === i && <I n={so[1] > 0 ? "caret-up" : "caret-down"} s={12} />}</button></th>)}</tr></thead>
      <tbody>{r.slice(0, n).map((x, i) => <tr key={i}>{x.map((c, k) => <td key={k} dir="auto" class={/[\\/].*[\\/]/.test(c) ? "ltr" : ""}>{c == null ? "" : typeof c === "object" ? JSON.stringify(c) : String(c)}</td>)}</tr>)}</tbody></table>
      {r.length > n && <Btn kind="ghost" onClick={() => setN(n + 500)}>הצגת שורות נוספות</Btn>}</div>
  );
}

/* Markdown בסיסי, נבנה כרכיבים ולא כ-HTML גולמי */
function inline(s) {
  return s.split(/(\*\*[^*]+\*\*|`[^`]+`)/).map((x, i) => x.startsWith("**") && x.length > 4 ? <strong key={i}>{x.slice(2, -2)}</strong> : x.startsWith("`") && x.length > 2 ? <code key={i} dir="auto">{x.slice(1, -1)}</code> : x);
}
export function Md({ t = "" }) {
  const out = [], L = t.split("\n");
  for (let i = 0; i < L.length; i++) {
    const l = L[i];
    if (l.startsWith("```")) { const c = []; while (++i < L.length && !L[i].startsWith("```")) c.push(L[i]); out.push(<pre dir="ltr">{c.join("\n")}</pre>); }
    else if (/^#{1,6} /.test(l)) out.push(<h4>{inline(l.replace(/^#+ /, ""))}</h4>);
    else if (/^\s*\|.*\|/.test(l)) {
      const r = [];
      for (; i < L.length && /^\s*\|/.test(L[i]); i++) if (!/^[\s|:-]+$/.test(L[i])) r.push(L[i].trim().replace(/^\||\|$/g, "").split("|").map((x) => x.trim()));
      i--;
      out.push(<div class="tablewrap"><table><thead><tr>{r[0].map((c) => <th>{inline(c)}</th>)}</tr></thead><tbody>{r.slice(1).map((x) => <tr>{x.map((c) => <td>{inline(c)}</td>)}</tr>)}</tbody></table></div>);
    } else if (/^\s*([-*•]|\d+[.)]) /.test(l)) {
      const num = /^\s*\d/.test(l), it = [];
      for (; i < L.length && /^\s*([-*•]|\d+[.)]) /.test(L[i]); i++) it.push([L[i].search(/\S/) > 1, L[i].replace(/^\s*([-*•]|\d+[.)]) /, "")]);
      i--;
      const T = num ? "ol" : "ul";
      out.push(<T>{it.map(([d, x]) => <li class={d ? "deep" : ""}>{inline(x)}</li>)}</T>);
    } else if (l.trim()) out.push(<p>{inline(l)}</p>);
  }
  return <div class="md" dir="auto">{out}</div>;
}

export const Toasts = () => {
  const s = useStore();
  return createPortal(<div class="toasts" role="status" aria-live="polite">{s.toasts.map((t) => (
    <div key={t.id} class={"toast " + t.kind}><I n={t.kind === "bad" ? "warning-circle" : t.kind === "info" ? "info" : "check-circle"} /><span>{t.text}</span>
      {t.action && <button type="button" onClick={() => { dismiss(t.id); t.action[1](); }}>{t.action[0]}</button>}<button type="button" class="x" aria-label="סגירה" onClick={() => dismiss(t.id)}><I n="x" s={16} /></button></div>
  ))}</div>, document.body);
};
export const originHe = (o) => ORIGIN[o] || "";
