import { useRef, useState } from "preact/hooks";
import { num, store, useData } from "./lib.js";
import { Btn, Check, Field, FolderInput, I, Menu, Select, TagInput } from "./ui.jsx";

export const FIELDS = [["name", "שם הקובץ"], ["ext", "סיומת"], ["kind", "סוג"], ["folder", "שם התיקייה"], ["path", "נתיב"], ["size_mb", "גודל (MB)"], ["age_days", "ימים מאז השינוי"], ["content", "תוכן הקובץ"], ["project", "פרויקט"], ["category", "קטגוריה שזוהתה"], ["tags", "תגיות"], ["caption", "תיאור תמונה"], ["keywords", "נושאים"]];
const OPTS = [["contains", "מכיל"], ["not_contains", "אינו מכיל"], ["equals", "שווה ל"], ["not_equals", "אינו שווה ל"], ["starts", "מתחיל ב"], ["ends", "מסתיים ב"], ["matches", "תואם תבנית (*)"], ["regex", "ביטוי רגולרי"], ["gt", "גדול מ"], ["lt", "קטן מ"], ["exists", "קיים"], ["missing", "ריק"]];
const NUMF = ["size_mb", "age_days"];

export function Conds({ value = [], set, add = "הוספת תנאי" }) {
  const v = value || [];
  const up = (i, o) => set(v.map((c, k) => (k === i ? { ...c, ...o } : c)));
  return (
    <div class="conds">{v.map((c, i) => (
      <div key={i}><Select value={c.field} aria-label="שדה" set={(field) => up(i, { field, op: NUMF.includes(field) ? "gt" : field === "kind" || field === "ext" ? "equals" : "contains", value: field === "kind" ? "document" : "" })} options={FIELDS.some((f) => f[0] === c.field) ? FIELDS : [...FIELDS, [c.field, c.field]]} />
        <Select value={c.op} aria-label="השוואה" set={(op) => up(i, { op })} options={NUMF.includes(c.field) ? OPTS.filter((o) => ["gt", "lt", "equals"].includes(o[0])) : c.op === "in" ? [["in", "אחד מ"], ...OPTS] : OPTS} />
        {["exists", "missing"].includes(c.op) ? <span class="grow" /> : c.field === "kind" && !String(c.value).includes(",") ? <Select value={c.value} aria-label="ערך" set={(value) => up(i, { value })} options={store.boot.kinds.map((k) => [k.id, k.label])} />
          : <input aria-label="ערך" type={NUMF.includes(c.field) && !String(c.value).includes("{") ? "number" : "text"} dir="auto" value={c.value ?? ""} placeholder={NUMF.includes(c.field) ? "0" : "אפשר כמה, מופרדים בפסיק"} onInput={(e) => up(i, { value: e.currentTarget.value })} />}
        <Btn icon="x" kind="ghost sm" title="הסרת התנאי" onClick={() => set(v.filter((_, k) => k !== i))} /></div>
    ))}<Btn icon="plus" kind="ghost" onClick={() => set([...v, { field: "name", op: "contains", value: "" }])}>{add}</Btn></div>
  );
}

