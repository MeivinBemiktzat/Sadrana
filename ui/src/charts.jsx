import { useEffect, useRef, useState } from "preact/hooks";
import { dayShort, KIND, kindColor, kindHe, num, nFiles, OTHER, size, LRI, PDI } from "./lib.js";
import { I } from "./ui.jsx";
import { en } from "./i18n.js";

function useWidth() {
  const ref = useRef(), [w, set] = useState(600);
  useEffect(() => { const o = new ResizeObserver(([e]) => set(Math.max(200, e.contentRect.width))); o.observe(ref.current); return () => o.disconnect(); }, []);
  return [ref, w];
}
const ORDER = ["document", "image", "video", "audio", "archive", "code", "spreadsheet", "presentation"];

/** המדף: חלוקת האחסון לפי סוג, כשרוחב כל כרך הוא חלקו בנפח. */
export function Shelf({ kinds, by = "bytes", pick }) {
  const [tip, setTip] = useState(null);
  const m = Object.fromEntries(kinds.map((k) => [k.kind, k]));
  const rest = kinds.filter((k) => !ORDER.includes(k.kind)).reduce((a, k) => ({ files: a.files + k.files, bytes: a.bytes + k.bytes }), { files: 0, bytes: 0 });
  const v = [...ORDER.filter((k) => m[k]).map((k) => ({ ...m[k], label: kindHe(k), c: kindColor(k), icon: KIND[k][0] })), ...(rest.files ? [{ kind: "", ...rest, label: "אחר", c: OTHER, icon: "file" }] : [])];
  const total = v.reduce((a, k) => a + k[by], 0) || 1;
  const cur = tip != null && v[tip];
  return (
    <div class="shelf">
      <div class="spines" onMouseLeave={() => setTip(null)}>
        {v.map((k, i) => (
          <button type="button" key={k.label} style={{ flexGrow: Math.max(k[by] / total, 0.004) * 1000, background: k.c }} class={cur && tip !== i ? "dim" : ""} aria-label={`${k.label}: ${nFiles(k.files)}, ${size(k.bytes)}`}
            onMouseEnter={() => setTip(i)} onFocus={() => setTip(i)} onClick={() => k.kind && pick?.(k.kind)} />
        ))}
      </div>
      <div class="legend">{v.map((k, i) => (
        <button type="button" key={k.label} class={tip === i ? "on" : ""} onMouseEnter={() => setTip(i)} onMouseLeave={() => setTip(null)} onClick={() => k.kind && pick?.(k.kind)}>
          <i style={{ background: k.c }} /><span>{k.label}</span><b>{size(k.bytes)}</b><small>{nFiles(k.files)}</small></button>
      ))}</div>
    </div>
  );
}

/** עמודות אופקיות: שם, אורך יחסי וערך. */
export function Bars({ rows, value = (r) => r.bytes, fmt = size, label, color = "var(--chart)", pick, sub }) {
  const max = Math.max(...rows.map(value), 1);
  if (!rows.length) return <p class="muted">אין עדיין נתונים</p>;
  return (
    <div class="bars">{rows.map((r, i) => (
      <button type="button" key={i} disabled={!pick} onClick={() => pick?.(r)} title={`${label(r)}: ${fmt(value(r))}${sub ? ", " + sub(r) : ""}`}>
        <span class="bl" dir="auto">{label(r)}</span><span class="bt"><i style={{ width: `${Math.max((value(r) / max) * 100, 0.6)}%`, background: typeof color === "function" ? color(r) : color }} /></span><b>{fmt(value(r))}</b>
      </button>
    ))}</div>
  );
}

const nice = (m) => { if (m <= 4) return 4; const p = 10 ** Math.floor(Math.log10(m)); const f = m / p; return (f <= 1 ? 1 : f <= 2 ? 2 : f <= 4 ? 4 : f <= 5 ? 5 : 10) * p; };
const niceB = (m) => { let u = 1; while (m / u >= 1024) u *= 1024; return Math.min(nice(m / u), 1024) * u; };

