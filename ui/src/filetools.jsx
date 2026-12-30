import { useEffect, useState } from "preact/hooks";
import { PDF, api, base, copyText, count, fail, go, job, nFiles, num, on, parent, run, sep, store, toast } from "./lib.js";
import { Btn, Check, dialog, Field, FolderInput, I, Load, Modal, openFile, Path, prompt, reviewPlan, Select, Table, TagInput, undo } from "./ui.jsx";

const IMG = /^(jpe?g|png|gif|webp|bmp|tiff?)$/;
export const isPdf = (f) => f.ext === "pdf";
export const isImg = (f) => IMG.test(f.ext || "");
export const isMedia = (f) => isPdf(f) || isImg(f) || f.kind === "audio";
export const asFile = (path) => { const name = base(path), ext = (name.match(/\.([^.]+)$/)?.[1] || "").toLowerCase(); return { path, name, ext, kind: IMG.test(ext) ? "image" : /^(mp3|wav|m4a|ogg|flac|aac|opus)$/.test(ext) ? "audio" : "" }; };
const slash = (d) => d.replace(/[\\/]+$/, "") + sep();
const stem = (n) => n.replace(/\.[^.]+$/, "");

/* יצירת קבצים חדשים מקובץ קיים. המקור אינו משתנה, ולכן אין צורך באישור נוסף */
const why = (e) => String(e?.error || e || "הפעולה נכשלה").replace(/^(.+?): \1: /, "$1: ");
async function make(title, ops) {
  const r = await job("make", { title, ops });
  if (!r.ok) throw new Error(why(r.errors[0]));
  const f = r.files[0]?.path;
  toast(count(r.ok, `נוצר: ${base(f)}`, "קבצים נוצרו"), "ok", r.ok === 1 ? ["פתיחה", () => openFile(f)] : ["ביטול הפעולה", () => undo(r.batch)]);
  if (r.errors.length) toast(`${nFiles(r.errors.length)} לא טופלו: ${why(r.errors[0])}`, "bad");
  return r;
}
const Busy = ({ name, text }) => {
  const [p, set] = useState(null);
  useEffect(() => on("progress", (d) => d.name === name && set(d)), []);
  return <div class="think pad"><I n="circle-notch" c="spin" s={18} />{text}{p?.total > 1 && <span class="muted">{num(p.done)} מתוך {num(p.total)}</span>}</div>;
};