const TPL = "אפשר לשלב: {project} {category} {type} {year} {month} {date} {stem} {artist} {album} {track}";
const F = {
  text: ["text", "מילות חיפוש", "text"], folder: ["folder", "תיקייה", "folder", "ריק: כל המחשב המאונדקס"], kinds: ["kinds", "סוגים", "kinds"], exts: ["exts", "סיומות", "tags", "pdf, docx"],
  project: ["project", "פרויקט", "project"], dest: ["dest", "תיקיית יעד", "folder", TPL],
};
/* מזהה: [שם, אייקון, קבוצה, הסבר, שדות] */
export const STEPS = {
  source: { t: "בחירת קבצים", icon: "files", g: "קבצים", d: "מהאינדקס, לפי תיקייה, סוג או תוכן", f: [F.folder, F.kinds, F.exts, F.text, F.project, ["new_days", "נוספו ב־ימים האחרונים", "number"], ["min_size_mb", "גודל מינימלי (MB)", "number"], ["unassigned", "רק קבצים ללא פרויקט", "bool"]] },
  filter: { t: "סינון", icon: "funnel", g: "קבצים", d: "השארת קבצים שעונים לתנאים", f: [["match", "התאמה", "select", [["all", "כל התנאים"], ["any", "אחד התנאים"]]], ["conditions", "תנאים", "conds"]] },
  sort: { t: "מיון", icon: "sort-ascending", g: "קבצים", d: "קביעת הסדר", f: [["by", "לפי", "select", [["name", "שם"], ["size", "גודל"], ["modified", "תאריך שינוי"], ["ext", "סיומת"], ["project", "פרויקט"], ["track", "מספר רצועה"]]], ["desc", "סדר יורד", "bool"]] },
  limit: { t: "הגבלת כמות", icon: "hash", g: "קבצים", d: "רק הראשונים ברשימה", f: [["count", "מספר קבצים", "number"]] },
  read_text: { t: "קריאת טקסט", icon: "scan", ai: 1, g: "הבנה", d: "מתמונות, מ-PDF סרוק ומהקלטות, לשימוש בשלבים הבאים", f: [] },
  extract: { t: "חילוץ נתונים לטבלה", icon: "table", ai: 1, g: "הבנה", d: "למשל תאריך, ספק וסכום מחשבוניות", f: [["fields", "אילו נתונים", "tags", "כל שדה זמין אחר כך בתבניות, למשל {ספק}"], ["append_to", "הוספה לקובץ מצטבר", "text", "רשות. למשל documents/חשבוניות.csv"], ["title", "כותרת", "text"]] },
  ai_classify: { t: "סיווג לפי תוכן", icon: "sparkle", ai: 1, g: "הבנה", d: "Gemini בוחר קטגוריה לכל קובץ ומנמק", f: [["instruction", "איך לסווג", "area", "למשל: זהה אם המסמך הוא חשבונית, חוזה או מכתב"], ["categories", "קטגוריות", "tags"], ["only_matched", "להשאיר רק קבצים שסווגו", "bool"]] },
  ai_project: { t: "זיהוי פרויקט", icon: "kanban", g: "הבנה", d: "לפי תיקיות, מילות זיהוי ותוכן", f: [["only_matched", "להשאיר רק קבצים ששויכו", "bool", null, true]] },
  ai_ask: { t: "שאלה על הקבצים", icon: "chat-text", ai: 1, g: "הבנה", d: "Gemini עונה על סמך הקבצים שנבחרו", f: [["prompt", "השאלה", "area"], ["title", "כותרת", "text"]] },
  move: { t: "העברה", icon: "arrow-bend-up-left", g: "פעולות", d: "לתיקייה, גם לפי תבנית", f: [F.dest] },
  move_to_project: { t: "העברה לתיקיית הפרויקט", icon: "folder-user", g: "פעולות", d: "לאחר זיהוי פרויקט", f: [["subfolder", "תיקיית משנה", "text", "רשות. " + TPL]] },
  copy: { t: "העתקה", icon: "copy", g: "פעולות", d: "עותק בתיקייה אחרת", f: [F.dest] },
  rename: { t: "שינוי שם", icon: "pencil-simple", g: "פעולות", d: "לפי תבנית", f: [["name", "השם החדש, ללא סיומת", "text", TPL]] },
  ai_rename: { t: "שם לפי התוכן", icon: "magic-wand", ai: 1, g: "פעולות", d: "Gemini מציע שם לכל קובץ", f: [["style", "סגנון השמות", "text", "למשל: תאריך, שם הספק וסוג המסמך"]] },
  convert: { t: "המרת תמונות", icon: "image-square", g: "פעולות", d: "פורמט וגודל, כעותקים חדשים", f: [["format", "פורמט", "select", [["jpg", "JPG"], ["png", "PNG"], ["webp", "WebP"], ["pdf", "PDF"], ["bmp", "BMP"], ["gif", "GIF"]]], ["side", "צלע ארוכה מרבית (פיקסלים)", "number", "ריק: ללא שינוי"], F.dest] },
  pdf: { t: "כלי PDF", icon: "file-pdf", g: "פעולות", d: "איחוד, פיצול, סיבוב והקטנה", f: [["action", "פעולה", "select", [["merge", "איחוד לקובץ אחד"], ["images", "PDF מתמונות"], ["split", "פיצול לעמודים"], ["extract", "עמודים נבחרים"], ["remove", "הסרת עמודים"], ["rotate", "סיבוב"], ["compress", "הקטנת נפח"]]], ["pages", "עמודים", "text", "לעמודים נבחרים, להסרה ולסיבוב. למשל 1-3, 5"], ["degrees", "מעלות סיבוב", "select", [["90", "90"], ["180", "180"], ["270", "270"]]], F.dest] },
  tag: { t: "תיוג", icon: "tag", g: "פעולות", d: "הוספת תגיות", f: [["tags", "תגיות", "tags"]] },
  assign: { t: "שיוך לפרויקט", icon: "folder-star", g: "פעולות", d: "בלי להזיז את הקובץ", f: [["project", "פרויקט", "project", "ריק: הפרויקט שזוהה"]] },
  trash: { t: "העברה לסל השחזור", icon: "trash", g: "פעולות", d: "אפשר לשחזר בכל עת", f: [] },
  zip: { t: "כיווץ", icon: "file-zip", g: "פעולות", d: "כל הקבצים לארכיון אחד", f: [["dest", "קובץ היעד", "folder", "למשל: documents/ארכיון {date}.zip"]] },
  backup: { t: "גיבוי", icon: "hard-drives", g: "תחזוקה", d: "מעתיק רק מה שהשתנה ושומר גרסאות קודמות", f: [["source", "תיקייה לגיבוי", "folder"], ["dest", "יעד הגיבוי", "folder"], ["encrypted", "גיבוי מוצפן (הסיסמה נקבעת במסך הגיבויים)", "bool", null]] },
  duplicates: { t: "איתור כפילויות", icon: "copy-simple", g: "תחזוקה", d: "לפי תוכן זהה", f: [F.folder, ["action", "מה לעשות", "select", [["report", "דוח בלבד"], ["trash", "הצעה להעביר לסל"]]]] },
  versions: { t: "איתור גרסאות", icon: "stack", g: "תחזוקה", d: "קבצים שנראים כגרסאות של אותו מסמך", f: [F.folder] },
  missing: { t: "קבצים חסרים בפרויקט", icon: "list-magnifying-glass", g: "תחזוקה", d: "קובצי חובה, חוסר ברצף והפניות שבורות", f: [["project", "פרויקט", "project", "ריק: כל הפרויקטים"]] },
  gaps: { t: "חוסרים ברצף", icon: "list-numbers", g: "תחזוקה", d: "למשל רצועות חסרות באלבום", f: [["group", "קיבוץ לפי", "text", "ברירת מחדל: {artist} – {album}"], ["number", "שדה המספר", "text", "ברירת מחדל: track"]] },
  stats: { t: "מצב המחשב", icon: "chart-donut", g: "פלט", d: "סיכום נפחים, סוגים ושינויים", f: [] },
  report: { t: "דוח קבצים", icon: "table", g: "פלט", d: "טבלה, ואפשר גם לשמור לקובץ", f: [["title", "כותרת", "text"], ["columns", "עמודות", "tags", "name, type, size, modified, dir, project, category, artist, album"], ["group", "קיבוץ לפי", "text", "למשל {project}"], ["save_to", "שמירה לתיקייה", "folder", "רשות"], ["format", "פורמט", "select", [["html", "דוח לקריאה"], ["xlsx", "Excel"], ["csv", "CSV"]]]] },
  notify: { t: "הודעה", icon: "bell", g: "פלט", d: "התראה ב-Windows", f: [["message", "תוכן ההודעה", "text", "{count} מוחלף במספר הקבצים"]] },
  script: { t: "קוד", icon: "code", g: "פלט", d: "JavaScript בסביבה מבודדת", f: [["code", "קוד", "code"]] },
};

