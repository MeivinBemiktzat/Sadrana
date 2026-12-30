import { useEffect, useMemo, useRef, useState } from "preact/hooks";
import { ago, api, ask, base, CHANGE, count, date, dateTime, fail, go, hasThumb, KIND, kindHe, link, num, nFiles, OPS, parent, run, sep, size, store, thumb, toast, useData, useStore, revealText } from "../lib.js";
import { Btn, Check, confirm, dialog, Empty, Field, FileIcon, FileLine, FolderInput, I, Load, Menu, Modal, openFile, Path, pickFolder, Pill, placeIcon, prompt, propose, reveal, Select, setFileDialog, showFile, Switch, Tabs, TagInput, View } from "../ui.jsx";
import { Shelf } from "../charts.jsx";
import { asFile, toolItems } from "../filetools.jsx";
import { attach } from "../shell.jsx";

const dirDst = (d) => d.replace(/[\\/]+$/, "") + sep();
export const actions = {
  async move(v, op = "move") {
    const d = await pickFolder(parent(v[0].path), op === "move" ? "לאן להעביר?" : "לאן להעתיק?");
    if (d) return propose(`${op === "move" ? "העברת" : "העתקת"} ${count(v.length, v[0].name, "פריטים")} אל ${base(d)}`, v.map((f) => ({ op, src: f.path, dst: dirDst(d) })));
  },
  async rename(f) {
    const n = await prompt("שינוי שם", "שם חדש", f.name);
    if (n && n !== f.name) return propose(`שינוי שם: ${f.name}`, [{ op: "rename", src: f.path, dst: n }]);
  },
  trash: (v) => propose(`העברה לסל השחזור: ${count(v.length, v[0].name, "פריטים")}`, v.map((f) => ({ op: "trash", src: f.path, reason: f.why || "" }))),
  async zip(v) {
    const n = await prompt("כיווץ לקובץ ZIP", "שם הארכיון", v.length === 1 ? v[0].name.replace(/\.[^.]+$/, "") : base(parent(v[0].path)));
    if (n) return propose(`כיווץ ל־${n}.zip`, [{ op: "zip", src: "", dst: dirDst(parent(v[0].path)) + n.replace(/\.zip$/i, "") + ".zip", data: { files: v.map((f) => f.path) } }]);
  },
  unzip: (f) => propose(`חילוץ ${f.name}`, [{ op: "unzip", src: f.path, dst: dirDst(parent(f.path)) + f.name.replace(/\.[^.]+$/, "") }]),
  async tag(v) {
    const t = await prompt("תיוג", "תגיות, מופרדות בפסיק", (v[0].tags || "").split(" ").filter(Boolean).join(", "));
    if (t != null) { for (const f of v) await run("tags", { path: f.path, tags: t }); toast("התגיות נשמרו"); return true; }
  },
  async assign(v) {
    const r = await api("projects").catch(fail);
    if (!r) return;
    const p = await dialog(({ close }) => <Modal title="שיוך לפרויקט" close={() => close(null)}><div class="picker">{r.projects.map((p) => <button type="button" key={p.id} onClick={() => close(p.id)}><I n="kanban" />{p.name}</button>)}<button type="button" onClick={() => close(-1)}><I n="x" />ללא פרויקט</button></div></Modal>);
    if (p != null) return run("assign", { paths: v.map((f) => f.path), project: p === -1 ? null : p }, "השיוך עודכן");
  },
  async mkdir(path) {
    const n = await prompt("תיקייה חדשה", "שם התיקייה");
    if (n) return propose(`תיקייה חדשה: ${n}`, [{ op: "mkdir", src: "", dst: dirDst(path) + n }]);
  },
  describe: (v) => run("describe", { paths: v.filter((f) => f.kind === "image").map((f) => f.path) }, "ניתוח התמונות התחיל. התיאורים יתווספו לחיפוש"),
};
const fileMenu = (f, after) => [
  !f.dir && ["info", "פרטים וקשרים", () => showFile(f)], ["arrow-square-out", "פתיחה", () => (f.dir === true ? go("files", { path: f.path }) : openFile(f.path))], ["folder-open", revealText(), () => reveal(f.path)], "-",
  ["arrow-bend-up-left", "העברה", () => actions.move([f]).then(after)], ["copy", "העתקה", () => actions.move([f], "copy").then(after)], ["pencil-simple", "שינוי שם", () => actions.rename(f).then(after)],
  f.ext === "zip" ? ["package", "חילוץ", () => actions.unzip(f).then(after)] : ["file-zip", "כיווץ", () => actions.zip([f]).then(after)],
  ...(f.dir === true ? [] : ["-", ...toolItems([f.ext == null ? { ...asFile(f.path), ...f } : f], after), "-"]), f.dir !== true && ["tag", "תיוג", () => actions.tag([f]).then(after)], f.dir !== true && ["kanban", "שיוך לפרויקט", () => actions.assign([f]).then(after)], "-", ["trash", "לסל השחזור", () => actions.trash([f]).then(after), "danger"],
];

