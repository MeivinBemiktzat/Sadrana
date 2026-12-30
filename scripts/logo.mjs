// סמל סדרנא: שילוב של שני אייקונים צבעוניים מספריית Fluent.
import fs from "node:fs";
import { execFileSync as run } from "node:child_process";
const j = JSON.parse(fs.readFileSync("ui/node_modules/@iconify-json/fluent-color/icons.json", "utf8")).icons;
const sp = j["text-bullet-list-square-sparkle-32"].body;
export const logo = `<g transform="translate(0 6.2)">${j["library-32"].body}</g><g transform="translate(5.6 -0.6) scale(.94)">${sp.match(/<path[^>]*\/>/g).slice(-2).join("")}${sp.match(/<defs>.*<\/defs>/s)[0]}</g>`;
export const png = (svg, size, out) => { fs.mkdirSync(out.replace(/\/[^/]+$/, ""), { recursive: true }); run("rsvg-convert", ["-w", size, "-h", size, "-o", out], { input: svg }); };
/** ריבוע לבן מעוגל שהסמל במרכזו. */
export const tile = (view, pad, r, inner) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${view} ${view}"><rect x="${pad}" y="${pad}" width="${view - 2 * pad}" height="${view - 2 * pad}" rx="${r}" fill="#fff"/><svg x="${inner}" y="${inner}" width="${view - 2 * inner}" height="${view - 2 * inner}" viewBox="0.5 0 36 36">${logo}</svg></svg>`;
if (process.argv[2] === "desktop") {
  png(tile(1024, 100, 185, 230), 1024, "installer/mac.png");
  png(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0.5 0 36 36">${logo}</svg>`, 512, "installer/logo.png");
}
