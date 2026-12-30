import { useEffect, useRef, useState } from "preact/hooks";
import { ago, api, base, dateTime, fail, go, job, link, on, parent, reboot, route, run, size, store, toast, touch, useData, useStore } from "./lib.js";
import { Btn, Check, dialog, Field, FileIcon, I, Load, Md, Menu, Modal, openFile, Output, Path, PlanBody, prompt } from "./ui.jsx";
import { asFile, readText, setPrivate, smartRename, toolsDialog } from "./filetools.jsx";

/* ---------- נעילה ---------- */
export function Lock({ quick }) {
  const [p, setP] = useState(""), [err, setErr] = useState("");
  const ok = () => { setErr(""); return api("unlock", { password: p }).then(reboot, (e) => { setErr(e.message); setP(""); }); };
  return (
    <div class="onb"><form class="onbox lockbox" onSubmit={(e) => { e.preventDefault(); if (p) ok(); }}>
      {!quick && <img src="/logo.png" width="64" height="64" alt="" />}<h1>סדרנא נעולה</h1>
      <Field label="סיסמה"><input type="password" autofocus ref={(e) => e && !document.activeElement?.matches("input") && e.focus()} value={p} onInput={(e) => setP(e.currentTarget.value)} /></Field>
      {err && <p class="t-bad row"><I n="warning-circle" />{err}</p>}
      <Btn kind="pri big" type="submit" disabled={!p} onClick={(e) => { e.preventDefault(); return ok(); }}>פתיחה</Btn>
      <p class="muted">האוטומציות ממשיכות לפעול ברקע גם כשהחלון נעול.</p>
    </form></div>
  );
}
export const lockDialog = () => dialog(({ close }) => {
  const has = store.boot.has_lock;
  const [o, setO] = useState(""), [a, setA] = useState(""), [b, setB] = useState("");
  const save = (pw) => api("lock_set", { old: o, password: pw }).then(async () => { await reboot(); toast(pw ? "הסיסמה נשמרה" : "הנעילה בוטלה"); close(true); }, fail);
  return (
    <Modal title={has ? "סיסמת הנעילה" : "נעילת סדרנא בסיסמה"} close={() => close(null)} foot={<><Btn kind="pri" disabled={a.length < 4 || a !== b || (has && !o)} onClick={() => save(a)}>שמירה</Btn>{has && <Btn disabled={!o} onClick={() => save("")}>ביטול הנעילה</Btn>}<Btn onClick={() => close(null)}>חזרה</Btn></>}>
      {has && <Field label="הסיסמה הנוכחית"><input type="password" value={o} onInput={(e) => setO(e.currentTarget.value)} /></Field>}
      <Field label="סיסמה חדשה" hint="לפחות 4 תווים"><input type="password" value={a} onInput={(e) => setA(e.currentTarget.value)} /></Field>
      <Field label="אותה סיסמה שוב">{a && b && a !== b ? <input type="password" class="badin" value={b} onInput={(e) => setB(e.currentTarget.value)} /> : <input type="password" value={b} onInput={(e) => setB(e.currentTarget.value)} />}</Field>
      <div class="note"><I n="info" /><span>הנעילה מגינה על חלון סדרנא בלבד. הקבצים עצמם נשארים נגישים דרך Windows. אין אפשרות לשחזר סיסמה שנשכחה.</span></div>
    </Modal>
  );
});
export function useIdleLock() {
  const m = +store.boot?.settings.lock_idle || 0, on1 = store.boot?.has_lock && m > 0;
  useEffect(() => {
    if (!on1) return;
    let t;
    const f = () => { clearTimeout(t); t = setTimeout(() => api("lock_now").catch(() => {}), m * 60000); };
    const E = ["mousemove", "keydown", "wheel", "mousedown", "touchstart"];
    E.forEach((e) => addEventListener(e, f, { passive: true })); f();
    return () => { clearTimeout(t); E.forEach((e) => removeEventListener(e, f)); };
  }, [on1, m]);
}