/** תרשים לאורך זמן: קו לסדרה אחת, עמודות מוערמות לכמה סדרות. הזמן מתקדם מימין לשמאל. */
export function Time({ rows, series, kind = "line", fmt = num, h = 200, bytes }) {
  const [ref, w] = useWidth();
  const [at, setAt] = useState(null);
  const [table, setTable] = useState(false);
  const L = 58, B = 26, T = 10;
  const iw = w - L - 8, ih = h - B - T;
  const sum = (r) => series.reduce((a, s) => a + (r[s.k] || 0), 0);
  const top = (bytes ? niceB : nice)(Math.max(...rows.map((r) => (kind === "line" ? Math.max(...series.map((s) => r[s.k] || 0)) : sum(r))), 1));
  const n = rows.length;
  const flip = (x) => (en ? L + x : w - 8 - x);
  const X = (i) => flip(kind === "line" ? (n < 2 ? iw / 2 : (i / (n - 1)) * iw) : ((i + 0.5) / n) * iw);
  const Y = (v) => T + ih - (v / top) * ih;
  const bw = Math.min(24, Math.max(2, iw / n - 4));
  const step = Math.ceil(n / Math.max(2, Math.floor(iw / 90)));
  const move = (e) => {
    const b = e.currentTarget.getBoundingClientRect(), x = en ? e.clientX - b.left - L : w - 8 - (e.clientX - b.left);
    setAt(Math.max(0, Math.min(n - 1, kind === "line" ? Math.round((x / iw) * (n - 1)) : Math.floor((x / iw) * n))));
  };
  return (
    <div class="chart" ref={ref}>
      <div class="chead">{series.length > 1 ? <div class="keys">{series.map((s) => <span key={s.k}><i style={{ background: s.c }} />{s.t}</span>)}</div> : <span />}
        {n > 0 && <button type="button" class="linkbtn" onClick={() => setTable(!table)}><I n={table ? "chart-line" : "table"} s={16} />{table ? "תרשים" : "טבלה"}</button>}</div>
      {!n ? <p class="muted">הנתונים ייאספו מעכשיו, ויוצגו כאן לאורך הזמן</p> : table ? (
        <div class="tablewrap short"><table><thead><tr><th>יום</th>{series.map((s) => <th>{s.t}</th>)}</tr></thead><tbody>{[...rows].reverse().map((r) => <tr key={r.day}><td>{dayShort(r.day)}</td>{series.map((s) => <td>{fmt(r[s.k])}</td>)}</tr>)}</tbody></table></div>
      ) : (
        <div class="plot">
          <svg width={w} height={h} onMouseMove={move} onMouseLeave={() => setAt(null)} role="img" aria-label={series.map((s) => s.t).join(", ") + " לאורך זמן"}>
            {[0, 0.25, 0.5, 0.75, 1].map((f) => <g key={f}><line x1={L} x2={w - 8} y1={Y(top * f)} y2={Y(top * f)} class="grid" /><text x={L - 8} y={Y(top * f) + 4} text-anchor="end" direction="ltr">{fmt(top * f).replace(/[${LRI}${PDI}]/g, "")}</text></g>)}
            {rows.map((r, i) => i % step === 0 && <text key={i} x={X(i)} y={h - 6} text-anchor="middle" direction={en ? "ltr" : "rtl"}>{dayShort(r.day)}</text>)}
            {kind === "line" ? series.map((s) => <g key={s.k}>
              <path d={rows.map((r, i) => `${i ? "L" : "M"}${X(i)},${Y(r[s.k] || 0)}`).join("")} fill="none" stroke={s.c} stroke-width="2" stroke-linejoin="round" stroke-linecap="round" />
              {(at != null || n === 1) && <circle cx={X(at ?? 0)} cy={Y(rows[at ?? 0][s.k] || 0)} r="5" fill={s.c} stroke="var(--card)" stroke-width="2" />}</g>)
              : rows.map((r, i) => { let y = 0; const vis = series.filter((s) => r[s.k] > 0); return vis.map((s, j) => {
                const a = Y(y), v = r[s.k]; y += v;
                const b = Y(y), hh = Math.max(a - b - (j ? 2 : 0), 1.5), rr = j === vis.length - 1 ? Math.min(4, hh, bw / 2) : 0, x = X(i) - bw / 2;
                return <path key={i + s.k} opacity={at != null && at !== i ? 0.45 : 1} fill={s.c} d={`M${x},${b + hh}V${b + rr}q0,${-rr} ${rr},${-rr}h${bw - 2 * rr}q${rr},0 ${rr},${rr}V${b + hh}Z`} />;
              }); })}
            {at != null && kind === "line" && <line x1={X(at)} x2={X(at)} y1={T} y2={T + ih} class="cross" />}
          </svg>
          {at != null && <div class="tip" style={{ left: Math.max(70, Math.min(w - 70, X(at))), top: 0 }}><b>{dayShort(rows[at].day)}</b>{series.map((s) => <span key={s.k}><i style={{ background: s.c }} />{s.t}<em>{fmt(rows[at][s.k])}</em></span>)}</div>}
        </div>
      )}
    </div>
  );
}

