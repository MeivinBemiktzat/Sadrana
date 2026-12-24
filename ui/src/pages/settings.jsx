import { useState } from "preact/hooks";
import { ago, api, fail, go, num, nFiles, reboot, run, size, store, toast, useStore } from "../lib.js";
import { Btn, confirm, Field, FolderList, Head, I, Path, pickFolder, Pill, reveal, Switch, Tabs } from "../ui.jsx";

const set = (key, value, t) => run("setting", { key, value }, t).then(reboot);
const KEY_URL = "https://aistudio.google.com/apikey";
const copy = (t) => navigator.clipboard.writeText(t).then(() => toast("הכתובת הועתקה. הדביקו אותה בשורת הכתובת של הדפדפן"), () => toast("לא ניתן להעתיק. סמנו את הכתובת והעתיקו עם Ctrl+C", "bad"));
function KeyGuide({ open }) {
  return (
    <details class="keyguide" open={open}><summary>איך מקבלים מפתח? זה חינם ולוקח כדקה</summary>
      <ol>
        <li>פותחים את העמוד של Google AI Studio ונכנסים עם חשבון Google.</li>
        <li>לוחצים על <bdi>Create API key</bdi>. אם מופיעה בקשה לאשר תנאים או לבחור פרויקט, מאשרים וממשיכים.</li>
        <li>לוחצים על סמל ההעתקה שליד המפתח.</li>
        <li>חוזרים לכאן, מדביקים בשדה "מפתח API" ולוחצים על "בדיקה ושמירה".</li>
      </ol>
      <div class="row wrap"><Btn icon="arrow-square-out" onClick={() => run("url", { url: KEY_URL })}>פתיחת Google AI Studio</Btn><Btn icon="copy" onClick={() => copy(KEY_URL)}>העתקת הכתובת</Btn><code class="sel" dir="ltr">{KEY_URL}</code></div>
      <p class="muted">המפתח אישי, ואין למסור אותו לאחרים. במפתח חינמי Google רשאית להשתמש במידע שנשלח לשיפור שירותיה.</p>
    </details>
  );
}
export function KeyBox({ done }) {
  const s = useStore();
  const [k, setK] = useState(""), [show, setShow] = useState(false), [err, setErr] = useState("");
  const save = () => { setErr(""); return api("set_key", { key: k.trim() }).then(async (r) => { setK(""); await reboot(); toast(r.models != null ? `החיבור תקין. נמצאו ${num(r.models)} מודלי שפה` : "המפתח נשמר"); done?.(); }, (e) => setErr(e.message)); };
  const del = async () => { if (await confirm("ניתוק מ-Gemini", "המפתח יימחק מהמחשב. חיפוש, פעולות ואוטומציות מקומיות ימשיכו לפעול.", "ניתוק", true)) { await run("set_key", { key: "" }, "המפתח הוסר"); reboot(); } };
  return (
    <form class="keybox" onSubmit={(e) => { e.preventDefault(); if (k.trim()) save(); }}>
      {s.boot.has_key && <p class="row t-good"><I n="check-circle" /><span class="grow">מפתח שמור במחשב, מוצפן לחשבון Windows שלכם</span><Btn icon="plugs" kind="ghost" onClick={del}>ניתוק</Btn></p>}
      <Field label={s.boot.has_key ? "החלפת מפתח" : "מפתח API"}><div class="folderin"><input dir="ltr" type={show ? "text" : "password"} autocomplete="off" spellcheck={false} value={k} onInput={(e) => setK(e.currentTarget.value)} /><Btn icon={show ? "eye-slash" : "eye"} title={show ? "הסתרה" : "הצגה"} onClick={() => setShow(!show)} /><Btn kind="pri" disabled={!k.trim()} onClick={save}>בדיקה ושמירה</Btn></div></Field>
      {err && <p class="t-bad row"><I n="warning-circle" />{err}</p>}
      <KeyGuide open={!s.boot.has_key} />
    </form>
  );
}
const MS = { available: ["זמין", "good", "check-circle"], limited: ["מוגבל כעת", "warn", "warning"], blocked: ["לא זמין", "bad", "prohibit"], unknown: ["טרם נבדק", "mute", "question"] };
function Models() {
  const s = useStore();
  const m = s.boot.models;
  const probe = (id) => api("model_probe", { model: id }).then(() => toast("המודל זמין"), fail);
  return (<>
    <div class="blockhead"><h2>מודלים</h2><span class="row"><small class="muted">{m.ts ? `עודכן ${ago(m.ts)}` : ""}</small><Btn icon="arrow-clockwise" onClick={() => run("models_refresh")}>רענון</Btn></span></div>
    <p class="muted">הרשימה מתקבלת מ-Google ומתעדכנת אוטומטית. מוצגים מודלי שפה בלבד{m.filtered_out ? `; ${num(m.filtered_out)} מודלים אחרים הוסתרו` : ""}.</p>
    <div class="models" role="radiogroup" aria-label="מודל ברירת מחדל">{m.models.map((x) => { const [t, tone, ic] = MS[x.status] || MS.unknown; const on = x.id === m.selected; return (
      <div key={x.id} class={on ? "on" : ""}><button type="button" role="radio" aria-checked={on} disabled={x.status === "blocked"} onClick={() => set("model", x.id, `נבחר ${x.name}`)}><I n={on ? "radio-button-fill" : "circle"} s={22} /><span class="grow"><b><bdi>{x.name}</bdi>{x.is_new && <Pill tone="info">חדש</Pill>}{x.preview && <Pill>תצוגה מקדימה</Pill>}</b><code dir="ltr">{x.id}</code><small>{[x.input && `קלט עד ${num(x.input)} טוקנים`, x.output && `פלט עד ${num(x.output)}`, x.thinking && "חשיבה מעמיקה", "שיחה וכלים"].filter(Boolean).join(", ")}</small>{x.status_text && x.status !== "available" && <small class="t-bad">{x.status_text}</small>}</span></button>
        <Pill tone={tone} icon={ic}>{t}</Pill><Btn kind="ghost" icon="pulse" title="בדיקת זמינות" onClick={() => probe(x.id)} /></div>); })}</div>
    {!m.models.length && <p class="muted">הרשימה תופיע מיד לאחר החיבור.</p>}
  </>);
}
const Row = ({ t, d, children }) => <div class="set"><div class="grow"><b>{t}</b>{d && <p>{d}</p>}</div>{children}</div>;