/* ---------- עדכון ---------- */
export const updateDialog = () => dialog(({ close }) => {
  const u = store.boot.update.available;
  const [p, setP] = useState(null), [busy, setBusy] = useState(false), file = useRef();
  useEffect(() => on("progress", (d) => d.name === "update" && setP(d)), []);
  const go1 = async (silent) => {
    setBusy(true);
    try { file.current ||= (await job("update_get", {}, "update")).path; await api("update_install", { path: file.current, silent }); toast(store.boot.os === "android" ? "ההתקנה התחילה. ייתכן שהמכשיר יבקש אישור" : silent ? "ההתקנה התחילה. סדרנא תיסגר ותיפתח מחדש" : "קובץ ההתקנה נפתח", "info"); } catch (e) { fail(e); }
    setBusy(false);
  };
  return (
    <Modal title={`סדרנא ${u.version} זמינה`} sub={<>מותקנת כעת גרסה {store.boot.version}. ההורדה: {size(u.size)}</>} wide="mid" close={() => close()} foot={<><Btn kind="pri" icon="download-simple" busy={busy} onClick={() => go1(true)}>עדכון עכשיו</Btn>{store.boot.os !== "android" && <Btn disabled={busy} onClick={() => go1(false)}>{store.boot.os === "windows" ? "הורדה ופתיחת אשף ההתקנה" : "הורדה ופתיחת קובץ ההתקנה"}</Btn>}<Btn kind="ghost" onClick={() => close()}>לא עכשיו</Btn></>}>
      {u.notes ? <Md t={u.notes} /> : <p>גרסה חדשה מוכנה להתקנה.</p>}
      {busy && <div class="stat"><span><I n="circle-notch" c="spin" s={16} />{p ? <>מוריד: {size(p.done)} מתוך {size(p.total)}</> : "מתחיל בהורדה"}</span><div class="bar"><i style={{ width: `${p ? (p.done / Math.max(p.total, 1)) * 100 : 0}%` }} /></div></div>}
      <p class="muted">הקובץ יורד מעמוד המהדורות הרשמי ב-GitHub ונבדק לפני ההפעלה. ההגדרות והנתונים נשמרים.</p>
    </Modal>
  );
});

/* ---------- קבצים מצורפים, גרירה ותפריט ימני ---------- */
store.attach = [];
export const ATT = "קבצים שצורפו: ";
export function attach(paths) { store.attach = [...new Set([...store.attach, ...paths])].slice(0, 40); touch(); }
export const Chips = () => { const s = useStore(); return s.attach.length > 0 && <div class="atts">{s.attach.map((p) => <span class="chip" key={p} title={p}><I n="paperclip" s={16} /><bdi>{base(p)}</bdi><button type="button" aria-label="הסרה" onClick={() => { store.attach = s.attach.filter((x) => x !== p); touch(); }}><I n="x" s={12} /></button></span>)}</div>; };

async function act(d) {
  const v = (d.paths || []).map(asFile), p = d.paths?.[0];
  if (d.verb === "go") location.hash = d.hash;
  if (!p) return;
  if (d.verb === "ask") { attach(d.paths); go("chat"); }
  if (d.verb === "organize") { attach([p]); go("chat", { text: "ארגן את התיקייה הזו והצג לי מה ישתנה" }); }
  if (d.verb === "open") go("files", { path: p });
  if (d.verb === "map") go("reports", { tab: "map", path: p });
  if (d.verb === "rename") smartRename(v);
  if (d.verb === "read") readText(v);
  if (d.verb === "tools") toolsDialog(v);
  if (d.verb === "private") setPrivate(v, true);
}
const drain = () => api("inbox").then((v) => v.forEach(act), () => {});
export function useShellEvents() {
  const [over, setOver] = useState(0);
  useEffect(() => {
    drain();
    const f = [
      on("do", drain),
      on("apply", (d) => api("setting", d).catch(() => {})),
      on("navigate", (d) => { const back = location.hash; location.hash = d.hash; if (back.startsWith("#/chat")) toast("סדרנא פתחה את המסך", "info", ["חזרה לשיחה", () => { location.hash = link("chat", { id: d.conv }); }]); }),
      on("drag", (d) => { setOver(d.on ? d.count : 0); if (d.paths?.length) { attach(d.paths); if (route().page !== "chat") go("chat"); } }),
    ];
    return () => f.forEach((x) => x());
  }, []);
  return over > 0 && <div class="dropzone"><div><I n="paperclip" s={48} /><h2>שחררו כדי לצרף לשיחה</h2><p>הקבצים נשארים במקומם. סדרנא תקבל רק את המיקום שלהם.</p></div></div>;
}