function Param({ f: [k, t, type, extra, def], s, set, projects }) {
  const v = s[k];
  const up = (x) => { const o = { ...s }; if (x === "" || x == null || (Array.isArray(x) && !x.length)) delete o[k]; else o[k] = x; set(o); };
  const arr = Array.isArray(v) ? v : v ? String(v).split(",") : [];
  if (type === "bool") return <Check on={v ?? def} set={(x) => set({ ...s, [k]: x })}>{t}</Check>;
  if (type === "conds") return <Conds value={v} set={up} />;
  if (type === "kinds") return <div class="field wide"><span class="lbl">{t}</span><div class="chips">{store.boot.kinds.map((x) => <button type="button" key={x.id} aria-pressed={arr.includes(x.id)} onClick={() => up(arr.includes(x.id) ? arr.filter((y) => y !== x.id) : [...arr, x.id])}>{x.label}</button>)}</div></div>;
  const hint = typeof extra === "string" ? extra : null;
  return <div class={"field" + (["area", "code"].includes(type) ? " wide" : "")}><span class="lbl">{t}</span>{
    type === "folder" ? <FolderInput value={v} set={up} placeholder="" /> : type === "tags" ? <TagInput value={arr} set={up} />
      : type === "number" ? <input type={String(v ?? "").includes("{") ? "text" : "number"} min="0" value={v ?? ""} onInput={(e) => up(e.currentTarget.value === "" ? "" : isNaN(+e.currentTarget.value) ? e.currentTarget.value : +e.currentTarget.value)} />
        : type === "area" ? <textarea rows="2" value={v || ""} onInput={(e) => up(e.currentTarget.value)} /> : type === "code" ? <Code value={v || ""} set={up} rows={8} />
          : type === "select" ? <Select value={v ?? extra[0][0]} set={up} options={extra} /> : type === "project" ? <><input list="projs" value={v || ""} dir="auto" onInput={(e) => up(e.currentTarget.value)} /><datalist id="projs">{projects.map((p) => <option value={p.name} />)}</datalist></>
            : <input dir="auto" value={v || ""} onInput={(e) => up(e.currentTarget.value)} />}{hint && <small>{hint}</small>}</div>;
}

