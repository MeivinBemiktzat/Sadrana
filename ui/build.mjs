// בניית הממשק: איגוד הקוד, חילוץ האייקונים מהספרייה והעתקת הגופן.
import { build } from "esbuild";
import fs from "node:fs";
import path from "node:path";

const ICONS = "node_modules/@phosphor-icons/core/assets";
const out = "build";
fs.rmSync(out, { recursive: true, force: true });
fs.mkdirSync(out, { recursive: true });

// כל מחרוזת בקוד שהיא שם של אייקון בספריית Phosphor נכללת; שם שגוי ברכיב אייקון עוצר את הבנייה.
const src = fs.readdirSync("src", { recursive: true }).filter((f) => f.endsWith(".jsx") || f.endsWith(".js")).map((f) => fs.readFileSync(path.join("src", f), "utf8")).join("\n");
const file = (n) => {
  const m = n.match(/^(.*)-(fill|duotone|bold)$/);
  return m ? `${ICONS}/${m[2]}/${n}.svg` : `${ICONS}/regular/${n}.svg`;
};
const icons = {};
for (const [, n] of src.matchAll(/["']([a-z]+(?:-[a-z0-9]+)*)["']/g)) {
  if (icons[n] || !fs.existsSync(file(n))) continue;
  icons[n] = fs.readFileSync(file(n), "utf8").replace(/^<svg[^>]*>|<\/svg>\s*$/g, "");
}
for (const [, n] of src.matchAll(/(?:<I n|icon)(?:=|: )"([^"]+)"/g)) if (!icons[n]) throw new Error("אייקון לא קיים בספרייה: " + n);
if (/\p{Extended_Pictographic}/u.test(src)) throw new Error("נמצא אימוג'י בקוד הממשק");

await build({
  entryPoints: { app: "src/main.jsx" },
  bundle: true, minify: true, outdir: out, format: "iife", target: "chrome109",
  jsx: "automatic", jsxImportSource: "preact", legalComments: "none", external: ["*.woff2"],
  plugins: [{
    name: "icons",
    setup(b) {
      b.onResolve({ filter: /^icons$/ }, () => ({ path: "icons", namespace: "icons" }));
      b.onLoad({ filter: /.*/, namespace: "icons" }, () => ({ contents: JSON.stringify(icons), loader: "json" }));
    },
  }],
});

for (const w of [400, 500, 600, 700]) for (const s of ["hebrew", "latin"])
  fs.copyFileSync(`node_modules/@fontsource/ibm-plex-sans-hebrew/files/ibm-plex-sans-hebrew-${s}-${w}-normal.woff2`, `${out}/${s}-${w}.woff2`);
if (fs.existsSync("logo.png")) fs.copyFileSync("logo.png", `${out}/logo.png`);
fs.writeFileSync(`${out}/index.html`, `<!doctype html><html lang="he" dir="rtl"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>סדרנא</title><link rel="icon" href="/logo.png"><link rel="stylesheet" href="/app.css"></head><body><div id="app"></div><script src="/app.js"></script></body></html>`);
const total = fs.readdirSync(out).reduce((a, f) => a + fs.statSync(path.join(out, f)).size, 0);
console.log(`${Object.keys(icons).length} אייקונים, ${(total / 1024).toFixed(0)}KB`);