/* ---------- כרטיס קובץ ---------- */
const META = { artist: "אמן", album: "אלבום", title: "כותרת", track: "רצועה", year: "שנה", duration: "אורך", width: "רוחב", height: "גובה", camera: "מצלמה", taken: "צולם", pages: "עמודים", author: "מחבר", entries: "פריטים", sheets: "גיליונות", slides: "שקפים", genre: "סגנון" };
const dur = (s) => `${Math.floor(s / 60)}:${String(Math.round(s % 60)).padStart(2, "0")}`;
setFileDialog(({ path, close }) => {
  const [p, setP] = useState(path);
  const [big, setBig] = useState(false);
  const q = useData("file", { path: p }, ["files"]);
  const f = q.data;
  const after = (r) => r && close();
  const m = { ...(f?.meta || {}), ...(f?.preview?.meta || {}) };
  return (
    <Modal title={<bdi>{f?.name || base(p)}</bdi>} sub={<Path p={parent(p)} />} close={() => close()} wide="big"
      foot={f && !q.error && <><Btn kind="pri" icon="arrow-square-out" onClick={() => openFile(p)}>פתיחה</Btn><Btn icon="folder-open" onClick={() => reveal(p)}>הצגה בתיקייה</Btn><Btn icon="chats" onClick={() => { close(); attach([p]); go("chat"); }}>שאלה על הקובץ</Btn><Menu items={fileMenu(f, after).slice(4)} kind=""  >פעולות</Menu></>}>
      <View q={q}>{(f) => (
        <div class="fdlg">
          <div class="prev">
            {hasThumb(f) && f.kind === "image" ? <button type="button" class="imgbtn" onClick={() => setBig(true)} title="הגדלה"><img src={thumb(f, 900)} alt={f.caption || f.name} /></button>
              : f.preview?.text?.trim() ? <pre dir="auto" class="sel">{f.preview.text}</pre> : <div class="noprev"><FileIcon f={f} s={96} /><p class="muted">{f.preview?.error || "אין תצוגה מקדימה לסוג הקובץ הזה"}</p></div>}
            {f.caption && <p class="cap"><I n="eye" s={16} />{f.caption}</p>}
          </div>
          <div class="finfo">
            <dl><dt>סוג</dt><dd>{kindHe(f.kind)}{f.ext && <>{" "}<bdi>({f.ext})</bdi></>}</dd>{f.size != null && <><dt>גודל</dt><dd>{size(f.size)}</dd><dt>שונה</dt><dd>{dateTime(f.mtime)}</dd><dt>נוסף לאינדקס</dt><dd>{dateTime(f.first_seen)}</dd></>}
              {Object.entries(m).filter(([k, v]) => META[k] && v != null && v !== "" && typeof v !== "object").map(([k, v]) => <><dt>{META[k]}</dt><dd dir="auto">{k === "duration" ? dur(v) : String(v)}</dd></>)}
              {!f.not_indexed && <><dt>פרויקט</dt><dd>{f.project ? <><a href={link("projects", { id: f.project_id })} onClick={() => close()}>{f.project}</a>{f.project_reason && <small>{f.project_reason}</small>}</> : "ללא"} <button type="button" class="linkbtn" onClick={() => actions.assign([f]).then(q.reload)}>שינוי</button></dd></>}
              {f.keywords && <><dt>נושאים</dt><dd>{f.keywords.split(" ").filter(Boolean).slice(0, 10).join(", ")}</dd></>}</dl>
            {!f.not_indexed && <Field label="תגיות"><TagInput value={(f.tags || "").split(" ").filter(Boolean)} placeholder="הוספת תגית" set={(v) => run("tags", { path: f.path, tags: v.map((x) => x.replace(/ /g, "_")).join(" ") }).then(q.reload)} /></Field>}
            {f.private && <p class="row muted"><I n="lock" s={16} />קובץ פרטי, אינו נשלח ל-AI</p>}
            {f.not_indexed && <p class="muted">הקובץ אינו בתיקייה מאונדקסת, ולכן לא נשמר עליו מידע.</p>}
            {f.related?.length > 0 && <section><h4>קבצים קשורים</h4>{f.related.slice(0, 8).map((r) => <button type="button" class="fline" key={r.id + r.type} onClick={() => setP(r.path)}><FileIcon f={r} s={30} /><span class="grow"><b dir="auto">{r.name}</b><small class="muted">{r.reason}</small></span></button>)}<Btn kind="ghost" icon="graph" onClick={() => { close(); go("knowledge", { file: f.id }); }}>בגרף הקשרים</Btn></section>}
            {f.history?.length > 0 && <section><h4>היסטוריה ומיקומים קודמים</h4><ul class="log">{f.history.map((h, i) => <li key={i}><span>{CHANGE[h.kind]?.[0] || h.kind}{h.old_path && <Path p={h.old_path} />}</span><small class="muted">{ago(h.ts)}</small></li>)}</ul></section>}
          </div>
          {big && <Modal title={<bdi>{f.name}</bdi>} close={() => setBig(false)} wide="full"><img class="full" src={thumb(f, 1600)} alt="" /></Modal>}
        </div>
      )}</View>
    </Modal>
  );
});

