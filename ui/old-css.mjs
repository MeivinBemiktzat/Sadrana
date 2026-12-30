// גרסת עיצוב לרכיבי דפדפן ישנים (Android 7 ללא עדכוני WebView, כרום 51): בלי grid, gap, min/max, מאפיינים לוגיים ובוררים חדשים.
export function oldCss(css) {
  const base = {}; // לכל בורר: התכונות שנקבעו לו, כדי להבין שינוי חלקי בתוך media
  const split = (s, sep) => { const o = [""]; let d = 0; for (const c of s) { if (c === "(" || c === "[") d++; if (c === ")" || c === "]") d--; if (c === sep && !d) o.push(""); else o[o.length - 1] += c; } return o.filter(Boolean); };
  const LOG = { "margin-inline-start": "-webkit-margin-start", "margin-inline-end": "-webkit-margin-end", "padding-inline-start": "-webkit-padding-start", "padding-inline-end": "-webkit-padding-end", "border-inline-start": "-webkit-border-start", "border-inline-end": "-webkit-border-end" };
  const two = (v) => { const p = split(v, " "); return [p[0], p[1] ?? p[0]]; };
  const px = (v) => +(v.match(/(\d+)px/)?.[1] ?? 0);
  const expand = (sel) => split(sel, ",").flatMap((s) => { const m = s.match(/:is\(([^)]*)\)/); return m ? m[1].split(",").flatMap((x) => expand(s.replace(m[0], x))) : [s]; });

  function rule(sels, body) {
    const D = {}, out = [], side = [], kids = [];
    for (const d of split(body, ";")) { const i = d.indexOf(":"); D[d.slice(0, i)] = d.slice(i + 1); }
    const B = Object.assign({}, base[sels[0]], D);
    sels.forEach((s) => { base[s] = { ...base[s], ...D }; });
    const put = (k, v) => out.push(`${k}:${v}`);
    for (const [k, v] of Object.entries(D)) {
      const m = v.match(/^(min|max)\((.*)\)( !important)?$/);
      if (LOG[k]) put(LOG[k], v);
      else if (k === "padding-inline") { const [a, b] = two(v); put("-webkit-padding-start", a); put("-webkit-padding-end", b); }
      else if (k === "margin-inline") { const [a, b] = two(v); put("-webkit-margin-start", a); put("-webkit-margin-end", b); }
      else if (k === "padding-block") { const [a, b] = two(v); put("padding-top", a); put("padding-bottom", b); }
      else if (k === "inset-block") { const [a, b] = two(v); put("top", a); put("bottom", b); }
      else if (k === "inset-inline-start") side.push(["right", "left", v]);
      else if (k === "inset-inline-end") side.push(["left", "right", v]);
      else if (k === "inset-inline") { const [a, b] = two(v); side.push(["right", "left", a], ["left", "right", b]); }
      else if (/^(gap|place-|justify-items|grid-)/.test(k)) continue;
      else if (k === "display" && v === "grid") put(k, "flex");
      else if (k === "overflow-wrap") put("word-break", "break-word");
      else if (m && /^(width|height|max-width|max-height)$/.test(k)) {
        const [a, b] = split(m[2], ","), dim = k.replace("max-", "");
        const val = b.replace(/m(in|ax)\(([^,]*),(.*)\)/, "$3");
        put(k, val); if (dim === k) put(`${m[1] === "min" ? "max" : "min"}-${dim}`, a);
      } else put(k, v.replace(/\bfit-content\b/, "-webkit-fit-content"));
    }
    if (D["grid-column"]) put("flex-basis", "100%");
    const grid = B.display === "grid", cols = B["grid-template-columns"];
    let mode = grid ? "col" : B["flex-direction"]?.startsWith("column") ? "col" : B["flex-wrap"] === "wrap" ? "wrap" : "row";
    if (grid && (D.display || D["grid-template-columns"])) {
      const auto = cols?.match(/^repeat\(auto-[a-z]+,minmax\((.*),1fr\)\)$/), t = cols && !auto ? split(cols.replace(/repeat\((\d+),([^)]*)\)/g, (_, n, x) => Array(+n).fill(x).join(" ")), " ") : [];
      if (auto) { mode = "wrap"; put("flex-flow", "row wrap"); kids.push([":nth-child(n)", `flex:1 1 ${px(auto[1])}px;min-width:0`]); }
      else if (t.length > 1 && t.every((x) => x === "1fr")) { mode = "wrap"; put("flex-flow", "row wrap"); kids.push([":nth-child(n)", `flex:1 1 ${Math.floor(100 / t.length) - 8}%;min-width:0`]); }
      else if (t.length > 1) { mode = "row"; put("flex-flow", "row nowrap"); t.forEach((x, i) => kids.push([`:nth-child(${i + 1})`, x.endsWith("fr") ? `flex:${parseFloat(x)} 1 0px;min-width:0` : x === "auto" ? "flex:0 1 auto" : `flex:0 0 ${x.match(/^minmax\(.*,(.*)\)$/)?.[1] ?? x}`])); }
      else { put("flex-flow", "column nowrap"); if (cols) kids.push([":nth-child(n)", "flex:0 0 auto;width:auto"]); }
    } else if (grid) mode = cols && cols !== "1fr" ? (/auto-|^1fr 1fr$/.test(cols) ? "wrap" : "row") : "col";
    const mid = D["place-items"] || D["place-content"];
    if (mid) { const [a, b] = two(mid), f = (x) => ({ start: "flex-start", end: "flex-end" })[x] || x; put("justify-content", f(a)); put("align-items", f(b)); }
    if (D["justify-items"]) put("align-items", D["justify-items"]);
    if (D.gap || (B.gap && (D["flex-direction"] || D["flex-wrap"] || D["grid-template-columns"]))) {
      const [r, c] = two(B.gap), z = (x) => (x === "0" ? "0px" : x);
      if (mode === "col") kids.push([":nth-child(n)", `-webkit-margin-end:0;margin-bottom:${z(r)}`], [":last-child", "margin-bottom:0"]);
      else {
        kids.push(["*", `-webkit-margin-end:${z(c)}${mode === "wrap" ? `;margin-bottom:${z(r)}` : ""}`], ...(mode === "wrap" && grid ? [] : [[":last-child", "-webkit-margin-end:0"]]), [":first-child", `-webkit-margin-end:${z(c)}`]);
      }
    }
    const S = (f) => sels.map(f).join(","), res = [];
    if (out.length) res.push(...(sels.some((s) => /:(focus-within|-webkit|:)/.test(s)) ? sels.map((s) => `${s}{${out.join(";")}}`) : [`${S((s) => s)}{${out.join(";")}}`]));
    for (const [r, l, v] of side) res.push(`${S((s) => `[dir=rtl] ${s}`)}{${r}:${v}}`, `${S((s) => `[dir=ltr] ${s}`)}{${l}:${v}}`);
    // פסאודו-אלמנטים אינם מכילים ילדים
    const own = sels.filter((s) => !s.includes("::"));
    if (own.length) for (const [k, v] of kids) res.push(`${own.map((s) => `${s}>${k}`).join(",")}{${v}}`);
    return res.join("\n");
  }
  function block(t) {
    const out = [];
    for (let i = 0; i < t.length;) {
      const a = t.indexOf("{", i);
      if (a < 0) break;
      let d = 1, j = a + 1;
      for (; d; j++) d += t[j] === "{" ? 1 : t[j] === "}" ? -1 : 0;
      const head = t.slice(i, a).trim(), body = t.slice(a + 1, j - 1);
      i = j;
      if (head.startsWith("@media")) out.push(`${head}{${block(body)}}`);
      else if (head.startsWith("@")) out.push(`${head}{${body}}`);
      else { const s = expand(head).filter((x) => !x.includes(":has(")).map((x) => x.replace(/:focus-visible/g, ":focus")); if (s.length) out.push(rule(s, body)); }
    }
    return out.join("\n");
  }
  return block(css) + `
.btn>.i:only-child,.nv>.i:only-child{-webkit-margin-end:0!important}
.onb{justify-content:flex-start}.onb>.onbox{margin:auto;flex-shrink:0}.onbox>*{flex-shrink:0}
@media(max-width:640px){.onb>.onbox{margin:0;min-height:100%}}
.grow{min-width:0}dl{display:block}dl>dd{margin:0 0 8px!important}
`;
}
