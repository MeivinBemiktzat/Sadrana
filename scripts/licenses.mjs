// אוסף את הודעות הרישיון של הרכיבים שנכללים במוצר לקובץ אחד.
import { execSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
const root = join(import.meta.dirname, "..");
const T = process.argv[3] || "x86_64-pc-windows-gnu", PKG = process.argv[4] || "sadrana";
const meta = JSON.parse(execSync(`cargo metadata --format-version 1 --locked --filter-platform ${T}`, { cwd: root, maxBuffer: 1 << 28 }));
const used = new Set(execSync(`cargo tree -p ${PKG} --target ${T} -e normal --prefix none --format "{p}"`, { cwd: root, maxBuffer: 1 << 26 }).toString().split("\n").map((l) => l.split(" ").slice(0, 2).join(" ")));
const texts = new Map(), add = (who, t) => { const k = t.replace(/\s+/g, " ").trim(); texts.has(k) ? texts.get(k).who.push(who) : texts.set(k, { who: [who], t: t.trim() }); };
const list = [];
for (const p of meta.packages) {
  if (!used.has(`${p.name} v${p.version}`) || !p.source) continue;
  list.push(`${p.name} ${p.version} (${p.license || "see text"})`);
  const d = dirname(p.manifest_path);
  // כשיש בחירה בין רישיונות, די בנוסח של MIT
  let f = readdirSync(d).filter((n) => /^(licen[sc]e|copying|notice|unlicense)/i.test(n) && !/\.(rs|html)$/i.test(n));
  if (f.some((n) => /mit/i.test(n))) f = f.filter((n) => !/apache/i.test(n));
  for (const n of f) try { add(p.name, readFileSync(join(d, n), "utf8")); } catch {}
}
const nm = join(root, "ui/node_modules");
for (const [who, p] of [["Preact", "preact/LICENSE"], ["Phosphor Icons", "@phosphor-icons/core/LICENSE"], ["IBM Plex Sans Hebrew", "@fontsource/ibm-plex-sans-hebrew/LICENSE"]]) if (existsSync(join(nm, p))) { list.push(who); add(who, readFileSync(join(nm, p), "utf8")); } else throw new Error("חסר רישיון: " + who);
list.push("Fluent UI System Icons (MIT)");
add("Fluent UI System Icons", `MIT License\n\nCopyright (c) 2020 Microsoft Corporation\n\nPermission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:\n\nThe above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.\n\nTHE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.`);
writeFileSync(process.argv[2], "\ufeff" + (`Sadrana – third-party software\n\n${list.join("\n")}\n\n` + [...texts.values()].map((x) => `${"=".repeat(70)}\n${x.who.join(", ")}\n\n${x.t}\n`).join("\n")).replace(/\r?\n/g, "\r\n"));
console.log(`${list.length} רכיבים, ${texts.size} נוסחי רישיון`);