/* חלוקת מלבן לפי נפח, כשהצלעות קרובות ככל האפשר לריבוע */
function squarify(v, x, y, w, h) {
  const out = [];
  let i = 0, rest = v.reduce((a, r) => a + r.bytes, 0);
  while (i < v.length && w > 1 && h > 1 && rest > 0) {
    const side = Math.min(w, h), k = (w * h) / rest;
    let sum = 0, best = Infinity, j = i;
    for (; j < v.length; j++) {
      const s = sum + v[j].bytes * k, hi = v[i].bytes * k, lo = v[j].bytes * k;
      const r = Math.max((side * side * hi) / (s * s), (s * s) / (side * side * Math.max(lo, 1e-6)));
      if (r > best) break;
      best = r; sum = s;
    }
    const t = sum / side;
    let o = 0;
    for (; i < j; i++) { const l = (v[i].bytes * k) / t; out.push(w >= h ? { r: v[i], x, y: y + o, w: t, h: l } : { r: v[i], x: x + o, y, w: l, h: t }); o += l; rest -= v[i].bytes; }
    if (w >= h) { x += t; w -= t; } else { y += t; h -= t; }
  }
  return out;
}
/** מפת גודל: שטח כל מלבן הוא חלקו בנפח. */
export function SizeMap({ items, pick }) {
  const [ref, w] = useWidth();
  const [tip, setTip] = useState(null);
  const h = 440, total = items.reduce((a, r) => a + r.bytes, 0) || 1;
  const big = items.filter((r) => r.bytes / total > 0.002), cut = items.filter((r) => r.bytes / total <= 0.002);
  const v = cut.length ? [...big, { name: "פריטים קטנים", rest: 1, files: cut.reduce((a, r) => a + (r.files || 1), 0), bytes: cut.reduce((a, r) => a + r.bytes, 0) }].filter((r) => r.bytes > 0) : big;
  return (
    <div class="smap" ref={ref} style={{ height: h }}>{squarify([...v].sort((a, b) => b.bytes - a.bytes), 0, 0, w, h).map(({ r, x, y, w: a, h: b }) => (
      <button type="button" key={r.path || "rest"} disabled={r.rest} class={r.dir ? "d" : ""} style={{ insetInlineStart: x, top: y, width: Math.max(a - 2, 1), height: Math.max(b - 2, 1), ...(r.dir || r.rest ? {} : { "--k": kindColor(r.kind) }) }}
        onMouseEnter={() => setTip(r)} onMouseLeave={() => setTip(null)} onFocus={() => setTip(r)} onClick={() => pick(r)} aria-label={`${r.name}: ${size(r.bytes)}`}>
        {a > 64 && b > 30 && (r.rest ? <b>{r.name}</b> : <b dir="auto">{r.name}</b>)}{a > 64 && b > 50 && <small>{size(r.bytes)}</small>}</button>
    ))}
      {tip && <div class="maptip"><bdi>{tip.name}</bdi><b>{size(tip.bytes)}</b><span>{((tip.bytes / total) * 100).toFixed(1)}%</span>{(tip.dir || tip.rest) && <span>{nFiles(tip.files)}</span>}</div>}</div>
  );
}