/* ---------- רשימת קבצים עם בחירה ---------- */
export function FileList({ dirs = [], files, reload, view = "list", showDir, extra }) {
  const [sel, setSel] = useState(new Set());
  const [n, setN] = useState(120);
  const last = useRef(null);
  const all = useMemo(() => [...dirs, ...files], [dirs, files]);
  useEffect(() => { setSel((s) => new Set([...s].filter((p) => all.some((f) => f.path === p)))); }, [all]);
  const pick = all.filter((f) => sel.has(f.path));
  const tog = (f, e) => {
    const s = new Set(sel), i = all.indexOf(f);
    if (e?.shiftKey && last.current != null) { const [a, b] = [last.current, i].sort((x, y) => x - y); all.slice(a, b + 1).forEach((x) => s.add(x.path)); } else s.has(f.path) ? s.delete(f.path) : s.add(f.path);
    last.current = i; setSel(s);
  };
  const done = (r) => { if (r) { setSel(new Set()); reload?.(); } };
  const open = (f) => (f.dir === true ? go("files", { path: f.path }) : showFile(f));
  const real = pick.every((f) => f.dir !== true);
  const imgs = pick.filter((f) => f.kind === "image");
  return (
    <div class="files">
      {pick.length > 0 && <div class="selbar"><Check on={pick.length === all.length} set={(v) => setSel(new Set(v ? all.map((f) => f.path) : []))} title="בחירת הכול" /><b>{count(pick.length, "נבחר פריט אחד", "נבחרו")}</b><span class="muted">{size(pick.reduce((a, f) => a + (f.size || 0), 0))}</span><span class="grow" />
        <Btn icon="arrow-bend-up-left" kind="ghost" onClick={() => actions.move(pick).then(done)}>העברה</Btn><Btn icon="copy" kind="ghost" onClick={() => actions.move(pick, "copy").then(done)}>העתקה</Btn><Btn icon="trash" kind="ghost" onClick={() => actions.trash(pick).then(done)}>לסל</Btn>
        <Menu items={[["file-zip", "כיווץ", () => actions.zip(pick).then(done)], real && ["tag", "תיוג", () => actions.tag(pick).then(done)], real && ["kanban", "שיוך לפרויקט", () => actions.assign(pick).then(done)], imgs.length > 0 && store.boot.ai_ready && ["eye", "ניתוח תמונות ב-Gemini", () => actions.describe(imgs)],
          pick.length === 2 && pick.every((f) => f.dir === true) && ["columns", "השוואת התיקיות", () => go("files", { tab: "compare", a: pick[0].path, b: pick[1].path })], ["chats", "בקשה לסדרנא על הבחירה", () => { attach(pick.map((f) => f.path)); go("chat"); }], ...(real ? ["-", ...toolItems(pick, done)] : [])]} />
        <Btn icon="x" kind="ghost" title="ביטול הבחירה" onClick={() => setSel(new Set())} /></div>}
      <div class={view}>{all.slice(0, n).map((f) => (
        <div key={f.path} class={"fitem" + (sel.has(f.path) ? " on" : "")} onContextMenu={(e) => e.preventDefault()}>
          <span class="ck" onClickCapture={(e) => { if (e.shiftKey) { e.preventDefault(); e.stopPropagation(); tog(f, e); } }}><Check on={sel.has(f.path)} title={"בחירת " + f.name} set={() => tog(f)} /></span>
          <button type="button" class="fmain" onClick={(e) => (e.ctrlKey ? tog(f) : open(f))} onDblClick={() => f.dir !== true && openFile(f.path)}>
            <FileIcon f={f} s={view === "grid" ? 128 : 36} />
            <span class="grow"><b dir="auto">{f.name}</b>{extra ? <small class="muted">{extra(f)}</small> : showDir ? <Path p={parent(f.path)} /> : view === "list" && f.caption ? <small class="muted">{f.caption}</small> : null}</span>
            {view === "list" && <>{f.project && <span class="tagx" dir="auto">{f.project}</span>}<span class="c-size">{f.dir === true ? (f.files != null ? `${nFiles(f.files)}` : "") : size(f.size)}</span><span class="c-date">{ago(f.mtime)}</span></>}
          </button>
          <Menu items={fileMenu(f, done)} />
        </div>
      ))}</div>
      {all.length > n && <Btn class="more" onClick={() => setN(n + 300)}>הצגת פריטים נוספים ({num(all.length - n)})</Btn>}
    </div>
  );
}
function useView() { const [v, set] = useState(localStorage.view || "list"); return [v, <span class="seg"><button type="button" aria-pressed={v === "list"} title="רשימה" onClick={() => { localStorage.view = "list"; set("list"); }}><I n="list-bullets" s={18} /></button><button type="button" aria-pressed={v === "grid"} title="תמונות" onClick={() => { localStorage.view = "grid"; set("grid"); }}><I n="squares-four" s={18} /></button></span>]; }