export function Code({ value, set, rows = 16 }) {
  const ref = useRef();
  const key = (e) => {
    if (e.key !== "Tab" || e.shiftKey || e.ctrlKey) return;
    e.preventDefault();
    const t = e.currentTarget, a = t.selectionStart;
    t.setRangeText("  ", a, t.selectionEnd, "end"); set(t.value);
  };
  return <textarea ref={ref} class="code" dir="ltr" spellcheck={false} rows={rows} value={value} onInput={(e) => set(e.currentTarget.value)} onKeyDown={key} />;
}

export const stepText = (s) => {
  const j = (x) => (Array.isArray(x) ? x.join(", ") : x);
  const kh = (x) => j([].concat(x || []).map((k) => store.boot.kinds.find((y) => y.id === k)?.label || k));
  return [s.folder, s.kinds && kh(s.kinds), j(s.exts), s.text, s.dest, s.source, s.name, s.project, j(s.categories), j(s.fields), j(s.tags), s.format, s.style, s.title, s.message, s.prompt, s.conditions && `${s.conditions.length} תנאים`, s.count, s.subfolder].filter(Boolean).join(" · ");
};

export function Steps({ value = [], set, start }) {
  const pr = useData("projects", {}, []);
  const [open, setOpen] = useState(value.length === 1 ? 0 : -1);
  const drag = useRef(null);
  const [over, setOver] = useState(null);
  const add = (type, at) => {
    const s = { type };
    STEPS[type].f.forEach(([k, , t, x, d]) => { if (t === "select") s[k] = x[0][0]; if (d !== undefined) s[k] = d; });
    set([...value.slice(0, at), s, ...value.slice(at)]); setOpen(at);
  };
  const mv = (a, b) => { if (b < 0 || b >= value.length || a === b) return; const v = [...value]; const [x] = v.splice(a, 1); v.splice(b, 0, x); set(v); setOpen(-1); };
  const Add = ({ at, big }) => <div class={"addstep" + (big ? " big" : "")}><Menu icon="plus" kind={big ? "" : "ghost sm"} title="הוספת שלב כאן" items={Object.entries(STEPS).map(([k, x], i, a) => [...(i && a[i - 1][1].g !== x.g ? ["-"] : []), [x.icon, x.t, () => add(k, at)]]).flat()}>{big ? "הוספת שלב" : null}</Menu></div>;
  return (
    <div class="flow">
      {start && <div class="fnode start"><I n={start.icon} s={22} /><b>{start.text}</b></div>}
      {value.map((s, i) => {
        const d = STEPS[s.type] || { t: s.type, icon: "gear", f: [] };
        return <>
          {(i > 0 || start) && <Add at={i} />}
          <div class={"fnode" + (open === i ? " open" : "") + (over === i ? " over" : "")} key={i} onDragOver={(e) => { if (drag.current != null) { e.preventDefault(); setOver(i); } }} onDragLeave={() => setOver(null)} onDrop={(e) => { e.preventDefault(); setOver(null); if (drag.current != null) mv(drag.current, i); drag.current = null; }}>
            <header draggable onDragStart={(e) => { drag.current = i; e.dataTransfer.setData("text", ""); }} onDragEnd={() => { drag.current = null; setOver(null); }}>
              <button type="button" class="grow" aria-expanded={open === i} onClick={() => setOpen(open === i ? -1 : i)}><I n={d.icon} s={22} /><span class="grow"><b>{d.t}</b><small dir="auto">{open === i ? d.d : stepText(s) || d.d}</small></span>{d.ai && <span class="tagx">Gemini</span>}</button>
              <Btn icon="arrow-up" kind="ghost sm" title="העלאה" disabled={!i} onClick={() => mv(i, i - 1)} /><Btn icon="arrow-down" kind="ghost sm" title="הורדה" disabled={i === value.length - 1} onClick={() => mv(i, i + 1)} /><Btn icon="trash" kind="ghost sm" title="הסרת השלב" onClick={() => { set(value.filter((_, k) => k !== i)); setOpen(-1); }} /></header>
            {open === i && <div class="params">{d.f.length ? d.f.map((f) => <Param key={f[0]} f={f} s={s} projects={pr.data?.projects || []} set={(x) => set(value.map((y, k) => (k === i ? x : y)))} />) : <p class="muted">לשלב הזה אין הגדרות</p>}</div>}
          </div></>;
      })}
      <Add at={value.length} big />
    </div>
  );
}
