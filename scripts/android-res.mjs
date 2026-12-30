// משאבי האנדרואיד: אייקון המוצר, ואייקונים להתראות מספריית Phosphor, מומרים לתבנית הווקטורית של אנדרואיד.
import fs from "node:fs";
import { logo, png, tile } from "./logo.mjs";
const R = "android/app/src/main/res", P = "ui/node_modules/@phosphor-icons/core/assets";
const put = (f, t) => { fs.mkdirSync(f.replace(/\/[^/]+$/, ""), { recursive: true }); fs.writeFileSync(f, t); };
for (const [out, name] of Object.entries({ ic_search: "bold/magnifying-glass-bold", ic_chat: "fill/chats-fill", ic_pause: "fill/pause-fill", ic_play: "fill/play-fill", ic_quit: "bold/power-bold", ic_stat: "fill/books-fill" })) {
  const d = [...fs.readFileSync(`${P}/${name}.svg`, "utf8").matchAll(/ d="([^"]+)"/g)].map((m) => m[1]);
  put(`${R}/drawable/${out}.xml`, `<vector xmlns:android="http://schemas.android.com/apk/res/android" android:width="24dp" android:height="24dp" android:viewportWidth="256" android:viewportHeight="256">${d.map((x) => `<path android:fillColor="#FF0B6E69" android:pathData="${x}" />`).join("")}</vector>\n`);
}
// השכבה הקדמית תופסת את 66 מתוך 108 היחידות שבטוחות מחיתוך
const fg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 108 108"><svg x="26" y="26" width="56" height="56" viewBox="0.5 0 36 36">${logo}</svg></svg>`;
const old = tile(48, 2, 10, 8);
for (const [d, k] of [["mdpi", 1], ["hdpi", 1.5], ["xhdpi", 2], ["xxhdpi", 3], ["xxxhdpi", 4]]) {
  png(fg, 108 * k, `${R}/mipmap-${d}/ic_fore.png`);
  png(old, 48 * k, `${R}/mipmap-${d}/ic_launcher.png`);
}
put(`${R}/mipmap-anydpi-v26/ic_launcher.xml`, `<?xml version="1.0" encoding="utf-8"?>\n<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android"><background android:drawable="@android:color/white" /><foreground android:drawable="@mipmap/ic_fore" /></adaptive-icon>\n`);