/* ---------- סייר ---------- */
function Browse({ q }) {
  const path = q.path || "";
  const s = useStore();
  const d = useData("list", { path }, ["files", "ops"]);
  const [sum, setSum] = useState(false);
  const [so, setSo] = useState("name");
  const [f, setF] = useState("");
  const [view, seg] = useView();
  useEffect(() => { setF(""); }, [path]);
  const crumbs = [];
  if (path) { let p = path; while (p && crumbs.length < 12) { crumbs.unshift(p); const n = parent(p) + (/^[A-Za-z]:$/.test(parent(p)) ? "\\" : ""); if (n === p || !parent(p) || parent(p) === p) break; p = n; } }
  const cmp = { name: (a, b) => a.name.localeCompare(b.name, "he", { numeric: true }), mtime: (a, b) => b.mtime - a.mtime, size: (a, b) => (b.size || 0) - (a.size || 0), kind: (a, b) => (a.kind || "").localeCompare(b.kind || "") || a.name.localeCompare(b.name, "he") }[so];
  const files = useMemo(() => (d.data?.files || []).filter((x) => x.name.toLowerCase().includes(f.toLowerCase())).sort(cmp), [d.data, so, f]);
  const dirs = useMemo(() => (d.data?.dirs || []).filter((x) => x.name.toLowerCase().includes(f.toLowerCase())).sort(so === "mtime" ? cmp : (a, b) => a.name.localeCompare(b.name, "he", { numeric: true })), [d.data, so, f]);
  if (!path) return (
    <div class="places">{s.boot.places.map((p) => <a key={p.path} href={link("files", { path: p.path })}><I n={placeIcon(p)} s={30} /><b>{p.name}</b>{p.total ? <><span class="meter"><i class={p.free / p.total < 0.1 ? "low" : ""} style={{ width: `${(1 - p.free / p.total) * 100}%` }} /></span><small>{size(p.free)} פנויים מתוך {size(p.total)}</small></> : <Path p={p.path} />}</a>)}</div>
  );
  return (<>
    <div class="bar2"><Btn icon="arrow-up" title="לתיקייה שמעל" onClick={() => go("files", { path: d.data?.parent || "" })} />
      <div class="crumbs"><a href={link("files")}><I n="desktop-tower" s={18} title="המחשב" /></a>{crumbs.length > 4 && <><I n="caret-left" s={12} /><a href={link("files", { path: crumbs.at(-5) })} title={crumbs.at(-5)}>…</a></>}{crumbs.slice(-4).map((c) => <><I n="caret-left" s={12} /><a href={link("files", { path: c })} dir="auto">{base(c)}</a></>)}</div>
      <input class="mini" type="search" placeholder="סינון בתיקייה" value={f} onInput={(e) => setF(e.currentTarget.value)} />
      <Select value={so} set={setSo} aria-label="מיון" options={[["name", "לפי שם"], ["mtime", "לפי תאריך"], ["size", "לפי גודל"], ["kind", "לפי סוג"]]} />{seg}
      <Btn icon="folder-plus" title="תיקייה חדשה" onClick={() => actions.mkdir(path)} /><Btn icon="chart-donut" class={sum ? "on" : ""} onClick={() => setSum(!sum)}>ניתוח</Btn>
      <Menu items={[["chats", "ארגון התיקייה עם סדרנא", () => { attach([path]); go("chat", { text: "ארגן את התיקייה הזו והצג לי מה ישתנה" }); }], ["squares-four", "מפת גודל", () => go("reports", { tab: "map", path })], ["columns", "השוואה לתיקייה אחרת", () => pickFolder("", "לאיזו תיקייה להשוות?").then((b) => b && go("files", { tab: "compare", a: path, b }))], ["kanban", "הגדרה כפרויקט", () => run("project_save", { name: base(path), roots: [path] }, "הפרויקט נוצר").then((r) => r && go("projects", { id: r.id }))], ["folder-open", ({ windows: "פתיחה בסייר Windows", mac: "פתיחה ב-Finder", linux: "פתיחה במנהל הקבצים", android: "פתיחה באפליקציית הקבצים" })[store.boot.os], () => openFile(path)]]} /></div>
    {d.data && d.data.indexed === false && <div class="note"><I n="info" /><span class="grow">התיקייה אינה מאונדקסת, ולכן אינה נכללת בחיפוש ובדוחות.</span><Btn onClick={() => run("root_add", { path }, "הסריקה התחילה")}>הוספה לאינדקס</Btn></div>}
    <div class={sum ? "split" : ""}>
      <View q={d}>{() => dirs.length + files.length ? <FileList dirs={dirs} files={files} reload={d.reload} view={view} /> : <Empty icon="folder-open" title={f ? "אין פריטים שמתאימים לסינון" : "התיקייה ריקה"} />}</View>
      {sum && <Summary path={path} />}
    </div>
  </>);
}
function Summary({ path }) {
  const q = useData("folder", { path }, ["files"]);
  return <aside class="side"><View q={q}>{(d) => (<>
    <h3>ניתוח התיקייה</h3><p class="muted">{nFiles(d.totals?.files)}, {size(d.totals?.bytes)}, כולל תתי־תיקיות</p>
    {d.kinds.length > 0 && <Shelf kinds={d.kinds} />}
    {d.topics.length > 0 && <><h4>נושאים בולטים</h4><div class="chips">{d.topics.map((t) => <a key={t} href={link("files", { tab: "search", q: t, folder: path })}>{t}</a>)}</div></>}
    {d.projects.length > 0 && <><h4>פרויקטים</h4>{d.projects.map((p) => <a class="lrow" key={p.id} href={link("projects", { id: p.id })}><span>{p.name}</span><small>{num(p.files)}</small></a>)}</>}
    {d.biggest.length > 0 && <><h4>הקבצים הגדולים</h4>{d.biggest.slice(0, 5).map((f) => <FileLine key={f.path} f={f} sub={<small class="muted">{size(f.size)}</small>} />)}</>}
  </>)}</View></aside>;
}