/* ---------- חיפוש מהיר ---------- */
export function Quick() {
  const s = useStore();
  const [t, setT] = useState(""), [r, setR] = useState(null), [i, setI] = useState(0), n = useRef(0);
  const close = (x = {}) => api("quick_close", x).catch(() => {});
  useEffect(() => { const k = (e) => e.key === "Escape" && close(); addEventListener("keydown", k); return () => removeEventListener("keydown", k); }, []);
  useEffect(() => {
    const id = ++n.current;
    if (!t.trim()) { setR(null); return; }
    const h = setTimeout(() => api("search", { text: t, natural: true, limit: 8 }).then((x) => { if (id === n.current) { setR(x); setI(0); } }, () => {}), 130);
    return () => clearTimeout(h);
  }, [t]);
  if (!s.boot) return <Load />;
  if (s.boot.locked) return <Lock quick />;
  const v = r?.items || [];
  const open = (f) => { openFile(f.path); close(); };
  const all = () => close({ main: true, go: link("files", { tab: "search", q: t }) });
  const ask = () => api("chat_send", { text: t }).then((x) => close({ main: true, go: link("chat", { id: x.conv }) }), fail);
  const key = (e) => {
    const m = v.length + 2;
    if (e.key === "ArrowDown") { e.preventDefault(); setI((i + 1) % m); }
    if (e.key === "ArrowUp") { e.preventDefault(); setI((i - 1 + m) % m); }
    if (e.key === "Enter" && t.trim()) { if (v[i]) { if (e.ctrlKey) { api("reveal", { path: v[i].path }); close(); } else open(v[i]); } else if (i === v.length) all(); else ask(); }
  };
  return (
    <div class="quick">
      <div class="asker"><I n="magnifying-glass" s={24} /><input autofocus ref={(e) => { if (e && !e.dataset.f) { e.dataset.f = 1; e.focus(); } }} value={t} placeholder="חיפוש קובץ, או שאלה לסדרנא" aria-label="חיפוש מהיר" onInput={(e) => setT(e.currentTarget.value)} onKeyDown={key} /></div>
      {t.trim() ? <div class="drop flat">{v.map((f, k) => <button type="button" key={f.path} class={k === i ? "on" : ""} onMouseEnter={() => setI(k)} onClick={() => open(f)}><FileIcon f={f} s={34} /><span class="grow"><b dir="auto">{f.name}</b><Path p={parent(f.path)} /></span></button>)}
        {r && !v.length && <p class="muted pad">לא נמצאו קבצים מתאימים</p>}<hr />
        <button type="button" class={i === v.length ? "on" : ""} onClick={all}><I n="list-magnifying-glass" /><span class="grow">כל התוצאות</span></button><button type="button" class={i === v.length + 1 ? "on" : ""} onClick={ask}><I n="chats" /><span class="grow">לשאול את סדרנא</span></button></div>
        : <p class="muted pad">Enter לפתיחה, Ctrl+Enter להצגה בתיקייה, Esc לסגירה</p>}
    </div>
  );
}

