import { useEffect, useMemo, useRef, useState } from "preact/hooks";
import icons from "icons";
import { ago, ask, go, KIND, kindColor, link, num, nFiles, projColor, run, useData, useStore } from "../lib.js";
import { Btn, confirm, Empty, FileLine, Head, I, Path, Select, showFile, Tabs, View } from "../ui.jsx";

const LT = { same: "תוכן זהה", version: "גרסאות", similar: "נושא דומה", mention: "אזכור", contains: "תוכן ארכיון", topic: "נושא", member: "שייך לפרויקט", cross: "בין פרויקטים" };

function Graph({ data, focus }) {
  const wrap = useRef(), g = useRef();
  const [sel, setSel] = useState(null), [size, setSize] = useState([800, 560]);
  const [types, setTypes] = useState(new Set());
  const view = useRef({ x: 0, y: 0, k: 1 });
  const sim = useMemo(() => {
    const m = {};
    const nodes = data.nodes.map((n, i) => { const a = i * 2.4, r = 22 * Math.sqrt(i + 1); return (m[n.id] = { ...n, x: Math.cos(a) * r, y: Math.sin(a) * r, vx: 0, vy: 0, deg: 0, r: n.type === "project" ? 24 : n.type === "topic" ? 11 : 15 }); });
    const links = data.links.filter((l) => m[l.a] && m[l.b]).map((l) => { m[l.a].deg++; m[l.b].deg++; return { ...l, s: m[l.a], t: m[l.b] }; });
    return { nodes, links, m, heat: 1 };
  }, [data]);
  const kinds = [...new Set(sim.links.map((l) => l.type))];
  const paint = () => {
    const el = g.current; if (!el) return;
    const v = view.current;
    el.setAttribute("transform", `translate(${size[0] / 2 + v.x},${size[1] / 2 + v.y}) scale(${v.k})`);
    el.classList.toggle("far", v.k < 0.75 && sim.nodes.length > 40);
    const L = el.querySelectorAll("line"), N = el.querySelectorAll("g.n");
    sim.links.forEach((l, i) => { const e = L[i]; if (e) { e.setAttribute("x1", l.s.x); e.setAttribute("y1", l.s.y); e.setAttribute("x2", l.t.x); e.setAttribute("y2", l.t.y); } });
    sim.nodes.forEach((n, i) => N[i]?.setAttribute("transform", `translate(${n.x},${n.y})`));
  };
  const tick = () => {
    const { nodes, links } = sim, h = sim.heat;
    for (let i = 0; i < nodes.length; i++) for (let j = i + 1; j < nodes.length; j++) {
      const a = nodes[i], b = nodes[j]; let dx = (a.x - b.x) * 0.62, dy = a.y - b.y, d = dx * dx + dy * dy || 1;
      if (d > 160000) continue;
      const f = (5200 * h) / d, q = Math.sqrt(d), near = Math.max(0, a.r + b.r + 34 - q) * 0.2;
      dx = 1.5 * (dx / q) * (Math.min(f, 14) + near); dy = (dy / q) * (Math.min(f, 14) + near);
      a.vx += dx; a.vy += dy; b.vx -= dx; b.vy -= dy;
    }
    for (const l of links) { const dx = l.t.x - l.s.x, dy = l.t.y - l.s.y, d = Math.hypot(dx, dy) || 1, f = ((d - 130) / d) * 0.09 * h / Math.sqrt(Math.min(l.s.deg, l.t.deg) || 1); l.s.vx += dx * f; l.s.vy += dy * f; l.t.vx -= dx * f; l.t.vy -= dy * f; }
    for (const n of nodes) { if (!n.fix) { n.vx -= n.x * 0.007 * h; n.vy -= n.y * 0.017 * h; n.x += n.vx; n.y += n.vy; } n.vx *= 0.55; n.vy *= 0.55; }
    sim.heat *= 0.985;
  };
  const raf = useRef(0);
  const wake = (h) => { sim.heat = Math.max(sim.heat, h); if (raf.current) return; const f = () => { tick(); paint(); raf.current = sim.heat > 0.03 ? requestAnimationFrame(f) : 0; }; raf.current = requestAnimationFrame(f); };
  const fit = () => {
    const xs = sim.nodes.map((n) => n.x), ys = sim.nodes.map((n) => n.y);
    const [x0, x1, y0, y1] = [Math.min(...xs) - 60, Math.max(...xs) + 60, Math.min(...ys) - 40, Math.max(...ys) + 50];
    const k = Math.min(1.4, size[0] / (x1 - x0), size[1] / (y1 - y0));
    view.current = { k, x: (-(x0 + x1) / 2) * k, y: (-(y0 + y1) / 2) * k };
  };
  useEffect(() => { const o = new ResizeObserver(([e]) => setSize([e.contentRect.width, e.contentRect.height])); o.observe(wrap.current); return () => o.disconnect(); }, []);
  useEffect(() => { for (let i = 0; i < 220; i++) tick(); fit(); setSel(focus ? sim.m["f" + focus] || null : null); setTypes(new Set()); paint(); return () => { cancelAnimationFrame(raf.current); raf.current = 0; }; }, [sim]);
  useEffect(() => { fit(); paint(); }, [size]);
  useEffect(() => { paint(); });
  const down = (e, n) => {
    e.stopPropagation(); e.preventDefault();
    const x0 = e.clientX, y0 = e.clientY, v = view.current, sx = n ? n.x : v.x, sy = n ? n.y : v.y; let moved = false;
    const mv = (ev) => { const dx = ev.clientX - x0, dy = ev.clientY - y0; if (Math.hypot(dx, dy) > 4) moved = true; if (!moved) return; if (n) { n.fix = true; n.x = sx + dx / v.k; n.y = sy + dy / v.k; wake(0.25); } else { v.x = sx + dx; v.y = sy + dy; } paint(); };
    const up = () => { removeEventListener("pointermove", mv); removeEventListener("pointerup", up); if (n) n.fix = false; if (!moved) setSel(n || null); };
    addEventListener("pointermove", mv); addEventListener("pointerup", up);
  };
  const zoom = (f, cx = 0, cy = 0) => { const v = view.current, k = Math.max(0.2, Math.min(4, v.k * f)), r = k / v.k; v.x = cx - (cx - v.x) * r; v.y = cy - (cy - v.y) * r; v.k = k; paint(); };
  useEffect(() => { const el = wrap.current; const w = (e) => { e.preventDefault(); const b = el.getBoundingClientRect(); zoom(e.deltaY < 0 ? 1.12 : 0.89, e.clientX - b.left - b.width / 2, e.clientY - b.top - b.height / 2); }; el.addEventListener("wheel", w, { passive: false }); return () => el.removeEventListener("wheel", w); }, []);
  const near = sel && new Set([sel.id, ...sim.links.filter((l) => l.s === sel || l.t === sel).flatMap((l) => [l.s.id, l.t.id])]);
  const shown = (l) => !types.size || types.has(l.type);
  const con = sel ? sim.links.filter((l) => (l.s === sel || l.t === sel) && shown(l)) : [];
  return (
    <div class="graph">
      <div class="gwrap" ref={wrap}>
        <svg width={size[0]} height={size[1]} onPointerDown={(e) => down(e, null)}><g ref={g}>
          {sim.links.map((l, i) => <line key={i} class={"e-" + l.type + (near && l.s !== sel && l.t !== sel ? " dim" : "") + (shown(l) ? "" : " hide")} />)}
          {sim.nodes.map((n) => <g key={n.id} class={`n ${n.type}${near && !near.has(n.id) ? " dim" : ""}${n === sel ? " sel" : ""}`} onPointerDown={(e) => down(e, n)} onDblClick={() => (n.type === "project" ? go("knowledge", { project: n.ref }) : n.type === "file" ? go("knowledge", { file: n.ref }) : go("files", { tab: "search", q: n.label }))}>
            <circle r={n.r} fill={n.type === "project" ? projColor(n.color) : n.type === "topic" ? "var(--soft)" : "var(--card)"} stroke={n.type === "file" ? kindColor(n.kind) : n.type === "topic" ? "var(--edge)" : "var(--card)"} />
            <svg x={-n.r * 0.58} y={-n.r * 0.58} width={n.r * 1.16} height={n.r * 1.16} viewBox="0 0 256 256" fill={n.type === "project" ? "var(--onpri)" : n.type === "topic" ? "var(--mute)" : kindColor(n.kind)} dangerouslySetInnerHTML={{ __html: icons[n.type === "project" ? "kanban" : n.type === "topic" ? "hash" : KIND[n.kind]?.[0] || "file"] }} />
            <text y={n.r + 14} text-anchor="middle">{n.label.length > 24 ? n.label.slice(0, 22) + "…" : n.label}</text></g>)}
        </g></svg>
        <div class="gctl"><Btn icon="plus" title="הגדלה" onClick={() => zoom(1.25)} /><Btn icon="minus" title="הקטנה" onClick={() => zoom(0.8)} /><Btn icon="corners-out" title="התאמה למסך" onClick={() => { fit(); paint(); }} /></div>
        <div class="gkeys">{kinds.map((k) => <button type="button" key={k} aria-pressed={types.has(k)} onClick={() => { const n = new Set(types); n.has(k) ? n.delete(k) : n.add(k); setTypes(n); }}><i class={"e-" + k} />{LT[k] || k}</button>)}</div>
      </div>
      <aside class="side">{sel ? <>
        <h3 dir="auto">{sel.label}</h3>{sel.path && <Path p={sel.path} />}
        <div class="row wrap">{sel.type === "file" && <><Btn icon="info" onClick={() => showFile(sel)}>פרטים</Btn><Btn icon="graph" onClick={() => go("knowledge", { file: sel.ref })}>מיקוד</Btn></>}{sel.type === "project" && <><Btn icon="kanban" onClick={() => go("projects", { id: sel.ref })}>לפרויקט</Btn><Btn icon="graph" onClick={() => go("knowledge", { project: sel.ref })}>מיקוד</Btn></>}{sel.type === "topic" && <Btn icon="magnifying-glass" onClick={() => go("files", { tab: "search", q: sel.label })}>קבצים בנושא</Btn>}</div>
        <h4>{num(con.length)} קשרים</h4>{con.map((l, i) => { const o = l.s === sel ? l.t : l.s; return <button type="button" class="fline" key={i} onClick={() => setSel(o)}><span class="grow"><b dir="auto">{o.label}</b><small class="muted">{l.reason || LT[l.type]}</small></span></button>; })}
      </> : <p class="muted">בחרו פריט בגרף כדי לראות למה הוא קשור ומדוע. לחיצה כפולה ממקדת את הגרף בפריט. גלגלת מגדילה ומקטינה.</p>}</aside>
    </div>
  );
}