/* ---------- חיפוש ---------- */
function SearchTab({ q }) {
  const s = useStore();
  const [t, setT] = useState(q.q || "");
  const [view, seg] = useView();
  useEffect(() => { setT(q.q || ""); }, [q.q]);
  const set = (o) => go("files", { ...q, tab: "search", ...o });
  const [lim, setLim] = useState(200);
  const saved = s.boot.saved.filter((x) => x.kind === "search");
  const save = async () => { const n = await prompt("שמירת החיפוש", "שם", q.q || "", { yes: "שמירה" }); if (n) run("saved_add", { kind: "search", name: n, data: q }, "החיפוש נשמר"); };
  const body = { text: q.q || "", natural: true, kinds: q.kind ? [q.kind] : [], folder: q.folder || null, unassigned: q.unassigned === "1", new_days: q.new ? +q.new : null, project_id: q.project ? +q.project : null, tag: q.tag || null, min_size: q.min ? q.min * 1048576 : null, sort: q.sort || (q.q ? null : "mtime"), desc: q.sort === "name" ? false : true, limit: lim };
  const d = useData("search", body, ["files", "ops"]);
  const pr = useData("projects", {}, []);
  return (<>
    <form class="bar2" onSubmit={(e) => { e.preventDefault(); set({ q: t }); }}>
      <div class="search in"><I n="magnifying-glass" /><input value={t} autofocus placeholder="למשל: חשבוניות מהשנה, תמונות עם לוגו כחול, מצגות על תקציב" onInput={(e) => setT(e.currentTarget.value)} /></div><Btn kind="pri" type="submit">חיפוש</Btn><Btn icon="bookmark-simple" title="שמירת החיפוש" disabled={!Object.entries(q).some(([k, v]) => v && k !== "tab")} onClick={save} />{seg}
    </form>
    {saved.length > 0 && <div class="chips">{saved.map((x) => <span class="chip" key={x.id}><I n="bookmark-simple" s={16} /><a href={link("files", { ...x.data, tab: "search" })} dir="auto">{x.name}</a><button type="button" aria-label="הסרה" title="הסרה" onClick={() => run("saved_delete", { id: x.id })}><I n="x" s={12} /></button></span>)}</div>}
    <div class="filters">
      <Select value={q.kind} set={(kind) => set({ kind })} aria-label="סוג" options={[["", "כל הסוגים"], ...s.boot.kinds.map((k) => [k.id, k.label])]} />
      <Select value={q.new} set={(v) => set({ new: v })} aria-label="חדשים" options={[["", "מכל הזמנים"], ["1", "נוספו ביממה האחרונה"], ["7", "נוספו השבוע"], ["30", "נוספו החודש"]]} />
      <Select value={q.min} set={(min) => set({ min })} aria-label="גודל" options={[["", "כל הגדלים"], ["10", "מעל 10MB"], ["100", "מעל 100MB"], ["1000", "מעל 1GB"]]} />
      <Select value={q.project} set={(project) => set({ project })} aria-label="פרויקט" options={[["", "כל הפרויקטים"], ...(pr.data?.projects || []).map((p) => [String(p.id), p.name])]} />
      <Select value={q.sort} set={(sort) => set({ sort })} aria-label="מיון" options={[["", "לפי התאמה"], ["mtime", "שונו לאחרונה"], ["first_seen", "נוספו לאחרונה"], ["size", "הגדולים תחילה"], ["name", "לפי שם"]]} />
      <Check on={q.unassigned === "1"} set={(v) => set({ unassigned: v ? "1" : "" })}>ללא פרויקט</Check>
      {q.folder && <button type="button" class="chip" onClick={() => set({ folder: "" })}><I n="folder-simple" s={16} />{base(q.folder)}<I n="x" s={12} /></button>}{q.tag && <button type="button" class="chip" onClick={() => set({ tag: "" })}><I n="tag" s={16} />{q.tag}<I n="x" s={12} /></button>}
    </div>
    <View q={d}>{(r) => (<>
      <div class="found"><b>{count(r.total, "תוצאה אחת", "תוצאות")}</b>{r.total > 0 && <span class="muted">{size(r.bytes)}</span>}{r.understood?.map((u) => <Pill key={u} tone="info">{u}</Pill>)}{r.corrected && <span>מוצגות תוצאות עבור <b>{r.corrected}</b></span>}{r.mode === "partial" && <span class="muted">אין קובץ שמכיל את כל המילים. מוצגות התאמות חלקיות.</span>}</div>
      {r.items.length ? <FileList files={r.items} reload={d.reload} view={view} showDir /> : <Empty icon="magnifying-glass" title="לא נמצאו קבצים" text={s.boot.roots.length ? "נסו מילים אחרות או פחות מסננים. סדרנא מחפשת בשם, בתוכן, בתגיות ובתיאורי תמונות." : "עדיין לא נבחרו תיקיות לאינדקס."}>{q.q && <Btn icon="chats" onClick={() => ask("מצא לי " + q.q)}>חיפוש עם סדרנא</Btn>}</Empty>}
      {r.total > lim && r.items.length >= lim && <Btn class="more" onClick={() => setLim(lim + 400)}>טעינת תוצאות נוספות</Btn>}
    </>)}</View>
  </>);
}