function Ai() { const s = useStore(); return <><section class="block"><h2>חיבור ל-Gemini</h2><KeyBox /></section>{s.boot.has_key && <section class="block"><Models /></section>}</>; }
export function Roots() {
  const s = useStore();
  const add = () => pickFolder("", "איזו תיקייה להוסיף?").then((p) => p && run("root_add", { path: p }, "הסריקה התחילה").then(reboot));
  const del = async (r) => { if (await confirm("הסרה מהאינדקס", "המידע שנאסף על התיקייה יימחק מסדרנא. הקבצים עצמם לא ישתנו.", "הסרה")) { await run("root_remove", { id: r.id }); reboot(); } };
  return <>{s.boot.roots.map((r) => <div class="lrow tall" key={r.id}><I n="folder-simple" s={24} /><div class="grow"><Path p={r.path} />{r.error ? <small class="t-bad">{r.error}</small> : <small class="muted">{r.last_scan ? `${nFiles(r.files)}, נסרקה ${ago(r.last_scan)}` : "ממתינה לסריקה"}</small>}</div><Btn icon="arrow-clockwise" kind="ghost" title="סריקה מחדש" onClick={() => run("rescan", { id: r.id }, "הסריקה התחילה")} /><Btn icon="x" kind="ghost" title="הסרה" onClick={() => del(r)} /></div>)}<div class="row"><Btn icon="folder-plus" kind={s.boot.roots.length ? "" : "pri"} onClick={add}>הוספת תיקייה או כונן</Btn></div></>;
}
function Index() {
  const s = useStore(), x = s.boot.settings;
  return <><section class="block"><h2>תיקיות מאונדקסות</h2><p class="muted">סדרנא מכירה רק את מה שנמצא כאן, ועוקבת אחר שינויים בזמן אמת.</p><Roots /></section>
    <section class="block"><h2>תיקיות שלא ייסרקו</h2><FolderList value={x.exclude || []} set={(v) => set("exclude", v)} /></section></>;
}
function Privacy() {
  const s = useStore(), x = s.boot.settings;
  return <><section class="block"><h2>מה נשלח ל-Gemini</h2>
    <p>הקבצים נשארים במחשב. בעת בקשה נשלחים רק שמות, נתיבים וקטעי טקסט שדרושים לתשובה, ורישום מלא נמצא ב<a href="#/reports?tab=ai">דוח השימוש</a>. במפתח חינמי Google רשאית להשתמש במידע לשיפור שירותיה; במפתח עם חיוב פעיל, לפי תנאי השירות שלה, לא.</p>
    <Row t="שימוש בתוכן קבצים" d="כשכבוי, נשלחים שמות ופרטי קובץ בלבד"><Switch on={x.ai_content !== false} label="שימוש בתוכן קבצים" set={(v) => set("ai_content", v)} /></Row>
    <Row t="חיפוש לפי משמעות" d="שולח קטעים מהמסמכים ל-Gemini כדי למצוא גם ניסוחים אחרים. כבוי כברירת מחדל"><Switch on={x.semantic_cloud === true} label="חיפוש לפי משמעות" disabled={!s.boot.has_key} set={(v) => set("semantic_cloud", v)} /></Row></section>
    <section class="block"><h2>תיקיות פרטיות</h2><p class="muted">קבצים בתיקיות האלה לעולם אינם נשלחים ל-AI, גם לא שמותיהם. חיפוש וניהול מקומי ימשיכו לפעול.</p><FolderList value={x.ai_private || []} set={(v) => set("ai_private", v)} /></section>
    <section class="block"><h2>הרשאות לשינוי קבצים</h2><ul class="log"><li><I n="shield-check" /><span>כל שינוי שמוצע בשיחה או בכלי מוצג לאישור לפני הביצוע.</span></li><li><I n="lightning" /><span>רק אוטומציה שהגדרתם לה "לבצע מיד" פועלת ללא אישור, וגם היא אינה מסירה קבצים בלי הרשאה נפרדת.</span></li><li><I n="trash" /><span>הסרה מעבירה לסל השחזור. מחיקה לצמיתות מתבצעת רק מהסל, בלחיצה שלכם.</span></li><li><I n="lock" /><span>תיקיות המערכת של Windows ושל התוכנות חסומות לשינוי.</span></li></ul></section></>;
}
function General() {
  const s = useStore(), x = s.boot.settings;
  return <><section class="block"><h2>הפעלה ורקע</h2>
    <Row t="הפעלה עם Windows" d="סדרנא תעלה ברקע כדי שאוטומציות יפעלו תמיד"><Switch on={s.boot.autostart} label="הפעלה עם Windows" set={(on) => run("autostart", { on }).then(reboot)} /></Row>
    <Row t="המשך פעולה ברקע לאחר סגירת החלון" d="האייקון נשאר ליד השעון"><Switch on={x.keep_tray !== false} label="המשך פעולה ברקע" set={(v) => set("keep_tray", v)} /></Row>
    <Row t="התראות Windows" d="תוצאות אוטומציה והצעות שממתינות לאישור"><Switch on={x.notifications !== false} label="התראות" set={(v) => set("notifications", v)} /></Row>
    <Row t="השהיית כל האוטומציות"><Switch on={x.automations_paused === true} label="השהיית אוטומציות" set={(v) => set("automations_paused", v)} /></Row></section>
    <section class="block"><h2>אודות</h2><Row t={`סדרנא ${s.boot.version}`} d={`מאגר המידע המקומי: ${size(s.boot.db_size)}`}><Btn icon="folder-open" onClick={() => reveal(s.boot.data)}>תיקיית הנתונים</Btn></Row></section></>;
}
export default function Settings({ q }) {
  const t = q.tab || "ai";
  return <div class="page narrow"><Head title="הגדרות" /><Tabs value={t} set={(x) => go("settings", { tab: x })} items={[["ai", "Gemini"], ["index", "תיקיות"], ["privacy", "פרטיות והרשאות"], ["general", "כללי"]]} />{t === "index" ? <Index /> : t === "privacy" ? <Privacy /> : t === "general" ? <General /> : <Ai />}</div>;
}
