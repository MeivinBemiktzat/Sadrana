// אייקון המוצר: הרכבה של שני סמלים מספריית Fluent Color (רישיון MIT) – ספרים מסודרים וניצוץ.
import fs from "node:fs";
import { execFileSync as run } from "node:child_process";
const j = JSON.parse(fs.readFileSync("node_modules/@iconify-json/fluent-color/icons.json", "utf8")).icons;
const lib = j["library-32"].body;
const sp = j["text-bullet-list-square-sparkle-32"].body;
const paths = sp.match(/<path[^>]*\/>/g).slice(-2).join("");
const defs = sp.match(/<defs>.*<\/defs>/s)[0];
const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0.5 0 36 36"><g transform="translate(0 6.2)">${lib}</g><g transform="translate(5.6 -0.6) scale(.94)">${paths}${defs}</g></svg>`;
fs.mkdirSync("/tmp/sadrana-icon", { recursive: true });
fs.writeFileSync("/tmp/sadrana-icon/i.svg", svg);
const files = [16, 20, 24, 32, 40, 48, 64, 128, 256].map((s) => {
  const f = `/tmp/sadrana-icon/${s}.png`;
  run("rsvg-convert", ["-w", s, "-h", s, "/tmp/sadrana-icon/i.svg", "-o", f]);
  return f;
});
run("icotool", ["-c", "-o", "../installer/sadrana.ico", ...files.slice(0, -2), "-r", files.at(-2), "-r", files.at(-1)]);
run("rsvg-convert", ["-w", "160", "-h", "160", "/tmp/sadrana-icon/i.svg", "-o", "logo.png"]);