/* ---------- כפילויות ---------- */
function Dups() {
  const s = useStore();
  const d = useData("dups", {}, ["job", "ops"]);
  const [drop, setDrop] = useState(null);
  const groups = d.data?.groups || [];
  const def = () => new Set(groups.flatMap((g) => g.files.filter((f) => !f.keep).map((f) => f.path)));
  const sel = drop || new Set();
  const busy = !!s.progress.dups;
  const chosen = groups.flatMap((g) => g.files.filter((f) => sel.has(f.path)).map((f) => ({ ...f, why: `עותק זהה של ${(g.files.find((x) => !sel.has(x.path)) || {}).path || ""}` })));
  const tog = (g, f) => { const n = new Set(sel); if (n.has(f.path)) n.delete(f.path); else if (g.files.filter((x) => !n.has(x.path)).length === 1) return toast("יש להשאיר לפחות עותק אחד בכל קבוצה", "info"); else n.add(f.path); setDrop(n); };
  return <View q={d}>{({ totals: t }) => (<>
    <div class="lead2"><div class="grow">{t.scanned ? <><b>{count(t.files, "עותק מיותר אחד", "עותקים מיותרים")}</b> תופסים {size(t.bytes)}. <span class="muted">בדיקה אחרונה: {ago(t.scanned)}</span></> : "הבדיקה משווה את תוכן הקבצים עצמו, ולא רק שם וגודל. היא מתבצעת כולה במחשב."}</div>
      {groups.length > 0 && <Btn icon="check-square" onClick={() => setDrop(def())}>סימון לפי ההמלצה</Btn>}<Btn icon="arrow-clockwise" kind={t.scanned ? "" : "pri"} busy={busy} onClick={() => run("dups_scan")}>{t.scanned ? "בדיקה מחדש" : "איתור כפילויות"}</Btn></div>
    {chosen.length > 0 && <div class="selbar"><b>סומנו {count(chosen.length, "עותק אחד", "עותקים")}</b><span class="muted">יתפנו {size(chosen.reduce((a, f) => a + f.size, 0))}</span><span class="grow" /><Btn kind="pri" icon="trash" onClick={() => actions.trash(chosen).then((r) => r && (setDrop(null), d.reload()))}>העברה לסל השחזור</Btn><Btn kind="ghost" onClick={() => setDrop(null)}>ניקוי הסימון</Btn></div>}
    {t.scanned && !groups.length && <Empty icon="check-circle" title="אין קבצים כפולים" text="כל הקבצים באינדקס ייחודיים." />}
    {groups.map((g) => <section class="group" key={g.files[0].path}><header><FileIcon f={g.files[0]} /><b dir="auto" class="grow">{g.files[0].name}</b><span class="muted">{num(g.count)} עותקים, {size(g.size)} כל אחד</span></header>
      {g.files.map((f) => <div class={"lrow" + (sel.has(f.path) ? " del" : "")} key={f.path}><Check on={sel.has(f.path)} title="סימון להסרה" set={() => tog(g, f)} /><Path p={f.path} c="grow" />{f.keep && <Pill tone="good" icon="star">מומלץ להשאיר</Pill>}<span class="muted nowrap">{date(f.mtime)}</span><Btn icon="folder-open" kind="ghost" title="הצגה בתיקייה" onClick={() => reveal(f.path)} /></div>)}</section>)}
  </>)}</View>;
}
function Similar() {
  const s = useStore();
  const v = useData("versions", {}, ["files", "ops"]), im = useData("similar_images", {}, ["job", "ops"]);
  return (<>
    <h2>גרסאות של אותו קובץ</h2>
    <View q={v}>{(g) => g.length ? g.map((x) => <section class="group" key={x.files[0].path}><header><FileIcon f={x.files[0]} /><b dir="auto" class="grow">{x.files[0].name}</b><span class="muted">{num(x.count)} גרסאות</span></header><FileList files={x.files} showDir reload={v.reload} /></section>) : <p class="muted">לא נמצאו קבצים שנראים כגרסאות של אותו מסמך.</p>}</View>
    <h2>תמונות דומות</h2>
    <View q={im}>{(g) => g.length ? g.map((x) => <section class="group" key={x.files[0].path}><FileList files={x.files} view="grid" reload={im.reload} /></section>) : <p class="muted">לא נמצאו תמונות דומות. ההשוואה מתבצעת לאחר שהאינדקס קורא את התמונות.</p>}</View>
  </>);
}
function Unneeded() {
  const d = useData("unneeded", {}, ["files", "ops"]);
  return <View q={d}>{(v) => v.length ? <><p class="muted">{nFiles(v.length)}, {size(v.reduce((a, f) => a + f.size, 0))}. ליד כל קובץ מופיעה הסיבה. דבר לא מוסר ללא בחירה ואישור.</p><FileList files={v} reload={d.reload} extra={(f) => f.why} /></> : <Empty icon="sparkle" title="לא נמצאו קבצים מיותרים" text="נבדקו קובצי התקנה ישנים, קבצים ריקים, קובצי גיבוי זמניים וארכיונים שכבר חולצו." />}</View>;
}
function Compare({ q }) {
  const [a, setA] = useState(q.a || ""), [b, setB] = useState(q.b || "");
  const [r, setR] = useState(null), [tab, setTab] = useState("only_a"), [sel, setSel] = useState(new Set());
  const go1 = () => api("compare", { a, b }).then((x) => { setR(x); setSel(new Set()); setTab(x.different.length ? "different" : x.only_a.length ? "only_a" : "only_b"); }, fail);
  useEffect(() => { if (q.a && q.b) { setA(q.a); setB(q.b); api("compare", { a: q.a, b: q.b }).then((x) => { setR(x); setTab(x.different.length ? "different" : x.only_a.length ? "only_a" : "only_b"); }, fail); } }, [q.a, q.b]);
  const rows = r?.[tab] || [];
  const sync = (from, to) => {
    const v = rows.filter((x) => sel.has(x.rel));
    const S = sep();
    return propose(`השלמת ${count(v.length, "קובץ", "קבצים")} אל ${base(to)}`, v.map((x) => ({ op: "copy", src: tab === "different" ? (from === "a" ? x.path : x.other) : x.path, dst: to.replace(/[\\/]+$/, "") + S + x.rel, reason: "קיים רק בתיקייה השנייה או שונה ממנה" }))).then((p) => p && go1());
  };
  return (<>
    <div class="cmp"><Field label="תיקייה ראשונה"><FolderInput value={a} set={setA} /></Field><Btn icon="arrows-left-right" title="החלפה" onClick={() => { setA(b); setB(a); }} /><Field label="תיקייה שנייה"><FolderInput value={b} set={setB} /></Field><Btn kind="pri" disabled={!a || !b} onClick={go1}>השוואה</Btn></div>
    {r && <><p>{nFiles(r.same)} זהים בשתי התיקיות.</p>
      <Tabs value={tab} set={(t) => { setTab(t); setSel(new Set()); }} items={[["different", "שונים", r.different.length], ["only_a", "רק בראשונה", r.only_a.length], ["only_b", "רק בשנייה", r.only_b.length]]} />
      {rows.length ? <><div class="selbar"><Check on={sel.size === rows.length} set={(v) => setSel(new Set(v ? rows.map((x) => x.rel) : []))}>בחירת הכול</Check><span class="grow" />{tab !== "only_b" && <Btn icon="copy" disabled={!sel.size} onClick={() => sync("a", r.b)}>העתקה לשנייה</Btn>}{tab !== "only_a" && <Btn icon="copy" disabled={!sel.size} onClick={() => sync("b", r.a)}>העתקה לראשונה</Btn>}</div>
        {rows.slice(0, 500).map((x) => <div class="lrow" key={x.rel}><Check on={sel.has(x.rel)} title="בחירה" set={(v) => { const n = new Set(sel); v ? n.add(x.rel) : n.delete(x.rel); setSel(n); }} /><Path p={x.rel} c="grow" />{x.newer && <Pill>{x.newer === "a" ? "חדש יותר בראשונה" : "חדש יותר בשנייה"}</Pill>}<span class="muted nowrap">{x.size_b != null ? `${size(x.size)} / ${size(x.size_b)}` : size(x.size)}</span><span class="muted nowrap">{date(x.mtime)}</span></div>)}</> : <p class="muted pad">אין פריטים בקבוצה הזו</p>}</>}
  </>);
}

