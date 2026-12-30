/* השלמות לרכיבי דפדפן ישנים. נטען לפני שאר הקוד; בדפדפן עדכני אינו משנה דבר. */
const add = (o, k, v) => { if (!(k in o)) Object.defineProperty(o, k, { value: v, configurable: true, writable: true }); };
add(Object, "entries", (o) => Object.keys(o).map((k) => [k, o[k]]));
add(Object, "values", (o) => Object.keys(o).map((k) => o[k]));
add(Object, "fromEntries", (it) => { const o = {}; for (const [k, v] of it) o[k] = v; return o; });
add(Object, "getOwnPropertyDescriptors", (o) => { const r = {}; Reflect.ownKeys(o).forEach((k) => { r[k] = Object.getOwnPropertyDescriptor(o, k); }); return r; });
const at = function (i) { return this[i < 0 ? this.length + i : i]; };
add(Array.prototype, "at", at); add(String.prototype, "at", at);
add(Array.prototype, "flat", function (d = 1) { return this.reduce((a, x) => a.concat(Array.isArray(x) && d > 1 ? x.flat(d - 1) : x), []); });
add(Array.prototype, "flatMap", function (f) { return this.map(f).flat(); });
add(String.prototype, "padStart", function (n, c = " ") { let s = String(this); while (s.length < n) s = c + s; return s; });
add(String.prototype, "replaceAll", function (a, b) { return this.split(a).join(b); });
add(Promise.prototype, "finally", function (f) { return this.then((v) => Promise.resolve(f()).then(() => v), (e) => Promise.resolve(f()).then(() => { throw e; })); });
if (!window.ResizeObserver) window.ResizeObserver = class {
  constructor(f) { this.f = f; this.m = new Map(); }
  observe(e) {
    this.m.set(e, "");
    this.t = this.t || setInterval(() => this.look(), 300);
    setTimeout(() => this.look());
  }
  look() {
    let c = false;
    this.m.forEach((v, e) => { const r = e.getBoundingClientRect(), k = r.width + "," + r.height; if (k !== v) { this.m.set(e, k); c = true; } });
    if (c) this.f([...this.m.keys()].map((target) => ({ target, contentRect: target.getBoundingClientRect() })), this);
  }
  unobserve(e) { this.m.delete(e); if (!this.m.size) this.disconnect(); }
  disconnect() { clearInterval(this.t); this.t = 0; this.m.clear(); }
};
if (window.MediaQueryList && !MediaQueryList.prototype.addEventListener) MediaQueryList.prototype.addEventListener = function (_, f) { this.addListener(f); };