/* ---------- PDF ---------- */
const HINT = { merge: "הקבצים יחוברו לפי הסדר שכאן", split: "כל עמוד יישמר כקובץ נפרד, בתיקייה חדשה", extract: "קובץ חדש שמכיל רק את העמודים שתבחרו", remove: "קובץ חדש בלי העמודים שתבחרו", rotate: "עותק מסובב", compress: "התמונות שבתוך הקובץ מוקטנות. מתאים בעיקר לקבצים סרוקים", images: "כל תמונה תהפוך לעמוד" };
export const pdfTool = (files, act) => dialog(({ close }) => {
  const img = !files.some(isPdf);
  const acts = img ? ["images"] : files.length > 1 ? ["merge", "compress", "rotate"] : ["extract", "remove", "split", "rotate", "compress"];
  const [a, setA] = useState(act || acts[0]), [v, setV] = useState(files.filter(img ? isImg : isPdf)), [pg, setPg] = useState(""), [deg, setDeg] = useState("90"), [q, setQ] = useState("normal"), [n, setN] = useState(null), [busy, setBusy] = useState(false);
  useEffect(() => { if (v.length === 1 && !img) api("pdf_pages", { path: v[0].path }).then((r) => setN(r.pages), fail); }, []);
  const mv = (i, d) => { const x = [...v]; [x[i], x[i + d]] = [x[i + d], x[i]]; setV(x); };
  const joint = a === "merge" || a === "images";
  const sel = ["extract", "remove", "rotate"].includes(a);
  const go1 = () => {
    setBusy(true);
    const data = { action: a, pages: sel ? pg : "", degrees: +deg, quality: q };
    const ops = joint ? [{ op: "pdf", src: "", dst: slash(parent(v[0].path)) + (v.length > 1 ? `${base(parent(v[0].path))} – מאוחד.pdf` : stem(v[0].name) + ".pdf"), data: { ...data, files: v.map((f) => f.path) } }] : v.map((f) => ({ op: "pdf", src: f.path, dst: "", data }));
    return make(`${PDF[a]}: ${count(v.length, v[0].name, "קבצים")}`, ops).then(close, (e) => { fail(e); setBusy(false); });
  };
  return (
    <Modal title="כלי PDF" sub={v.length === 1 ? <>{v[0].name}{n ? <>, {count(n, "עמוד אחד", "עמודים")}</> : ""}</> : nFiles(v.length)} close={() => close(null)} foot={<><Btn kind="pri" busy={busy} disabled={((a === "extract" || a === "remove") && !pg.trim()) || (a === "merge" && v.length < 2)} onClick={go1}>יצירת קובץ חדש</Btn><Btn onClick={() => close(null)}>ביטול</Btn></>}>
      {acts.length > 1 && <div class="chips">{acts.map((x) => <button type="button" key={x} aria-pressed={a === x} onClick={() => setA(x)}>{PDF[x]}</button>)}</div>}
      <p class="muted">{HINT[a]}. הקובץ המקורי לא משתנה.</p>
      {sel && <Field label="עמודים" hint={a === "rotate" ? "ריק: כל העמודים" : "למשל 1-3, 5"}><input dir="ltr" value={pg} placeholder="1-3, 5" onInput={(e) => setPg(e.currentTarget.value)} /></Field>}
      {a === "rotate" && <Field label="כיוון"><Select value={deg} set={setDeg} options={[["90", "רבע סיבוב עם כיוון השעון"], ["180", "חצי סיבוב"], ["270", "רבע סיבוב נגד כיוון השעון"]]} /></Field>}
      {a === "compress" && <Field label="איכות"><Select value={q} set={setQ} options={[["normal", "מאוזנת, מתאימה להדפסה"], ["small", "הקובץ הקטן ביותר"]]} /></Field>}
      {joint && v.length > 1 && <div>{v.map((f, i) => <div class="lrow" key={f.path}><b class="muted">{i + 1}</b><span class="grow" dir="auto">{f.name}</span><Btn icon="arrow-up" kind="ghost sm" title="העלאה" disabled={!i} onClick={() => mv(i, -1)} /><Btn icon="arrow-down" kind="ghost sm" title="הורדה" disabled={i === v.length - 1} onClick={() => mv(i, 1)} /><Btn icon="x" kind="ghost sm" title="הסרה" onClick={() => setV(v.filter((x) => x !== f))} /></div>)}</div>}
      {busy && <Busy name="make" text="הקובץ בהכנה" />}
    </Modal>
  );
});

