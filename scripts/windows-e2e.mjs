// בדיקת קצה־לקצה ב-Windows: מתחבר לחלון של סדרנא המותקנת ומפעיל אותה דרך הממשק.
import { chromium } from "playwright-core";
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import assert from "node:assert/strict";
const out = process.argv[2]; mkdirSync(out, { recursive: true });
let b;
for (let i = 0; ; i++) try { b = await chromium.connectOverCDP("http://127.0.0.1:9222"); break; } catch (e) { if (i > 40) throw e; await new Promise((r) => setTimeout(r, 1000)); }
const p = b.contexts()[0].pages()[0]; p.setDefaultTimeout(15000);
const errs = []; p.on("pageerror", (e) => errs.push(e.message)); p.on("console", (m) => m.type() === "error" && errs.push(m.text()));
const shot = (n) => p.screenshot({ path: join(out, n + ".png") });
const api = (c, a = {}) => p.evaluate(async ([c, a]) => { const r = await (await fetch("/api/" + c, { method: "POST", body: JSON.stringify(a) })).json(); if (r.error) throw new Error(r.error); return r.ok; }, [c, a]);
const step = (n) => console.log("OK  " + n);
const until = async (f, n) => { for (let i = 0; i < 60; i++) { if (await f()) return; await p.waitForTimeout(500); } throw new Error("לא הושלם: " + n); };

const docs = join(homedir(), "Documents"), dir = join(docs, "בדיקת סדרנא");
mkdirSync(dir, { recursive: true });
writeFileSync(join(dir, "חשבונית מרץ.txt"), "חשבונית מס עבור שירותי אינטרנט");
writeFileSync(join(dir, "חשבונית מרץ - עותק.txt"), "חשבונית מס עבור שירותי אינטרנט");
await p.getByRole("button", { name: "המשך" }).waitFor(); await shot("1-open"); step("החלון נפתח והממשק נטען מתוך " + p.url());
await p.getByRole("button", { name: "המשך" }).click();
await p.locator(".keybox input").fill("this-is-not-a-real-key-000000000000000");
await p.getByRole("button", { name: "בדיקה ושמירה" }).click();
await p.locator(".keybox .t-bad, .keybox .err, .keybox [role=alert]").first().waitFor({ timeout: 40000 }).catch(() => {});
await shot("2-key"); console.log("תשובת Google למפתח לא תקין:", (await p.locator(".keybox").innerText()).replace(/\s+/g, " "));
await p.getByRole("button", { name: "דילוג" }).click(); await p.getByRole("button", { name: "כניסה" }).click();
await p.locator("nav").waitFor(); step("אשף הפתיחה");
await api("root_add", { path: dir });
await until(async () => (await api("search", { q: "אינטרנט" })).total >= 2, "אינדוקס תוכן"); step("אינדוקס וחיפוש בתוכן");
await p.evaluate((d) => (location.hash = "#/files?path=" + encodeURIComponent(d)), dir);
await p.locator(".fitem", { hasText: "עותק" }).locator("input").check(); await p.getByRole("button", { name: "לסל" }).click();
await p.getByRole("button", { name: /אישור וביצוע/ }).waitFor(); assert(existsSync(join(dir, "חשבונית מרץ - עותק.txt"))); step("דבר לא זז לפני אישור");
await shot("3-approve"); await p.getByRole("button", { name: /אישור וביצוע/ }).click();
await until(async () => !existsSync(join(dir, "חשבונית מרץ - עותק.txt")), "העברה לסל"); step("העברה לסל לאחר אישור");
const [h] = await api("history"); await api("undo", { id: h.id });
assert(existsSync(join(dir, "חשבונית מרץ - עותק.txt"))); step("ביטול ושחזור");
await api("automation_save", { name: "בדיקה", description: "", spec: { trigger: { type: "new_file", folders: [dir] }, match: "all", conditions: [{ field: "name", op: "contains", value: "קבלה" }], exceptions: [], steps: [{ type: "move", dest: dir + "\\קבלות" }], approval: "auto" } });
await p.waitForTimeout(1500); writeFileSync(join(dir, "קבלה 7.txt"), "קבלה");
await until(async () => existsSync(join(dir, "קבלות", "קבלה 7.txt")), "אוטומציה"); step("אוטומציה הגיבה לקובץ חדש");
assert.equal(await api("autostart", { on: true }), true); step("הפעלה עם Windows");
await api("dups_scan"); await api("knowledge_build"); await p.waitForTimeout(1500);
for (const [i, x] of ["home", "chat", "files", "projects", "automations", "tools", "knowledge", "reports", "history", "settings"].entries()) { await p.evaluate((x) => (location.hash = "#/" + x), x); await p.waitForTimeout(700); await shot(`${i + 4}-${x}`); }
assert.deepEqual(errs, []); step("כל המסכים ללא שגיאות");
await b.close(); process.exit(0);