/* ---------- סיור היכרות ---------- */
const TOUR = [
  ["home", "דף הבית", "כאן רואים את מצב המחשב, קבצים אחרונים ומה מחכה לכם. אפשר לבחור אילו כרטיסים יוצגו ובאיזה סדר."],
  ["chat", "שיחה", "מבקשים במילים: לסדר תיקייה, למצוא מסמך, לשאול על קובץ. אפשר גם לגרור לכאן קבצים מהמחשב."],
  ["files", "קבצים", "סייר, חיפוש בתוך התוכן, כפילויות והשוואת תיקיות. בתפריט של כל קובץ יש גם כלי PDF, המרת תמונות וקריאת טקסט."],
  ["projects", "פרויקטים", "קבצים ששייכים לאותה עבודה מרוכזים יחד, עם משימות, ציר זמן וסיכום."],
  ["automations", "אוטומציות", "מגדירים פעם אחת מה לעשות ומתי. לפני ההפעלה אפשר לבצע הרצת ניסיון שלא משנה דבר."],
  ["reports", "דוחות וגיבויים", "מה תופס מקום, מה השתנה, ואיפה הגיבויים. מכאן גם משחזרים גרסה קודמת של קובץ."],
  ["history", "היסטוריה ושחזור", "כל פעולה נרשמת, וכמעט כל פעולה אפשר לבטל. מה שהוסר מחכה בסל השחזור."],
  ["settings", "הגדרות", "חיבור ל-Gemini, תיקיות, פרטיות, מראה, קיצור מקשים ועדכונים."],
];
export function Tour() {
  const s = useStore();
  const [i, setI] = useState(0), [r, setR] = useState(null);
  const t = TOUR[i];
  useEffect(() => { if (!s.tour) return; go(t[0]); const f = () => { const e = document.querySelector(`nav a[href="#/${t[0]}"].nv`); setR((e?.offsetParent ? e : document.querySelector("nav .more"))?.getBoundingClientRect()); }; f(); const h = setTimeout(f, 80); addEventListener("resize", f); return () => { clearTimeout(h); removeEventListener("resize", f); }; }, [i, s.tour]);
  if (!s.tour || !r) return null;
  const end = () => { store.tour = false; setI(0); touch(); go("home"); api("setting", { key: "tour_done", value: true }).catch(() => {}); };
  const rtl = document.documentElement.dir === "rtl";
  return (
    <div class="tour"><i style={{ left: r.left - 4, top: r.top - 4, width: r.width + 8, height: r.height + 8 }} />
      <div class="tbox" role="dialog" aria-label={t[1]} style={innerWidth <= 640 ? { bottom: innerHeight - r.top + 16, left: 12, right: 12, width: "auto" } : { top: Math.min(r.top, innerHeight - 250), ...(rtl ? { right: innerWidth - r.left + 18 } : { left: r.right + 18 }) }}>
        <small class="muted">{i + 1} מתוך {TOUR.length}</small><h3>{t[1]}</h3><p>{t[2]}</p>
        <div class="row"><Btn kind="pri" key={i} autofocus onClick={() => (i === TOUR.length - 1 ? end() : setI(i + 1))}>{i === TOUR.length - 1 ? "סיום" : "הבא"}</Btn>{i > 0 && <Btn onClick={() => setI(i - 1)}>הקודם</Btn>}<Btn kind="ghost" onClick={end}>דילוג</Btn></div>
      </div></div>
  );
}
export const startTour = () => { store.tour = true; touch(); };

/* ---------- הרצת ניסיון ---------- */
export function showDry(title, cmd, body) {
  const p = job(cmd, body, "dry");
  return dialog(({ close }) => {
    const [d, set] = useState(null), [err, setErr] = useState("");
    useEffect(() => { p.then(set, (e) => setErr(e.message)); }, []);
    return (
      <Modal title="הרצת ניסיון" sub={title} wide="mid" close={() => close()} foot={<Btn onClick={() => close()}>סגירה</Btn>}>
        <div class="note"><I n="test-tube" /><span>כך תיראה ההרצה. דבר לא השתנה בקבצים.</span></div>
        {err || d?.error ? <div class="note bad"><I n="warning-circle" /><span>{err || d.error}</span></div> : null}
        {!d && !err && <Load />}
        {d && <>{d.notes?.map((n) => <p key={n}>{n}</p>)}
          {d.ops.length ? <PlanBody p={{ ops: d.ops.map((o, i) => ({ ...o, i })), counts: d.counts, status: "dry", bytes: 0 }} /> : !d.error && <p class="lead">{d.items ? "אף פעולה על קבצים לא נדרשת" : "לא נמצאו קבצים שמתאימים כרגע"}</p>}
          {d.total > d.ops.length && <p class="muted">מוצגות {d.ops.length} הראשונות מתוך {d.total}</p>}
          {d.output?.length > 0 && <Output run={{ output: d.output }} ro />}
          {d.log?.length > 0 && <details><summary>יומן והסברים</summary><ul class="log">{d.log.map((l, i) => <li key={i} class={l.kind || ""}>{l.item && <b dir="auto">{base(l.item)}</b>}<span>{l.text}</span></li>)}</ul></details>}</>}
      </Modal>
    );
  });
}