/* ---------- תמונות ---------- */
export const convertTool = (files) => dialog(({ close }) => {
  const v = files.filter(isImg);
  const [f, setF] = useState("jpg"), [side, setSide] = useState(""), [q, setQ] = useState(88), [dst, setDst] = useState(""), [busy, setBusy] = useState(false);
  const go1 = () => {
    setBusy(true);
    return make(`המרה ל־${f.toUpperCase()}: ${count(v.length, v[0].name, "תמונות")}`, v.map((x) => ({ op: "convert", src: x.path, dst: slash(dst || parent(x.path)) + stem(x.name) + (x.ext === f && !dst ? " – מוקטן" : "") + "." + f, data: { side: +side || 0, quality: +q } }))).then(close, (e) => { fail(e); setBusy(false); });
  };
  return (
    <Modal title="המרה ושינוי גודל" sub={count(v.length, v[0]?.name, "תמונות")} close={() => close(null)} foot={<><Btn kind="pri" busy={busy} onClick={go1}>יצירת עותקים</Btn><Btn onClick={() => close(null)}>ביטול</Btn></>}>
      <div class="field"><span class="lbl">פורמט</span><div class="chips">{["jpg", "png", "webp", "bmp", "gif", "pdf"].map((x) => <button type="button" key={x} aria-pressed={f === x} onClick={() => setF(x)}>{x.toUpperCase()}</button>)}</div></div>
      {f !== "pdf" && <Field label="גודל"><Select value={side} set={setSide} options={[["", "ללא שינוי"], ["3000", "עד 3000 פיקסלים בצלע הארוכה"], ["1920", "עד 1920 פיקסלים, למסך מלא"], ["1280", "עד 1280 פיקסלים, לדואר"], ["640", "עד 640 פיקסלים, קטן"]]} /></Field>}
      {f === "jpg" && <Field label="איכות"><Select value={q} set={setQ} options={[["95", "גבוהה מאוד"], ["88", "גבוהה"], ["72", "בינונית, קובץ קטן"]]} /></Field>}
      <Field label="תיקיית יעד" hint="ריק: ליד הקובץ המקורי"><FolderInput value={dst} set={setDst} placeholder="" /></Field>
    </Modal>
  );
});

/* ---------- תוכן ---------- */
const needAi = () => { if (store.boot.ai_ready) return true; if (store.boot.local.on) { toast("המודל המקומי אינו זמין. בדקו אותו בהגדרות", "info", ["הגדרות", () => go("settings", { tab: "ai" })]); return false; } toast("הפעולה הזו דורשת חיבור ל-Gemini", "info", ["חיבור", () => go("settings", { tab: "ai" })]); return false; };
const waitDlg = (title, name, text, p) => { dialog(({ close }) => { useEffect(() => { p.finally(() => close()).catch(() => {}); }, []); return <Modal title={title} close={() => close()}><Busy name={name} text={text} /><p class="muted">אפשר לסגור את החלון. העבודה תימשך ברקע.</p></Modal>; }); return p; };
export async function smartRename(files) {
  if (!needAi()) return;
  const v = files.slice(0, 60);
  const style = await prompt("שמות לפי התוכן", "הנחיה לסגנון השמות", store.styl || "שם קצר וברור, עם תאריך בתחילתו אם מופיע במסמך", { hint: `Gemini יקרא ${count(v.length, "קובץ אחד", "קבצים")} ויציע שמות. דבר לא ישתנה בלי אישורכם.`, yes: "הצעת שמות" });
  if (!style) return;
  store.styl = style;
  try { const r = await waitDlg("שמות לפי התוכן", "smart_rename", "Gemini קורא את הקבצים", job("smart_rename", { paths: v.map((f) => f.path), style })); return r && (await reviewPlan(await api("plan", { id: r.plan }))); } catch (e) { fail(e); }
}
export async function readText(files) {
  const local = store.boot.settings.ocr_engine === "local" && store.boot.ocr_local && files.every((f) => f.kind !== "audio");
  if (!local && !needAi()) return;
  try {
    const r = await waitDlg("קריאת טקסט", "read_text", "הטקסט נקרא מהקבצים", job("read_text", { paths: files.map((f) => f.path) }));
    await dialog(({ close }) => (
      <Modal title="הטקסט שנקרא" sub="הטקסט נשמר במחשב, ומעכשיו אפשר למצוא את הקובץ לפיו בחיפוש" wide="mid" close={() => close()} foot={<><Btn kind="pri" icon="copy" onClick={() => copyText(r.items.map((x) => x.text).join("\n\n")).then(() => toast("הועתק"), () => toast("ההעתקה נכשלה", "bad"))}>העתקה</Btn><Btn onClick={() => close()}>סגירה</Btn></>}>
        {r.items.map((x) => <section key={x.path}>{r.items.length > 1 && <h4 dir="auto">{base(x.path)}</h4>}{x.text ? <pre class="sel" dir="auto">{x.text}</pre> : <p class="muted">לא נמצא טקסט בקובץ</p>}</section>)}
        {r.errors.map((x) => <p class="t-bad" key={x.path}><bdi>{base(x.path)}</bdi>: {x.error}</p>)}
      </Modal>
    ));
    return true;
  } catch (e) { fail(e); }
}
export const extractTable = (files) => needAi() && dialog(({ close }) => {
  const v = files.slice(0, 60);
  const [f, setF] = useState(["תאריך", "ספק", "סכום"]), [r, setR] = useState(null), [busy, setBusy] = useState(false);
  const go1 = () => { setBusy(true); return job("table", { paths: v.map((x) => x.path), fields: f }).then(setR, fail).finally(() => setBusy(false)); };
  const save = (format) => api("table_save", { title: r.title, table: r, format }).then((x) => toast("הטבלה נשמרה בתיקיית המסמכים", "ok", ["פתיחה", () => openFile(x.path)]), fail);
  return (
    <Modal title="חילוץ נתונים לטבלה" sub={nFiles(v.length)} wide={r ? "big" : "mid"} close={() => close(null)} foot={r ? <><Btn kind="pri" icon="file-xls" onClick={() => save("xlsx")}>שמירה ל-Excel</Btn><Btn icon="file-csv" onClick={() => save("csv")}>CSV</Btn><Btn onClick={() => setR(null)}>שינוי השדות</Btn></> : <><Btn kind="pri" busy={busy} disabled={!f.length} onClick={go1}>חילוץ</Btn><Btn onClick={() => close(null)}>ביטול</Btn></>}>
      {r ? <><Table cols={r.columns} rows={r.rows} />{r.skipped > 0 && <p class="muted">{nFiles(r.skipped)} פרטיים או ללא תוכן לא נכללו</p>}<p class="muted">הנתונים חולצו אוטומטית. מומלץ לבדוק סכומים ותאריכים מול המקור.</p></>
        : <><Field label="אילו נתונים לחלץ מכל מסמך?" hint="למשל: סכום, תאריך, ספק, מספר חשבונית"><TagInput value={f} set={setF} placeholder="הוספת שדה" /></Field>{busy && <Busy name="table" text="Gemini קורא את המסמכים" />}</>}
    </Modal>
  );
});
export const setPrivate = (files, on) => run("private", { paths: files.map((f) => f.path), on }, on ? "סומן כפרטי, ולא יישלח ל-AI" : "הסימון הפרטי הוסר");