export default function Knowledge({ q }) {
  const s = useStore();
  const tab = q.tab || "graph";
  const o = useData("knowledge", {}, ["job", "settings"]);
  const pr = useData("projects", {}, []);
  const g = useData(tab === "graph" ? "graph" : null, { project: q.project ? +q.project : null, file: q.file ? +q.file : null }, ["job"]);
  const [t, setT] = useState(""), [mem, setMem] = useState("");
  const addMem = (e) => { e.preventDefault(); if (mem.trim()) run("memory_add", { text: mem.trim() }, "נשמר").then(() => { setMem(""); o.reload(); }); };
  return (
    <div class="page">
      <Head title="מרכז הידע" sub="מה סדרנא מבינה על הקבצים, ומה קשור למה">{o.data?.built && <small class="muted">עודכן {ago(o.data.built)}</small>}<Btn icon="arrow-clockwise" busy={!!s.progress.knowledge} onClick={() => run("knowledge_build")}>עדכון המפה</Btn></Head>
      <form class="describe" onSubmit={(e) => { e.preventDefault(); if (t.trim()) ask(t.trim(), q.project ? `פרויקט: ${pr.data?.projects.find((p) => p.id === +q.project)?.name}` : undefined); }}><I n="chats" /><input value={t} aria-label="שאלה על הידע" onInput={(e) => setT(e.currentTarget.value)} placeholder={q.project ? "שאלה על כל הפרויקט, למשל: מה סוכם לגבי לוח הזמנים?" : "שאלה על כל מה שיש במחשב"} /><Btn type="submit" disabled={!t.trim()}>שאלה</Btn></form>
      <Tabs value={tab} set={(x) => go("knowledge", x === "graph" ? {} : { tab: x })} items={[["graph", "גרף קשרים"], ["topics", "נושאים"], ["memory", "זיכרון", o.data?.memory.length], ["changes", "מיקומים ושינויים"]]} />
      {tab === "graph" && <><div class="filters"><Select value={q.project} aria-label="פרויקט" set={(project) => go("knowledge", { project })} options={[["", "כל הפרויקטים"], ...(pr.data?.projects || []).map((p) => [String(p.id), p.name])]} />{q.file && <button type="button" class="chip" onClick={() => go("knowledge")}>ממוקד בקובץ<I n="x" s={12} /></button>}</div>
        <View q={g}>{(d) => d.nodes.length ? <Graph key={JSON.stringify([q.project, q.file])} data={d} focus={q.file} /> : <Empty icon="graph" title="עוד אין קשרים להצגה" text="הגרף נבנה מתוכן הקבצים: אזכורים, גרסאות, נושאים משותפים ופרויקטים." ><Btn icon="kanban" onClick={() => go("projects")}>לפרויקטים</Btn></Empty>}</View></>}
      {tab === "topics" && <View q={o}>{(d) => <><p>{nFiles(d.content)} נקראו והובנו{d.described ? `, ${num(d.described)} תמונות תוארו` : ""}.</p><div class="chips big">{d.topics.map(([w, n]) => <a key={w} href={link("files", { tab: "search", q: w })}>{w}<b>{num(n)}</b></a>)}</div>{!d.topics.length && <p class="muted">הנושאים יופיעו לאחר קריאת תוכן הקבצים.</p>}{d.errors.length > 0 && <><h3>קבצים שלא ניתן היה לקרוא</h3>{d.errors.map((e) => <div class="lrow" key={e.reason}><span class="grow">{e.reason}</span><b>{num(e.n)}</b></div>)}</>}</>}</View>}
      {tab === "memory" && <><p class="muted">העדפות ועובדות שסדרנא תזכור בכל שיחה. אפשר גם לומר בשיחה "זכור ש...".</p><form class="row" onSubmit={addMem}><input class="grow" value={mem} aria-label="זיכרון חדש" placeholder="למשל: חשבוניות של העסק נשמרות תמיד לפי חודש" onInput={(e) => setMem(e.currentTarget.value)} /><Btn type="submit" icon="plus" disabled={!mem.trim()}>הוספה</Btn></form>
        <View q={o}>{(d) => d.memory.length ? d.memory.map((m) => <div class="lrow" key={m.id}><I n="brain" /><span class="grow" dir="auto">{m.text}</span><small class="muted">{ago(m.ts)}</small><Btn icon="trash" kind="ghost" title="מחיקה" onClick={() => run("memory_delete", { id: m.id }).then(o.reload)} /></div>) : <Empty icon="brain" title="הזיכרון ריק" />}</View></>}
      {tab === "changes" && <Changes />}
    </div>
  );
}
import { CHANGE } from "../lib.js";
import { base } from "../lib.js";
function Changes() {
  const q = useData("changes", {}, ["files"]);
  const [f, setF] = useState(""), [k, setK] = useState("");
  return <View q={q}>{(v) => { const r = v.filter((c) => (!k || c.kind === k) && (c.path + (c.old_path || "")).toLowerCase().includes(f.toLowerCase())); return <><div class="filters"><input type="search" class="mini" placeholder="סינון לפי שם או נתיב" value={f} onInput={(e) => setF(e.currentTarget.value)} /><Select value={k} set={setK} aria-label="סוג שינוי" options={[["", "כל השינויים"], ...Object.entries(CHANGE).map(([a, b]) => [a, b[0]])]} /></div>
    {r.length ? <ul class="log">{r.map((c, i) => <li key={i}><I n={CHANGE[c.kind]?.[1] || "circle"} s={18} /><span class="grow">{CHANGE[c.kind]?.[0]} <b dir="auto">{base(c.path)}</b><Path p={c.path} />{c.old_path && <span class="fromto">היה ב־<Path p={c.old_path} /></span>}</span><small class="muted nowrap">{ago(c.ts)}</small></li>)}</ul> : <p class="muted">לא נרשמו שינויים. סדרנא רושמת מעכשיו כל קובץ שנוסף, השתנה, הועבר או הוסר.</p>}</>; }}</View>;
}