/* ---------- משימות ---------- */
const local = (t) => { if (!t) return ""; const d = new Date(t * 1000); return new Date(d - d.getTimezoneOffset() * 60000).toISOString().slice(0, 16); };
const stamp = (v) => (v ? Math.floor(new Date(v).getTime() / 1000) : null);
export const editTask = (t = {}) => dialog(({ close }) => {
  const [v, setV] = useState({ title: t.title || "", note: t.note || "", due: local(t.due), remind: local(t.remind) });
  const set = (k) => (e) => setV({ ...v, [k]: e.currentTarget.value });
  const save = () => api("task_save", { id: t.id, title: v.title, note: v.note, due: stamp(v.due), remind: stamp(v.remind), project_id: t.project_id }).then(() => close(true), fail);
  return (
    <Modal title={t.id ? "עריכת משימה" : "משימה חדשה"} close={() => close(null)} foot={<><Btn kind="pri" disabled={!v.title.trim()} onClick={save}>שמירה</Btn>{t.id && <Btn icon="trash" onClick={() => run("task_delete", { id: t.id }).then(() => close(true))}>מחיקה</Btn>}<Btn onClick={() => close(null)}>ביטול</Btn></>}>
      <Field label="מה לעשות"><input autofocus dir="auto" value={v.title} onInput={set("title")} onKeyDown={(e) => e.key === "Enter" && v.title.trim() && save()} /></Field>
      <Field label="פרטים"><textarea rows="2" dir="auto" value={v.note} onInput={set("note")} /></Field>
      <div class="grid2"><Field label="מועד"><input type="datetime-local" value={v.due} onInput={(e) => setV({ ...v, due: e.currentTarget.value, remind: v.remind || e.currentTarget.value })} /></Field><Field label="תזכורת" hint="התראה ב-Windows"><input type="datetime-local" value={v.remind} onInput={set("remind")} /></Field></div>
    </Modal>
  );
});
export function Tasks({ project, list, showProject }) {
  const q = useData(list ? null : "tasks", { project }, ["tasks"]);
  const v = list || q.data || [];
  return <>{v.map((t) => <div class={"lrow task" + (t.done ? " done" : "")} key={t.id}><Check on={!!t.done} title="סימון כבוצע" set={(on) => run("task_done", { id: t.id, on })} /><button type="button" class="grow" onClick={() => editTask(t)}><b dir="auto">{t.title}</b>{t.note && <small class="muted" dir="auto">{t.note}</small>}{showProject && t.project && <small class="muted" dir="auto">{t.project}</small>}</button>{t.due && <span class={"nowrap " + (!t.done && t.due * 1000 < Date.now() ? "t-bad" : "muted")}>{ago(t.due)}</span>}{t.remind && !t.done && <I n="bell" s={16} c="muted" title={dateTime(t.remind)} />}</div>)}</>;
}