/** פעולות לפי סוג הקובץ, לתפריטים. */
export function toolItems(v, after) {
  const pdf = v.every(isPdf), img = v.every(isImg), ai = store.boot.ai_ready;
  const t = (f) => () => Promise.resolve(f()).then((r) => r && after?.(r));
  return [
    pdf && ["file-pdf", "כלי PDF", t(() => pdfTool(v))], img && ["image-square", "המרה ושינוי גודל", t(() => convertTool(v))], img && ["file-pdf", "יצירת PDF מהתמונות", t(() => pdfTool(v))],
    v.every(isMedia) && (ai || store.boot.ocr_local) && ["scan", v.every((f) => f.kind === "audio") ? "תמלול" : "קריאת טקסט", t(() => readText(v))],
    ai && ["magic-wand", "שם לפי התוכן", t(() => smartRename(v))], ai && ["table", "חילוץ נתונים לטבלה", t(() => extractTable(v))],
    v[0].private ? ["lock-open", "הסרת הסימון הפרטי", t(() => setPrivate(v, false))] : ["lock", "סימון כפרטי", t(() => setPrivate(v, true))],
  ];
}
export const toolsDialog = (v) => dialog(({ close }) => (
  <Modal title="פעולות על הקובץ" sub={v.length === 1 ? v[0].name : nFiles(v.length)} close={() => close()}><div class="picker">{toolItems(v).filter(Boolean).map(([i, n, f]) => <button type="button" key={n} onClick={() => { close(); f(); }}><I n={i} />{n}</button>)}</div></Modal>
));
