// Does Chrome's own password list stay away when the Strongbox extension has something to show?
// Separate empty Chrome profile, made-up password, local page, and a stand-in for the Strongbox app, so the real one may stay open.
import { spawn, execFileSync } from "node:child_process"; import fs from "node:fs"; import path from "node:path"; import http from "node:http";
const HERE = import.meta.dirname, REPO = path.join(HERE, "..", "..");
const BASE = path.join(REPO, "test-work", "popup"), WORK = `${BASE}/${Date.now()}`; const tidy = () => { try { fs.rmSync(BASE, { recursive: true, force: true }); } catch {} }; tidy(); fs.mkdirSync(WORK, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const page = `<!doctype html><title>Sign in</title><body style="font:16px sans-serif;padding:40px"><form><p><input id=u name=email type=email autocomplete=username><p><input id=p name=password type=password><p><button type=button>x</button></form>
`;
const EXT = WORK + "/extension"; fs.cpSync(path.join(REPO, "extension"), EXT, { recursive: true });
const bg = fs.readFileSync(EXT + "/background.js", "utf8"), start = "async function ask(message) {"; if (!bg.includes(start)) throw Error("background.js changed");
fs.writeFileSync(EXT + "/background.js", bg.replace(start, start + ` if (message.cmd === "list") return message.url.includes("localhost") ? { items: [{ id: "1", title: "Fake", username: "ada@example.com" }] } : { items: [] }; if (message.cmd === "fill") return { username: "ada@example.com", password: "Made-up-One-1!" }; return { idle: true };`));
http.createServer((q, r) => { r.setHeader("content-type", "text/html"); r.end(page); }).listen(8455, "127.0.0.1");
const chrome = spawn("C:/Program Files/Google/Chrome/Application/chrome.exe", [`--user-data-dir=${WORK}/chrome`, "--remote-debugging-pipe", "--no-first-run", "--no-default-browser-check", "--window-size=900,700", "--window-position=40,40", "--disable-background-networking", "--disable-sync", "--enable-unsafe-extension-debugging", "about:blank"], { stdio: ["ignore", "ignore", "ignore", "pipe", "pipe"] });
let seq = 0, session, buf = ""; const wait = new Map();
chrome.stdio[4].on("data", (d) => { buf += d; const p = buf.split("\0"); buf = p.pop(); for (const x of p) { const m = JSON.parse(x); if (m.id) { const done = wait.get(m.id); if (typeof done === "function") done(m); wait.delete(m.id); } } });
const c = (method, params = {}, s = session) => { const id = ++seq; chrome.stdio[3].write(JSON.stringify({ id, method, params, ...(s ? { sessionId: s } : {}) }) + "\0"); return new Promise((r, j) => wait.set(id, (d) => d.error ? j(new Error(method + ": " + d.error.message)) : r(d.result))); };
const ev = async (expression) => { const r = await c("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true }); if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text); return r.result.value; };
const windows = () => execFileSync("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", path.join(HERE, "windows.ps1"), String(chrome.pid)], { encoding: "utf8" }).split(/\r?\n/).filter((l) => /^Chrome_WidgetWin/.test(l) && l.includes("visible=True"));
const click = async (sel) => { const [x, y] = await ev(`(()=>{const r=document.querySelector("${sel}").getBoundingClientRect();return [r.x+40,r.y+r.height/2]})()`); await c("Input.dispatchMouseEvent", { type: "mouseMoved", x, y }); await c("Input.dispatchMouseEvent", { type: "mousePressed", x, y, button: "left", clickCount: 1 }); await sleep(70); await c("Input.dispatchMouseEvent", { type: "mouseReleased", x, y, button: "left", clickCount: 1 }); };
const key = async (k, code) => { for (const type of ["rawKeyDown", "keyUp"]) await c("Input.dispatchKeyEvent", { type, key: k, code: k, windowsVirtualKeyCode: code }); };
const began = Date.now(), at0 = () => ((Date.now() - began) / 1000).toFixed(0).padStart(3) + "s";
let bad = 0;
try {
  await sleep(2000);
  const { targetInfos } = await c("Target.getTargets", {}, null); session = (await c("Target.attachToTarget", { targetId: targetInfos.find((t) => t.type === "page").targetId, flatten: true }, null)).sessionId;
  const { id: ext } = await c("Extensions.loadUnpacked", { path: EXT }, null); await c("Page.enable"); await c("Page.navigate", { url: "chrome://password-manager/passwords" }); for (let i = 0; i < 100; i++) { await sleep(200); if (await ev("!!window.chrome?.passwordsPrivate?.addPassword&&document.readyState==='complete'").catch(() => false)) break; }
  for (const host of ["localhost", "127.0.0.1"]) await ev(`chrome.passwordsPrivate.addPassword({url:"http://${host}:8455/",username:"ada@example.com",password:"Made-up-One-1!",note:"",useAccountStore:false})`);
  const check = (name, ok, extra) => { if (!ok) bad++; console.log(at0(), ok ? "PASS" : "FAIL", name, "|", extra); };
  const menu = async () => { const { root } = await c("DOM.getDocument", { depth: -1, pierce: true }); return JSON.stringify(root).includes('"nodeValue":"Strongbox"'); };
  async function run(host, act, menuStays = host === "localhost") {
    await c("Page.navigate", { url: `http://${host}:8455/` }); await sleep(1800); await c("Page.bringToFront"); await ev(`u.value="";p.value=""`);
    await act(); const from = Date.now(); let strongbox = await menu(); while (!strongbox && menuStays && Date.now() - from < 15000) { await sleep(50); strongbox = await menu(); } const ms = Date.now() - from; await sleep(1200);
    return { google: windows().some((w) => w.startsWith("Chrome_WidgetWin_1||")), strongbox, ms, focus: await ev("document.activeElement.id"), stuck: await ev("u.readOnly||p.readOnly") };
  }
  const acts = { "click the email box": () => click("#u"), "click the password box": () => click("#p"), "click twice": async () => { await click("#u"); await sleep(400); await click("#u"); }, "password, then email": async () => { await click("#p"); await sleep(600); await click("#u"); }, "click before it is ready": async () => { await c("Page.reload"); await sleep(350); await click("#u"); } };
  for (let k = 0; k < (process.env.ROUNDS || 1); k++) for (const [name, act] of Object.entries(acts)) { const r = await run("localhost", act); check("only Strongbox: " + name, !r.google && r.strongbox && r.focus && !r.stuck, JSON.stringify(r)); }
  if (process.argv[2]) fs.writeFileSync(process.argv[2], Buffer.from((await c("Page.captureScreenshot", { format: "png" })).data, "base64"));
  await run("localhost", async () => { await click("#u"); await sleep(500); await c("Input.insertText", { text: "typed" }); }, false); check("typing still works", (await ev("u.value")) === "typed", await ev("u.value"));
  const none = await run("127.0.0.1", acts["click the email box"]); check("Chrome's list still helps where Strongbox has nothing", none.google && !none.strongbox && !none.stuck, JSON.stringify(none));
  await c("Extensions.uninstall", { id: ext }, null).catch(() => {}); const off = await run("127.0.0.1", acts["click the email box"]); check("without the extension Chrome's list opens, so this test means something", off.google, JSON.stringify(off));
  console.log(bad ? bad + " PROBLEMS" : "ALL PASSED");
} catch (e) { bad++; console.log("STOPPED", e.message); }
try { execFileSync("taskkill", ["/PID", String(chrome.pid), "/T", "/F"], { stdio: "ignore" }); } catch {} await sleep(3000); tidy(); process.exit(bad ? 1 : 0);
