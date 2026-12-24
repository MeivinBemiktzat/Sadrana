import { useState } from "preact/hooks";
import { ago, api, fail, go, num, nFiles, reboot, run, size, store, toast, useStore } from "../lib.js";
import { Btn, confirm, Field, FolderList, Head, I, Path, pickFolder, Pill, reveal, Select, Switch, Tabs } from "../ui.jsx";
import { job } from "../lib.js";
import { lockDialog, startTour, updateDialog } from "../shell.jsx";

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

function Limits() {
  const s = useStore(), u = s.boot.usage, x = s.boot.settings;
  const R = ({ k, t, n }) => { const [v, setV] = useState(x[k] || ""); return <Row t={t} d={<>נוצלו עד עכשיו {num(n)} טוקנים</>}><input type="number" min="0" step="10000" class="numin" aria-label={t} placeholder="ללא הגבלה" value={v} onInput={(e) => setV(e.currentTarget.value)} onChange={() => set(k, +v > 0 ? Math.round(+v) : null, "המגבלה נשמרה")} /></Row>; };
  return <section class="block"><h2>מגבלת שימוש</h2><p class="muted">כשהשימוש מגיע ל-80% תוצג התראה, ובהגעה למגבלה הפניות ל-Gemini נעצרות עד היום או החודש הבא. הספירה היא של סדרנא בלבד.</p><R k="limit_day" t="טוקנים ליום" n={u.day} /><R k="limit_month" t="טוקנים לחודש" n={u.month} /></section>;
}
function Media() {
  const s = useStore(), x = s.boot.settings;
  return <section class="block"><h2>טקסט מתמונות ומהקלטות</h2><p class="muted">קריאת טקסט ותמלול זמינים בתפריט של כל קובץ. כאן אפשר להפעיל אותם גם אוטומטית, כדי שהחיפוש ימצא את הקבצים לפי תוכנם.</p>
    <Row t="שיטת זיהוי הטקסט" d="הזיהוי של Windows מתבצע כולו במחשב, אך אינו תומך בעברית"><Select value={x.ocr_engine === "local" ? "local" : "gemini"} set={(v) => set("ocr_engine", v)} options={[["gemini", "Gemini"], ...(s.boot.ocr_local ? [["local", "Windows, במחשב בלבד"]] : [])]} /></Row>
    <Row t="זיהוי טקסט אוטומטי בתמונות ובסריקות" d={x.ocr_engine === "local" ? "ברקע, במחשב בלבד" : "ברקע. התמונות והסריקות נשלחות ל-Gemini, למעט קבצים פרטיים"}><Switch on={x.ocr_auto === true} label="זיהוי טקסט אוטומטי" set={(v) => set("ocr_auto", v)} /></Row>
    <Row t="תמלול אוטומטי של הקלטות" d="ברקע. ההקלטות נשלחות ל-Gemini, למעט קבצים פרטיים"><Switch on={x.transcribe_auto === true} label="תמלול אוטומטי" set={(v) => set("transcribe_auto", v)} /></Row>
    <Row t="כפתור הכתבה בשיחה" d="ההקלטה נשלחת ל-Gemini רק אחרי לחיצה על המיקרופון"><Switch on={x.voice !== false} label="כפתור הכתבה" set={(v) => set("voice", v)} /></Row></section>;
}
const ACC = [["teal", "טורקיז"], ["blue", "כחול"], ["green", "ירוק"], ["purple", "סגול"], ["orange", "כתום"], ["graphite", "אפור"]];
const Opts = ({ k, v, def, items, label }) => <div class="opts" role="group" aria-label={label}>{items.map(([id, t, ic]) => <button type="button" key={id} aria-pressed={(v || def) === id} onClick={() => set(k, id)}>{ic && <I n={ic} s={22} />}{t}</button>)}</div>;
function Look() {
  const x = useStore().boot.settings;
  return <><section class="block"><h2>ערכת צבעים</h2><Opts k="theme" v={x.theme} def="light" label="ערכת צבעים" items={[["light", "בהירה", "sun"], ["dark", "כהה", "moon"], ["system", "לפי Windows", "circle-half"]]} /></section>
    <section class="block"><h2>צבע מוביל</h2><div class="accs">{ACC.map(([id, t]) => <button type="button" key={id} data-accent={id} aria-pressed={(x.accent || "teal") === id} onClick={() => set("accent", id)}><i />{t}</button>)}</div></section>
    <section class="block"><h2>גודל הטקסט</h2><Opts k="font_size" v={x.font_size} def="normal" label="גודל הטקסט" items={[["small", "קטן"], ["normal", "רגיל"], ["large", "גדול"], ["huge", "גדול מאוד"]]} /></section>
    <section class="block"><h2>שפת הממשק</h2><Opts k="lang" v={x.lang} def="he" label="שפת הממשק" items={[["he", "עברית"], ["en", "English"]]} /></section></>;
}
const KEYS = ["ctrl", "alt", "shift", "win"];
function Hotkey() {
  const v = useStore().boot.settings.hotkey || "";
  const [rec, setRec] = useState(false);
  const show = (k) => k.split("+").map((x) => ({ ctrl: "Ctrl", alt: "Alt", shift: "Shift", win: "Win", space: "Space" }[x] || x.toUpperCase())).join(" + ");
  const key = (e) => {
    if (!rec) return;
    e.preventDefault(); e.stopPropagation();
    if (e.key === "Escape") return setRec(false);
    const m = [e.ctrlKey, e.altKey, e.shiftKey, e.metaKey].map((on, i) => on && KEYS[i]).filter(Boolean);
    const k = e.code === "Space" ? "space" : e.code.match(/^(?:Key|Digit)(\w)$/)?.[1].toLowerCase();
    if (!k || !m.some((x) => x !== "shift")) return;
    setRec(false); set("hotkey", [...m, k].join("+"), "קיצור המקשים פעיל");
  };
  return <Row t="חיפוש מהיר מכל מקום ב-Windows" d="קיצור מקשים שפותח חלון חיפוש קטן, גם כשסדרנא סגורה ופועלת ברקע"><button type="button" class="btn keycap" onKeyDown={key} onBlur={() => setRec(false)} onClick={() => setRec(true)}>{rec ? "לחצו על הצירוף הרצוי" : v ? <bdi dir="ltr">{show(v)}</bdi> : "כבוי. לחצו לבחירה"}</button>{v ? <Btn icon="x" kind="ghost" title="ביטול הקיצור" onClick={() => set("hotkey", "")} /> : <Btn onClick={() => set("hotkey", "ctrl+alt+space", "קיצור המקשים פעיל")}><bdi>Ctrl + Alt + Space</bdi></Btn>}</Row>;
}
function Update() {
  const s = useStore(), u = s.boot.update;
  const check = () => job("update_check").then(async () => { await reboot(); if (store.boot.update.available) updateDialog(); else toast("מותקנת הגרסה העדכנית"); }, fail);
  return <section class="block"><h2>עדכונים</h2>
    <Row t={u.available ? <>גרסה {u.available.version} זמינה</> : <>מותקנת גרסה {s.boot.version}</>} d={u.checked ? <>בדיקה אחרונה: {ago(u.checked)}</> : "עוד לא נבדק"}>{u.available ? <Btn kind="pri" icon="download-simple" onClick={updateDialog}>פרטים ועדכון</Btn> : <Btn icon="arrow-clockwise" onClick={check}>בדיקה עכשיו</Btn>}</Row>
    <Row t="בדיקת עדכונים אוטומטית" d="פעם ביום, מול עמוד המהדורות ב-GitHub. לא נשלח מידע עליכם, ודבר לא מותקן בלי אישורכם"><Switch on={s.boot.settings.update_check !== false} label="בדיקת עדכונים" set={(v) => set("update_check", v)} /></Row></section>;
}
function Ai() { const s = useStore(); return <><section class="block"><h2>חיבור ל-Gemini</h2><KeyBox /></section>{s.boot.has_key && <><section class="block"><Models /></section><Limits /><Media /></>}</>; }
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
    <section class="block"><h2>מידע רגיש</h2><Row t="איתור מספרי זהות, אשראי וסיסמאות" d="בדיקה במחשב בלבד, עם הצעה לסמן את הקבצים כפרטיים"><Btn onClick={() => go("files", { tab: "sensitive" })}>לבדיקה</Btn></Row></section>
    <section class="block"><h2>נעילת סדרנא</h2><Row t={s.boot.has_lock ? "סדרנא נעולה בסיסמה" : "פתיחה בסיסמה"} d="הסיסמה נדרשת בכל פתיחה של החלון"><Btn icon="lock" onClick={lockDialog}>{s.boot.has_lock ? "שינוי או ביטול" : "קביעת סיסמה"}</Btn></Row>
    {s.boot.has_lock && <Row t="נעילה אוטומטית" d="אחרי זמן ללא פעילות בחלון"><Select value={String(x.lock_idle || "")} aria-label="נעילה אוטומטית" set={(v) => set("lock_idle", +v || null)} options={[["", "כבויה"], ["5", "אחרי 5 דקות"], ["15", "אחרי 15 דקות"], ["60", "אחרי שעה"]]} /></Row>}</section>
    <section class="block"><h2>הרשאות לשינוי קבצים</h2><ul class="log"><li><I n="shield-check" /><span>כל שינוי שמוצע בשיחה או בכלי מוצג לאישור לפני הביצוע.</span></li><li><I n="lightning" /><span>רק אוטומציה שהגדרתם לה "לבצע מיד" פועלת ללא אישור, וגם היא אינה מסירה קבצים בלי הרשאה נפרדת.</span></li><li><I n="trash" /><span>הסרה מעבירה לסל השחזור. מחיקה לצמיתות מתבצעת רק מהסל, בלחיצה שלכם.</span></li><li><I n="lock" /><span>תיקיות המערכת של Windows ושל התוכנות חסומות לשינוי.</span></li></ul></section></>;
}
function General() {
  const s = useStore(), x = s.boot.settings;
  return <><section class="block"><h2>הפעלה ורקע</h2>
    <Row t="הפעלה עם Windows" d="סדרנא תעלה ברקע כדי שאוטומציות יפעלו תמיד"><Switch on={s.boot.autostart} label="הפעלה עם Windows" set={(on) => run("autostart", { on }).then(reboot)} /></Row>
    <Row t="המשך פעולה ברקע לאחר סגירת החלון" d="האייקון נשאר ליד השעון"><Switch on={x.keep_tray !== false} label="המשך פעולה ברקע" set={(v) => set("keep_tray", v)} /></Row>
    <Row t="התראות Windows" d="תוצאות אוטומציה והצעות שממתינות לאישור"><Switch on={x.notifications !== false} label="התראות" set={(v) => set("notifications", v)} /></Row>
    <Hotkey />
    <Row t="סדרנא בתפריט הימני של Windows" d="לחיצה ימנית על קובץ או תיקייה. ב-Windows 11 התפריט נמצא תחת הצגת אפשרויות נוספות"><Switch on={x.context_menu === true} label="תפריט ימני" set={(v) => set("context_menu", v)} /></Row>
    <Row t="השהיית כל האוטומציות"><Switch on={x.automations_paused === true} label="השהיית אוטומציות" set={(v) => set("automations_paused", v)} /></Row></section>
    <Update /><section class="block"><h2>אודות</h2><Row t="סיור היכרות" d="הסבר קצר על כל מסך"><Btn icon="signpost" onClick={startTour}>התחלה</Btn></Row><Row t={<>סדרנא {s.boot.version}</>} d={<>מאגר המידע המקומי: {size(s.boot.db_size)}</>}><Btn icon="folder-open" onClick={() => reveal(s.boot.data)}>תיקיית הנתונים</Btn></Row></section></>;
}
export default function Settings({ q }) {
  const t = q.tab || "ai";
  return <div class="page narrow"><Head title="הגדרות" /><Tabs value={t === "update" ? "general" : t} set={(x) => go("settings", { tab: x })} items={[["ai", "Gemini"], ["index", "תיקיות"], ["privacy", "פרטיות ואבטחה"], ["look", "מראה ושפה"], ["general", "כללי ועדכונים"]]} />{t === "index" ? <Index /> : t === "privacy" ? <Privacy /> : t === "look" ? <Look /> : t === "general" || t === "update" ? <General /> : <Ai />}</div>;
}