/* ---------- הכתבה ---------- */
async function wav(blob) {
  const c = new AudioContext(), a = await c.decodeAudioData(await blob.arrayBuffer());
  c.close();
  const o = new OfflineAudioContext(1, Math.max(1, Math.ceil(a.duration * 16000)), 16000), s = o.createBufferSource();
  s.buffer = a; s.connect(o.destination); s.start();
  const d = (await o.startRendering()).getChannelData(0), b = new DataView(new ArrayBuffer(44 + d.length * 2));
  const w = (p, t) => [...t].forEach((x, i) => b.setUint8(p + i, x.charCodeAt(0)));
  w(0, "RIFF"); b.setUint32(4, 36 + d.length * 2, true); w(8, "WAVEfmt "); b.setUint32(16, 16, true); b.setUint16(20, 1, true); b.setUint16(22, 1, true); b.setUint32(24, 16000, true); b.setUint32(28, 32000, true); b.setUint16(32, 2, true); b.setUint16(34, 16, true); w(36, "data"); b.setUint32(40, d.length * 2, true);
  d.forEach((x, i) => b.setInt16(44 + i * 2, Math.max(-1, Math.min(1, x)) * 32767, true));
  return new Promise((r) => { const f = new FileReader(); f.onload = () => r(f.result.split(",")[1]); f.readAsDataURL(new Blob([b.buffer])); });
}
export function Voice({ put }) {
  const [st, set] = useState(""), rec = useRef(), [sec, setSec] = useState(0);
  useEffect(() => () => rec.current?.stream.getTracks().forEach((t) => t.stop()), []);
  useEffect(() => { if (st !== "on") return; setSec(0); const t = setInterval(() => setSec((x) => { if (x >= 119) setTimeout(() => rec.current?.stop()); return x + 1; }), 1000); return () => clearInterval(t); }, [st]);
  const start = async () => {
    let m;
    if (store.boot.features.record) {
      // במערכות האלה ההקלטה מתבצעת במעטפת
      try { await api("record", { op: "start" }); } catch (e) { return fail(e); }
      const drop = () => api("record", { op: "cancel" }).catch(() => {});
      rec.current = { stream: { getTracks: () => [{ stop: drop }] }, stop: async () => {
        rec.current = null; set("wait");
        try { const t = (await api("record", { op: "stop" })).text; if (t) put(t); else toast("לא נשמע דיבור בהקלטה", "info"); } catch (e) { fail(e); }
        set("");
      } };
      return set("on");
    }
    try { m = await navigator.mediaDevices.getUserMedia({ audio: true }); } catch { return toast("אין גישה למיקרופון. בדקו שהוא מחובר, ושב-Windows מותר לתוכנות להשתמש בו", "bad"); }
    const r = new MediaRecorder(m), c = [];
    r.ondataavailable = (e) => c.push(e.data);
    r.onstop = async () => {
      m.getTracks().forEach((t) => t.stop()); set("wait");
      try { const t = (await api("voice", { audio: await wav(new Blob(c)) })).text; if (t) put(t); else toast("לא נשמע דיבור בהקלטה", "info"); } catch (e) { fail(e); }
      set("");
    };
    rec.current = r; r.start(); set("on");
  };
  if (st === "on") return <Btn kind="danger" class="rec" icon="stop-fill" title="סיום ההקלטה" onClick={() => rec.current.stop()}>{`${Math.floor(sec / 60)}:${String(sec % 60).padStart(2, "0")}`}</Btn>;
  return <Btn icon="microphone" kind="ghost" busy={st === "wait"} title="הכתבה במקום הקלדה" onClick={start} />;
}

/* ---------- בקשות שמורות ---------- */
export function SavedPrompts({ text, put }) {
  const s = useStore();
  const v = s.boot.saved.filter((x) => x.kind === "prompt");
  const add = async () => { const n = await prompt("שמירת הבקשה", "שם", text.slice(0, 40), { yes: "שמירה" }); if (n) run("saved_add", { kind: "prompt", name: n, data: { text } }, "הבקשה נשמרה"); };
  const manage = () => dialog(({ close }) => { const s = useStore(); const v = s.boot.saved.filter((x) => x.kind === "prompt"); return <Modal title="בקשות שמורות" close={() => close()}>{v.map((x) => <div class="lrow" key={x.id}><span class="grow"><b dir="auto">{x.name}</b><small class="muted" dir="auto">{x.data.text}</small></span><Btn icon="trash" kind="ghost" title="מחיקה" onClick={() => run("saved_delete", { id: x.id })} /></div>)}{!v.length && <p class="muted">אין בקשות שמורות</p>}</Modal>; });
  return <Menu icon="bookmark-simple" title="בקשות שמורות" items={[...v.map((x) => ["chat-text", x.name, () => put(x.data.text, true)]), v.length > 0 && "-", text.trim() ? ["plus", "שמירת הבקשה הנוכחית", add] : v.length === 0 && ["info", "כתבו בקשה כדי לשמור אותה", () => {}], v.length > 0 && ["list-checks", "ניהול", manage]]} />;
}