const SK = { id: "מספר זהות", card: "כרטיס אשראי", password: "סיסמה", bank: "פרטי חשבון בנק", key: "מפתח גישה", passport: "דרכון" };
function Sensitive() {
  const s = useStore();
  const d = useData("sensitive", {}, ["job", "files"]);
  const [sel, setSel] = useState(new Set()), [all, setAll] = useState(false);
  const busy = !!s.progress.sensitive;
  const scan = () => run("sensitive_scan");
  const priv = (p, on = true) => run("private", { paths: p, on }, on ? "סומן כפרטי, ולא יישלח ל-AI" : "הסימון הפרטי הוסר").then(() => { setSel(new Set()); d.reload(); });
  return <View q={d}>{(r) => {
    const open = r.items.filter((f) => !f.private && !f.ignored), v = all ? r.items : open;
    return (<>
      <div class="lead2"><div class="grow">{r.scanned ? <><b>{count(open.length, "קובץ אחד שכדאי לבדוק", "קבצים שכדאי לבדוק")}</b> <span class="muted">בדיקה אחרונה: {ago(r.scanned)}</span></> : "איתור קבצים שיש בהם מספרי זהות, כרטיסי אשראי, סיסמאות או מפתחות. הבדיקה מתבצעת כולה במחשב, ודבר לא נשלח."}</div><Btn icon="shield-check" kind={r.scanned ? "" : "pri"} busy={busy} onClick={scan}>{r.scanned ? "בדיקה מחדש" : "התחלת הבדיקה"}</Btn></div>
      <div class="set"><div class="grow"><b>בדיקה אוטומטית של קבצים חדשים</b><p>כל קובץ שנכנס לאינדקס ייבדק במחשב</p></div><Switch on={s.boot.settings.sensitive_scan === true} label="בדיקה אוטומטית" set={(value) => run("setting", { key: "sensitive_scan", value })} /></div>
      {r.items.length > open.length && <Check on={all} set={setAll}>להציג גם קבצים שכבר טופלו</Check>}
      {sel.size > 0 && <div class="selbar"><b>{count(sel.size, "נבחר קובץ אחד", "נבחרו")}</b><span class="grow" /><Btn kind="pri" icon="lock" onClick={() => priv([...sel])}>סימון כפרטי</Btn><Btn kind="ghost" onClick={() => run("sensitive_ignore", { paths: [...sel] }).then(() => { setSel(new Set()); d.reload(); })}>זה בסדר, להתעלם</Btn></div>}
      {v.length > 0 && <div class="block">{v.map((f) => <div class="lrow" key={f.path}><Check on={sel.has(f.path)} title="בחירה" set={(on) => { const n = new Set(sel); on ? n.add(f.path) : n.delete(f.path); setSel(n); }} /><button type="button" class="fmain" onClick={() => showFile(f)}><FileIcon f={f} /><span class="grow"><b dir="auto">{f.name}</b><Path p={parent(f.path)} /></span></button>{f.kinds.map((k) => <Pill key={k} tone="warn">{SK[k] || k}</Pill>)}{f.private ? <Btn icon="lock-open" kind="ghost" title="הסרת הסימון הפרטי" onClick={() => priv([f.path], false)} /> : <Btn icon="lock" onClick={() => priv([f.path])}>פרטי</Btn>}</div>)}</div>}
      {r.scanned && !v.length && <Empty icon="shield-check" title="אין קבצים שממתינים לטיפול" text="קובץ שסומן כפרטי לא נשלח ל-AI, גם לא שמו." />}
    </>);
  }}</View>;
}

const TABS = [["", "סייר"], ["search", "חיפוש"], ["dups", "כפילויות"], ["similar", "גרסאות ודמיון"], ["unneeded", "לא נחוצים"], ["sensitive", "מידע רגיש"], ["compare", "השוואה"]];
export default function Files({ q }) {
  const t = q.tab || "";
  const P = { "": Browse, search: SearchTab, dups: Dups, similar: Similar, unneeded: Unneeded, sensitive: Sensitive, compare: Compare }[t] || Browse;
  return <div class="page"><div class="head"><h1>קבצים</h1></div><Tabs items={TABS} value={t} set={(x) => go("files", x ? { tab: x } : {})} /><P q={q} /></div>;
}
