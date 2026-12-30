import { useState } from "preact/hooks";
import { reboot, run, useStore } from "../lib.js";
import { Btn, Check, I, Path, pickFolder, placeIcon } from "../ui.jsx";
import { KeyBox, LocalModel, Perms } from "./settings.jsx";
import { startTour } from "../shell.jsx";

export default function Onboarding() {
  const s = useStore();
  const known = s.boot.places.filter((p) => !["drive", "usb"].includes(p.place));
  const ok = !s.boot.features.perms || s.boot.features.perms.files;
  const [step, setStep] = useState(0);
  const [sel, setSel] = useState(new Set(known.filter((p) => ["downloads", "documents", "desktop", "pictures"].includes(p.place)).map((p) => p.path)));
  const [more, setMore] = useState([]);
  const [auto, setAuto] = useState(true);
  const folders = async () => { for (const p of [...sel]) if (!s.boot.roots.some((r) => r.path === p)) await run("root_add", { path: p }); setStep(1); };
  const finish = async () => { await run("autostart", { on: auto }); await run("setting", { key: "onboarded", value: true }); location.hash = "#/home"; await reboot(); startTour(); };
  const tog = (p, v) => { const n = new Set(sel); v ? n.add(p) : n.delete(p); setSel(n); };
  return (
    <div class="onb">
      <div class="onbox">
        <img src="/logo.png" width="76" height="76" alt="" />
        {step === 0 && !ok && <><h1>ברוכים הבאים לסדרנא</h1><p>כדי לסרוק ולסדר קבצים, Android מבקשת מכם לאשר לסדרנא גישה אליהם. הסריקה מתבצעת במחשב בלבד.</p><Perms only={["files", "notify", "battery"]} /></>}
        {step === 0 && ok && <><h1>ברוכים הבאים לסדרנא</h1><p>בחרו אילו תיקיות סדרנא תכיר. הסריקה מתבצעת במחשב בלבד, והקבצים נשארים במקומם.</p>
          <div class="pickl">{[...known, ...more.map((p) => ({ path: p, name: p }))].map((p) => <label key={p.path}><Check on={sel.has(p.path)} set={(v) => tog(p.path, v)} title={p.name} /><I n={placeIcon(p)} s={24} /><span class="grow"><b dir="auto">{p.name}</b><Path p={p.path} /></span></label>)}</div>
          <div class="row"><Btn kind="pri big" disabled={!sel.size} onClick={folders}>המשך</Btn><Btn icon="folder-plus" onClick={() => pickFolder("", "איזו תיקייה או כונן להוסיף?").then((p) => { if (p && !sel.has(p)) { if (!known.some((k) => k.path === p) && !more.includes(p)) setMore([...more, p]); tog(p, true); } })}>תיקייה או כונן נוסף</Btn></div></>}
        {step === 1 && <><h1>חיבור ל-Gemini</h1><p>המפתח מאפשר לשוחח עם סדרנא בחופשיות, לבנות אוטומציות וכלים במילים, ולמיין לפי תוכן. אפשר לדלג: חיפוש, כפילויות, השוואות ואוטומציות פועלים גם בלעדיו.</p>
          <KeyBox done={() => setStep(2)} />{s.boot.local.engine && <details class="keyguide" open={s.boot.local.on}><summary>או מודל שרץ במחשב, ללא מפתח וללא אינטרנט</summary><LocalModel /></details>}<div class="row"><Btn onClick={() => setStep(2)}>{s.boot.has_key || s.boot.local.on ? "המשך" : "דילוג בינתיים"}</Btn></div></>}
        {step === 2 && <><h1>הכול מוכן</h1><p>הסריקה כבר פועלת ברקע. כל שינוי בקבצים יוצג לאישורכם לפני הביצוע, ואפשר לבטל אותו גם אחר כך.</p>
          <Check on={auto} set={setAuto}>{s.boot.os === "android" ? "להפעיל את סדרנא ברקע עם הדלקת המכשיר, כדי שאוטומציות יפעלו תמיד" : "להפעיל את סדרנא ברקע עם עליית Windows, כדי שאוטומציות יפעלו תמיד"}</Check><div class="row"><Btn kind="pri big" onClick={finish}>כניסה לסדרנא</Btn></div></>}
      </div>
    </div>
  );
}
