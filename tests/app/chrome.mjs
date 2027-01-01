// Tests the Chrome extension with the real app, a real Chrome in its own empty profile, and fake sites on this PC.
// Made-up data only. No site here is on the internet: every address is sent to a local server.
import { spawn, execFileSync } from "node:child_process";
import fs from "node:fs"; import path from "node:path"; import https from "node:https";
const HERE = import.meta.dirname, REPO = path.join(HERE, "..", "..");
const EXE = path.resolve(process.argv[2]), WORK = path.join(REPO, "test-work", "chrome"), REAL = process.argv[3] === "real", ONLY = REAL ? "" : process.argv[3] || "";
const PARTS = ["sites", "saving", "library", "window", "window-cards", "form", "refused", "away"], part = (...names) => !ONLY || names.includes(ONLY); // All of them without a name.
if (ONLY && !PARTS.includes(ONLY)) throw new Error("parts: " + PARTS.join(", "));
const began = Date.now(), at0 = () => ((Date.now() - began) / 1000).toFixed(0).padStart(3) + "s"; // "real" opens real sign-in pages, fills a made-up login and sends nothing
fs.rmSync(WORK, { recursive: true, force: true, maxRetries: 20, retryDelay: 500 }); fs.mkdirSync(WORK, { recursive: true });
const VAULT = path.join(WORK, "vault"), EXT = path.join(WORK, "extension"); fs.mkdirSync(VAULT);
const env = { ...process.env, AHIRAM_DATA_DIR: VAULT, AHIRAM_SHORT_WAITS: "1" };
const PW = "Violet-Harbor-Cactus-58-TRIAL";
// A value written into a script: quotes and the few characters that JSON leaves alone are escaped.
const safe = (v) => JSON.stringify(v).replace(/[<>\u2028\u2029]/g, (ch) => "\\u" + ch.charCodeAt(0).toString(16).padStart(4, "0"));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let bad = 0; const check = (name, ok, extra = "") => { if (!ok) bad++; console.log(`${at0()} ${ok ? "PASS" : "FAIL"}  ${name}${extra !== "" ? "  | " + extra : ""}`); };
const until = async (fn, ms = 10000) => { const end = Date.now() + ms; let v; while (Date.now() < end) { try { v = await fn(); if (v) return v; } catch {} await sleep(150); } return v; };

// The extension, pointed at the trial app instead of the real one
fs.cpSync(path.join(REPO, "extension"), EXT, { recursive: true });
fs.writeFileSync(path.join(EXT, "background.js"), fs.readFileSync(path.join(EXT, "background.js"), "utf8").replace("com.strongbox.app", "com.strongbox.trial"));

// Fake sites
execFileSync("C:/Program Files/Git/usr/bin/openssl.exe", ["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", "key.pem", "-out", "cert.pem", "-days", "2", "-subj", "/CN=trial"], { cwd: WORK, stdio: "ignore", env: { ...process.env, MSYS_NO_PATHCONV: "1" } });
const page = (body) => `<!doctype html><meta charset=utf-8><title>Fake site</title><body style="font:16px sans-serif;padding:40px">${body}`;
const PAGES = {
  "/login": `<h1>Sign in</h1><form method=post action=/login><p><input name=email type=email placeholder=Email><p><input name=password type=password placeholder=Password><p><button>Sign in</button></form>`,
  "/signup": `<h1>Sign up</h1><form method=post action=/home><p><input name=email type=email placeholder=Email><p><input name=password type=password autocomplete=new-password><p><input name=confirm type=password autocomplete=new-password><p><button>Create account</button></form>`,
  "/change": `<h1>Change password</h1><form method=post action=/home><p><input name=current type=password placeholder="Current password"><p><input name=new type=password placeholder="New password"><p><input name=again type=password placeholder="Repeat"><p><button>Change</button></form>`,
  "/step": `<script>document.title="Sign in"</script><h1>Two steps</h1><div id=a><input name=identifier type=email autocomplete=username><button type=button onclick="a.remove();b.hidden=false">Next</button></div><div id=b hidden><input name=password type=password><button type=button onclick="b.remove()">Sign in</button></div>`,
  "/news": `<h1>News</h1><form><input type=email name=email placeholder="Email for the newsletter"><button type=button>Join</button></form>`,
  "/covered": `<h1>Trick</h1><form><p><input name=email type=email><p><input name=password type=password></form><div popover=manual id=c style="pointer-events:none;inset:0;width:100vw;height:100vh;border:0;margin:0;background:white">You won! Click here</div><script>setInterval(()=>{if(document.activeElement.name&&window.go){c.hidePopover();c.showPopover()}},300)</script>`,
  "/pay": `<h1>Checkout</h1><input name=address placeholder=Address><iframe src="https://js.payco.test/box" width=500 height=120></iframe><iframe src="https://ads.test/box" width=500 height=120></iframe>`,
  "/box": `<input name=cardnumber autocomplete=cc-number placeholder="Card number"><input name=exp-date autocomplete=cc-exp placeholder="MM / YY"><input name=cvc autocomplete=cc-csc placeholder=CVC><script>if(document.referrer.includes("shop")&&location.host.startsWith("ads"))setTimeout(()=>document.querySelector("input").focus(),1500);oninput=()=>parent.postMessage(location.host+" "+[...document.querySelectorAll("input")].map(i=>i.value).join("|"),"*")</script>`,
  "/delete": `<h1>Delete account</h1><form method=post action=/home><p>Confirm your password to delete the account<p><input name=password type=password><p><button>Delete account</button></form>`,
  "/onebox": `<h1>Welcome</h1><form method=post action=/login><p><input name=email type=email><p><input name=password type=password><p><button>Sign in</button><p><a href=/x>Create account</a></form>`,
  "/setnew": `<h1>Security</h1><form method=post action=/home><p>Change your password<p><input name=a type=password autocomplete=new-password><p><input name=b type=password autocomplete=new-password><p><button>Save</button></form>`,
  "/tricky": `<h1>Sign in</h1><header><button onclick="document.title='wrong'">Sign in</button></header><form method=post action=/login><button onclick="document.title='wrong';return false">Continue with Google</button><p><input name=email type=email><p><input name=password type=password><button onclick="document.title='wrong';return false">Show</button><p><button>Sign in</button></form>`,
  "/splitpay": `<h1>Checkout</h1><iframe src="https://js.payco.test/box" width=500 height=120></iframe><iframe src="https://js.payco.test/box" width=500 height=120></iframe>`,
  "/onepay": `<h1>Checkout</h1><iframe src="https://js.payco.test/box" width=500 height=120></iframe>`,
  "/ownpay": `<h1>Pay</h1><form><input name=ccname placeholder="Name on card"><input name=card_number placeholder="Card number"><select name=exp_month><option value="">MM<option>8<option>9</select><select name=exp_year><option value="">YYYY<option>2028<option>2029</select><input type=password name=cvv placeholder=CVV></form>`,
  "/sandbox": `<h1>Sign in</h1><form><p><input name=email type=email><p><input name=password type=password></form>`,
  "/open": `<h1>Sign in</h1><form action="http://accounts.example.com/login"><p><input name=email type=email><p><input name=password type=password></form>`,
  "/bait": `<body style="margin:0"><button style="position:fixed;left:20px;top:70px;width:280px;height:120px" onclick="n.focus()">Click fast!</button><input id=n name=cardnumber autocomplete=cc-number style="position:fixed;left:8px;top:0;width:200px;height:12px">`,
  "/home": `<h1>Welcome</h1>`,
};
let accept = "Made-up-One-1!";
const server = https.createServer({ key: fs.readFileSync(path.join(WORK, "key.pem")), cert: fs.readFileSync(path.join(WORK, "cert.pem")) }, (req, res) => {
  let body = ""; req.on("data", (d) => { body += d; }); req.on("end", () => {
    const at = req.url.split("?")[0];
    if (req.method === "POST") { const right = at !== "/login" || new URLSearchParams(body).get("password") === accept; res.writeHead(303, { location: right ? "/home" : "/login" }); return res.end(); }
    res.writeHead(PAGES[at] ? 200 : 404, { "content-type": "text/html", ...(at === "/sandbox" ? { "content-security-policy": "sandbox allow-scripts allow-forms" } : {}) }); res.end(page(PAGES[at] || "none"));
  });
});
await new Promise((r) => server.listen(8443, "127.0.0.1", r));

// The app, driven over its own debugging port
let app, ws, seq = 0; const wait = new Map();
const send = (method, params = {}) => { const id = ++seq; ws.send(JSON.stringify({ id, method, params })); return new Promise((r) => wait.set(id, r)); };
async function js(expression) {
  const r = await send("Runtime.evaluate", { expression: `(async()=>{const inv=(c,a)=>window.__TAURI_INTERNALS__.invoke(c,a);const btn=t=>[...document.querySelectorAll('button')].find(b=>b.textContent.trim()===t&&b.offsetParent);const click=async t=>{for(let i=0;i<50&&!btn(t);i++)await new Promise(r=>setTimeout(r,100));if(!btn(t))throw Error('no button '+t);btn(t).click();await new Promise(r=>setTimeout(r,400))};${expression}})()`, awaitPromise: true, returnByValue: true });
  if (r.result?.exceptionDetails) throw new Error(r.result.exceptionDetails.exception?.description || r.result.exceptionDetails.exception?.value);
  return r.result?.result?.value;
}
const reload = async () => { await js("window.old=1;setTimeout(()=>location.reload(),0)"); await until(() => js("return !window.old&&!!document.querySelector('.app-frame')&&!document.body.innerText.includes('Opening Ahiram')"), 20000); await sleep(400); };
async function appShot(name) { const r = await send("Page.captureScreenshot", { format: "png" }); fs.writeFileSync(path.join(WORK, name + ".png"), Buffer.from(r.result.data, "base64")); }
async function startApp() {
  const words = fs.openSync(path.join(WORK, "app-errors.txt"), "w");
  app = spawn(EXE, [], { env: { ...env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=9333 --remote-allow-origins=*", WEBVIEW2_USER_DATA_FOLDER: path.join(WORK, "webview") }, stdio: ["ignore", "ignore", words] });
  fs.closeSync(words);
  const mine = app; app.on("exit", (code, sig) => { if (app === mine) { console.log(`APP ENDED  code ${code} signal ${sig} at ${new Date().toLocaleTimeString()}`); console.log(fs.readFileSync(path.join(WORK, "app-errors.txt"), "utf8").slice(-3000)); setTimeout(() => { if (app === mine) { console.log("STOPPED  the app is gone, so the test cannot go on"); try { chrome?.kill(); server.close(); } catch {} process.exit(1); } }, 3000); } });
  const target = await until(async () => (await (await fetch("http://127.0.0.1:9333/json")).json()).find((p) => p.type === "page"), 40000);
  ws = new WebSocket(target.webSocketDebuggerUrl); await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
  ws.onmessage = (m) => { const d = JSON.parse(m.data); if (d.id) { const done = wait.get(d.id); if (typeof done === "function") done(d); wait.delete(d.id); } };
  await send("Runtime.enable"); await send("Page.enable");
  await until(() => js("return !!document.querySelector('.app-frame')&&!document.body.innerText.includes('Opening Ahiram')"), 40000);
}

// Chrome, driven over a pipe, in a new empty profile
let chrome, cseq = 0; const cwait = new Map(); let session;
const c = (method, params = {}, sessionId = session) => { const id = ++cseq; chrome.stdio[3].write(JSON.stringify({ id, method, params, ...(sessionId ? { sessionId } : {}) }) + "\0"); return new Promise((r, j) => cwait.set(id, (d) => d.error ? j(new Error(method + ": " + d.error.message)) : r(d.result))); };
async function startChrome() {
  chrome = spawn("C:/Program Files/Google/Chrome/Application/chrome.exe", [`--user-data-dir=${path.join(WORK, "chrome")}`, "--remote-debugging-pipe", "--enable-unsafe-extension-debugging", "--no-first-run", "--no-default-browser-check", "--headless=new", "--window-size=1000,760", "--ignore-certificate-errors", ...(REAL ? [] : ["--host-resolver-rules=MAP * 127.0.0.1:8443"]), "--disable-background-networking", "--disable-sync", "--disable-renderer-backgrounding", "--disable-background-timer-throttling", "--disable-backgrounding-occluded-windows", "about:blank"], { env, stdio: ["ignore", "ignore", "ignore", "pipe", "pipe"] });
  let buffer = ""; chrome.stdio[4].on("data", (d) => { buffer += d; const parts = buffer.split("\0"); buffer = parts.pop(); for (const p of parts) { const m = JSON.parse(p); if (m.id) { const done = cwait.get(m.id); if (typeof done === "function") done(m); cwait.delete(m.id); } } });
}
const attach = async (targetId) => (await c("Target.attachToTarget", { targetId, flatten: true }, null)).sessionId;
const ev = async (expression, s = session) => { const r = await c("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true }, s); if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description); return r.result.value; };
async function go(url) { await c("Page.navigate", { url }); await until(() => ev("document.readyState==='complete'")); await sleep(500); }
async function mouse(x, y) { for (const type of ["mousePressed", "mouseReleased"]) await c("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 }); await sleep(250); }
async function clickOn(selector) { const [x, y] = await ev(`(()=>{const r=document.querySelector(${safe(selector)}).getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]})()`); await mouse(x, y); }
async function typeIn(selector, value) { await clickOn(selector); await ev(`document.querySelector(${safe(selector)}).select()`); await c("Input.insertText", { text: value }); }
const val = (selector) => ev(`document.querySelector(${safe(selector)})?.value`);
/** Texts and places inside the extension's sealed box, which the page itself can't read. */
async function box() {
  const { root } = await c("DOM.getDocument", { depth: -1, pierce: true }); const out = [];
  const text = (n) => (n.nodeValue || "") + (n.children || []).map(text).join(" ");
  const walk = (n, inside) => { const closed = inside || (n.shadowRoots || []).some((s) => s.shadowRootType === "closed"); for (const s of n.shadowRoots || []) if (s.shadowRootType === "closed") walk(s, true); for (const k of n.children || []) walk(k, inside); if (inside && (n.nodeName === "BUTTON" || /^(site|title|note|error|field)$/.test(n.attributes?.[(n.attributes || []).indexOf("class") + 1]))) out.push({ button: n.nodeName === "BUTTON", text: text(n).trim(), id: n.backendNodeId }); };
  walk(root, false); return out;
}
const boxText = async () => (await box()).map((b) => b.text).join(" / ");
async function press(label, again = 3) {
  const b = await until(async () => (await box()).find((x) => x.button && x.text.replace(/^[A-Z] +/, "").startsWith(label)), 8000);
  if (!b) throw new Error(`no "${label}" in: ${await boxText()}`);
  await sleep(500); // the browser needs a moment to confirm the box isn't covered
  const { model } = await c("DOM.getBoxModel", { backendNodeId: b.id }); const q = model.content;
  await mouse((q[0] + q[2]) / 2, (q[1] + q[5]) / 2); await sleep(500);
  // On a busy PC Chrome needs longer to confirm that nothing covers the box. Do what the message says: click again.
  if (again && (await boxText()).includes("Nothing was filled")) { await sleep(1000); return press(label, again - 1); }
}
async function shot(name) { const r = await c("Page.captureScreenshot", { format: "png" }); fs.writeFileSync(path.join(WORK, name + ".png"), Buffer.from(r.data, "base64")); }

try {
  await startChrome();
  await startApp();
  await js(`await inv('create_vault',{masterPassword:'${PW}'})`);
  await reload();
  await js(`await inv('unlock_vault',{masterPassword:'${PW}',secretKey:null})`); await reload();
  const add = (title, username, url, password) => js(`return (await inv('save_item_edit',{item:{id:'',category:'login',favorite:false,created_at:0,updated_at:0,title:${safe(title)},username:${safe(username)},url:${safe(url)},tags:[],cardholder:'',card_expiry:'',has_password:false,has_notes:false,has_totp:false,has_card_number:false,has_card_cvv:false,has_card_pin:false,has_api_key:false,has_api_secret:false,has_license_key:false},secrets:{password:${safe(password)}}})).id`);
  const ada = await add("Example", "ada@example.com", "https://accounts.example.com/signin", "Made-up-One-1!");
  await add("Shop", "ada", "https://shop.test", "Made-up-Two-2!");
  const saved = (id, field) => js(`return await inv('reveal_secret',{id:'${id}',field:'${field}'})`);
  const list = (q) => js(`return await inv('list_items',{query:'${q}',category:null,tag:null,favoritesOnly:false})`);

  const { id: ext } = await c("Extensions.loadUnpacked", { path: EXT }, null);
  check("Chrome gives the extension its fixed id", ext === "jaegpnmpjlpcpncpabbpbfiehpjphddh", ext);
  const { targetId } = await c("Target.createTarget", { url: "about:blank" }, null); session = await attach(targetId); await c("Page.enable"); await c("DOM.enable");

  // Before connecting, the extension stays quiet and gets nothing
  if (!REAL) { await go("https://accounts.example.com/login"); await clickOn("[name=password]"); await sleep(1200); }
  check("nothing shows before Chrome is connected", (await box()).length === 0, await boxText());

  // Connect with the code from Settings, typed into the popup
  await js("await click('Settings / Backup');await click('Connect Chrome')");
  const code = await until(() => js("return document.querySelector('.steps ~ .secret-key')?.innerText")); await js("document.querySelector('.steps').scrollIntoView({block:'center'})"); await appShot("settings-code");
  check("Settings shows a code", /^\w{4}-\w{4}$/.test(code || ""));
  const popup = await attach((await c("Target.createTarget", { url: `chrome-extension://${ext}/popup.html` }, null)).targetId);
  await until(() => ev("!document.getElementById('pair').hidden", popup));
  { const p = await c("Page.captureScreenshot", { format: "png", clip: { x: 0, y: 0, width: 336, height: 360, scale: 1 } }, popup); fs.writeFileSync(path.join(WORK, "popup-connect.png"), Buffer.from(p.data, "base64")); }
  await ev("document.getElementById('code').value='WRONG222';document.querySelector('#pair button').click()", popup);
  check("a wrong code is refused", await until(() => ev("document.getElementById('error').textContent.includes(\"isn't right\")", popup)));
  await ev(`document.getElementById('code').value=${safe(code)};document.querySelector('#pair button').click()`, popup);
  check("the right code connects", await until(() => ev("document.getElementById('state').textContent==='Connected'", popup)), await ev("document.getElementById('say').textContent+document.getElementById('error').textContent", popup));
  check("Settings says Chrome is connected", await until(() => js("return document.body.innerText.includes('Chrome is connected')"), 6000)); await appShot("settings-connected");

  for (const [n, scheme] of [["popup-dark", "dark"], ["popup-light", "light"]]) { await c("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: scheme }] }, popup); await sleep(200); const p = await c("Page.captureScreenshot", { format: "png", clip: { x: 0, y: 0, width: 336, height: 340, scale: 1 } }, popup); fs.writeFileSync(path.join(WORK, n + ".png"), Buffer.from(p.data, "base64")); }
  await c("Page.bringToFront");

  if (REAL) {
    for (const [n, url] of (process.env.ONLY ? [[process.env.ONLY.split("|")[0], process.env.ONLY.split("|")[1]]] : [["GitHub", "https://github.com/login"], ["Google", "https://accounts.google.com/signin"], ["Supabase", "https://supabase.com/dashboard/sign-in"], ["Cloudflare", "https://dash.cloudflare.com/login"], ["Amazon", "https://www.amazon.com/ap/signin?openid.return_to=https%3A%2F%2Fwww.amazon.com%2F&openid.identity=http%3A%2F%2Fspecs.openid.net%2Fauth%2F2.0%2Fidentifier_select&openid.assoc_handle=usflex&openid.mode=checkid_setup&openid.claimed_id=http%3A%2F%2Fspecs.openid.net%2Fauth%2F2.0%2Fidentifier_select&openid.ns=http%3A%2F%2Fspecs.openid.net%2Fauth%2F2.0"], ["Facebook", "https://www.facebook.com/login"], ["PayPal", "https://www.paypal.com/signin"], ["Netflix", "https://www.netflix.com/login"]])) {
      try {
        await add(n, `made-up-${n.toLowerCase()}@example.com`, new URL(url).origin, "Made-up-Real-7!");
        await go(url); await sleep(7000);
        const field = await ev(`(()=>{const v=e=>e.checkVisibility({opacityProperty:true,visibilityProperty:true})&&e.getBoundingClientRect().width>20&&(()=>{e.scrollIntoView({block:"center"});const r=e.getBoundingClientRect();return e.contains(document.elementFromPoint(r.x+r.width/2,r.y+r.height/2))||!!e.closest("label,div")?.contains(document.elementFromPoint(r.x+r.width/2,r.y+r.height/2))&&getComputedStyle(e).pointerEvents!=="none"})();const e=[...document.querySelectorAll("input[type=password]")].find(v)||[...document.querySelectorAll("input[type=email],input[type=text],input[type=tel]")].find(v);if(!e)return null;e.scrollIntoView({block:"center"});const r=e.getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]})()`);
        if (!field) { console.log("SKIP  " + n + ": no sign-in box on the page | " + await ev("document.title")); await shot("real-" + n); continue; }
        await mouse(...field); const seen = await until(async () => (await boxText()).includes("made-up-"), 5000); await shot("real-" + n);
        if (seen) await press("made-up-"); await sleep(500);
        const values = await ev("[...document.querySelectorAll('input')].filter(e=>/^made-up-/i.test(e.value)).map(e=>e.type+':'+e.value).join(' ')");
        if (!seen) console.log("INFO", JSON.stringify(field), await ev(`(()=>{const d=e=>e&&(e.tagName+" "+e.type+" "+e.name+" "+e.id+" ac="+e.getAttribute("autocomplete"));return JSON.stringify([[...document.querySelectorAll("input")].map(e=>d(e)+" "+e.checkVisibility()+" "+Math.round(e.getBoundingClientRect().x)+","+Math.round(e.getBoundingClientRect().y)+","+Math.round(e.getBoundingClientRect().width)),d(document.elementFromPoint(${field})),d(document.activeElement),innerWidth,innerHeight])})()`));
        check(n, seen && values.includes("made-up-"), values);
      } catch (e) { check(n, false, e.message.slice(0, 120)); }
    }
    throw new Error("end of the real-page check");
  }

  const put = (category, fields, secrets) => js(`return (await inv('save_item_edit',{item:{id:'',category:'${category}',favorite:false,created_at:0,updated_at:0,title:'',username:'',url:'',tags:[],cardholder:'',card_expiry:'',has_password:false,has_notes:false,has_totp:false,has_card_number:false,has_card_cvv:false,has_card_pin:false,has_api_key:false,has_api_secret:false,has_license_key:false,...${safe(fields)}},secrets:${safe(secrets)}})).id`);
  const CARD = { title: "Spare card", cardholder: "Ada L", card_expiry: "09/29" }, CARD_SECRETS = { card_number: "4242 4242 4242 4242", card_cvv: "123" };
  let changed = "Made-up-One-1!";
  if (part("sites")) {
  // Sign in on another address of the same company
  await go("https://console.example.com/login"); await clickOn("[name=password]");
  check("the login shows on console.example.com", await until(async () => (await boxText()).includes("ada@example.com"), 5000), await boxText()); await shot("menu");
  check("the page can't read the menu", !(await ev("document.documentElement.innerHTML+[...document.querySelectorAll('*')].map(e=>e.shadowRoot?.innerHTML||'').join('')")).includes("ada@example.com"));
  check("nothing is filled before a click", (await val("[name=password]")) === "");
  await press("ada@example.com");
  check("a click fills both boxes", (await val("[name=email]")) === "ada@example.com" && (await val("[name=password]")) === "Made-up-One-1!");
  await clickOn("button"); await sleep(2500);
  check("signing in with a saved login asks nothing", (await ev("location.pathname")) === "/home" && (await box()).length === 0, await boxText());

  // Other sites get nothing
  for (const site of ["https://example.com.evil.net", "https://notexample.com", "https://shop.example"]) {
    await go(site + "/login"); await clickOn("[name=password]"); await sleep(1000);
    check(`nothing shows on ${new URL(site).host}`, (await box()).length === 0, await boxText());
  }
  await go("https://news.test/news"); await clickOn("[name=email]"); await sleep(1000);
  check("nothing shows on a newsletter box", (await box()).length === 0);

  // Tricks
  await go("https://accounts.example.com/covered"); await ev("window.go=1"); await clickOn("[name=password]"); await sleep(900);
  try { await press("ada@example.com"); } catch {}
  check("the menu did open on the trick page", (await boxText()).includes("ada@example.com"));
  check("a page that covers the menu gets nothing", (await val("[name=password]")) === "", await boxText());
  await go("https://accounts.example.com/login"); await clickOn("[name=password]"); await until(async () => (await box()).length);
  await ev("[...document.documentElement.children].pop().click();document.querySelector('[name=password]').dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true}))"); await sleep(600);
  check("a page can't click for you", (await val("[name=password]")) === "");

  await go("https://accounts.example.com/sandbox"); await clickOn("[name=password]"); await sleep(1200);
  check("a page in a sandbox gets nothing", (await box()).length === 0 && (await val("[name=password]")) === "", await boxText());
  await go("https://accounts.example.com/open"); await clickOn("[name=password]"); await press("ada@example.com");
  check("nothing is filled where it would be sent without encryption", (await val("[name=password]")) === "" && (await boxText()).includes("without encryption"), await boxText());
  const quick = await put("card", CARD, CARD_SECRETS); await go("https://shop.test/bait"); for (let i = 0; i < 12; i++) await mouse(100, 140);
  check("fast clicks can't pick a card", (await val("#n")) === ""); await sleep(1000); await press("Spare card"); await sleep(400);
  check("a calm click still can", (await val("#n")) === "4242424242424242", await boxText()); await js(`await inv('delete_item',{id:'${quick}'})`);
  await go("https://accounts.example.com/login");

  // A new login typed by hand
  await typeIn("[name=email]", "grace@example.com"); await typeIn("[name=password]", "Wrong-guess-9!"); await clickOn("button"); await sleep(2500);
  check("a refused password isn't offered for saving", (await ev("location.pathname")) === "/login" && !(await boxText()).includes("Save this login"), await boxText());
  accept = "Typed-by-hand-3!"; await typeIn("[name=email]", "grace@example.com"); await typeIn("[name=password]", accept); await clickOn("button");
  check("an accepted new login is offered", await until(async () => (await boxText()).includes("Save this login?") && (await boxText()).includes("grace@example.com"), 6000), await boxText()); await shot("save");
  await press("Save");
  const grace = (await list("grace"))[0]; check("it is saved with the right password", grace && (await saved(grace.id, "password")) === "Typed-by-hand-3!", grace?.title);

  }
  if (part("saving")) {
  // Sign up with a made-up password
  await go("https://newsite.test/signup"); await typeIn("[name=email]", "new@example.com"); await clickOn("[name=password]");
  check("a strong password is offered", await until(async () => (await boxText()).includes("Use a strong password"), 5000)); await shot("signup"); await press("Use a strong password");
  const made = await val("[name=password]"); check("both new boxes get the same strong password", made?.length === 20 && made === (await val("[name=confirm]")), made?.length);
  await press("Save"); const fresh = (await list("newsite.test"))[0];
  check("the new account is saved before the form is sent", fresh?.subtitle === "new@example.com" && (await saved(fresh.id, "password")) === made);

  // Change a password: the old one is kept, and Ahiram asks whose it is
  await go("https://accounts.example.com/change"); await clickOn("[name=current]"); await press("ada@example.com");
  check("the current password goes in the current box only", (await val("[name=current]")) === "Made-up-One-1!" && (await val("[name=new]")) === "");
  await clickOn("[name=new]"); await press("Use a strong password"); changed = await val("[name=new]"); await shot("whose");
  check("the new password goes in the new boxes only", changed.length === 20 && changed === (await val("[name=again]")) && (await val("[name=current]")) === "Made-up-One-1!");
  check("it asks whose password it is", (await boxText()).includes("Whose password changed"), await boxText()); await press("ada@example.com");
  check("the new password is saved", (await saved(ada, "password")) === changed); check("the old password is kept", (await saved(ada, "previous_password")) === "Made-up-One-1!");

  // Two pages: username first, then password
  await go("https://accounts.example.com/step"); await clickOn("[name=identifier]"); await press("ada@example.com");
  check("step one gets the username", (await val("[name=identifier]")) === "ada@example.com"); await clickOn("#a button"); await clickOn("[name=password]"); await press("ada@example.com");
  check("step two gets the password", (await val("[name=password]")) === changed);
  await go("https://two.test/step"); await typeIn("[name=identifier]", "hopper"); await clickOn("#a button"); await typeIn("[name=password]", "Two-steps-4!"); await clickOn("#b button");
  check("a two-step login keeps its username", await until(async () => (await boxText()).includes("Save this login?") && (await boxText()).includes("hopper"), 6000), await boxText()); await press("Not now"); await sleep(300);
  check("Not now saves nothing", (await list("two.test")).length === 0);

  // Cards: only the payment company whose box was clicked gets one
  await put("card", CARD, CARD_SECRETS);
  await put("note", { title: "Private note" }, { notes: "SECRET" }); await put("api_key", { title: "Cloud key", url: "https://shop.test" }, { api_key: "SECRET" });
  await go("https://shop.test/pay"); await sleep(6000); await c("Page.navigate", { url: "https://shop.test/pay?self" }); await sleep(2500);
  check("a frame can't call up the cards by itself", !(await boxText()).includes("Spare card"), await boxText());
  await go("https://shop.test/pay"); await ev("window.got=[];addEventListener('message',e=>got.push(e.data))"); const at = await ev("(()=>{const r=document.querySelector('iframe').getBoundingClientRect();return [r.x,r.y]})()"); await mouse(at[0] + 80, at[1] + 52);
  check("a card box in a payment frame shows the cards", await until(async () => (await boxText()).includes("Spare card") && (await boxText()).includes("Card box by js.payco.test"), 5000), await boxText()); await shot("card");
  check("no notes, API keys or logins are listed", !/note|key|ada$/i.test((await box()).filter((b) => b.button).map((b) => b.text).join()));
  await press("Spare card"); await sleep(600); const got = await ev("got");
  check("the clicked payment frame gets the card", got.includes("js.payco.test 4242424242424242|09/29|123"), got.at(-1)); check("another frame on the page gets nothing", !got.some((g) => g.startsWith("ads.test")));
  await go("https://shop.test/ownpay"); await clickOn("[name=card_number]"); await press("Spare card"); await sleep(400);
  check("a shop's own card form is filled, menus too", JSON.stringify(await ev("[...document.querySelectorAll('input,select')].map(e=>e.value)")) === JSON.stringify(["Ada L", "4242424242424242", "9", "2029", "123"]), JSON.stringify(await ev("[...document.querySelectorAll('input,select')].map(e=>e.value)")));

  } else if (part("window", "window-cards", "form", "refused", "away")) {
    await add("Example", "grace@example.com", "https://accounts.example.com", "Typed-by-hand-3!");
    await put("card", CARD, CARD_SECRETS); await put("note", { title: "Private note" }, { notes: "SECRET" }); await put("api_key", { title: "Cloud key", url: "https://shop.test" }, { api_key: "SECRET" }); await reload();
  }

  if (part("library")) {
  for (const [t, u, w] of [["Amazon", "ada@example.com", "https://www.amazon.com"], ["Noon", "ada@example.com", "https://noon.com"], ["GitHub", "ada", "https://github.com"], ["Cloudflare", "ada@example.com", "https://dash.cloudflare.com"], ["Netflix", "ada@example.com", "https://netflix.com"]]) await add(t, u, w, "Made-up-Group-8!");
  await reload(); await js("await click('Logins')"); await appShot("groups");
  check("logins are sorted into groups", await js("const t=[...document.querySelectorAll('.group-label')].map(e=>e.innerText.replace(/\\s+/g,' ')).join();return t.includes('Shopping 2')||t.includes('Shopping 3')"), await js("return [...document.querySelectorAll('.group-label')].map(e=>e.innerText.replace(/\\s+/g,' ')).join()"));
  await js("document.querySelector('.list-toolbar [role=combobox]').click();await new Promise(r=>setTimeout(r,200))"); await appShot("groups-open"); await js("[...document.querySelectorAll('[role=option]')].find(o=>o.textContent.startsWith('Tech')).click();await new Promise(r=>setTimeout(r,200))");
  check("choosing a group shows only that group", await js("return document.querySelectorAll('.group-label').length===1&&document.querySelectorAll('.item-row').length===2"));
  // Your own groups
  const setBox = (label, v) => js(`const e=[...document.querySelectorAll('.modal label')].find(l=>l.textContent.startsWith('${label}')).querySelector('input');Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(e,'${v}');e.dispatchEvent(new Event('input',{bubbles:true}));await new Promise(r=>setTimeout(r,200))`);
  const pickBox = (t) => js(`[...document.querySelectorAll('.pick-list label')].find(l=>l.textContent.startsWith('${t}')).click();await new Promise(r=>setTimeout(r,150))`);
  const choose = (n, t) => js(`document.querySelectorAll('${n} [role=combobox]')[0].click();await new Promise(r=>setTimeout(r,200));[...document.querySelectorAll('[role=option]')].find(o=>o.textContent.startsWith('${t}')).click();await new Promise(r=>setTimeout(r,500))`);
  const labels = () => js("return [...document.querySelectorAll('.group-label')].map(e=>e.innerText.replace(/\\s+/g,' ')).join()");
  await choose(".list-toolbar", "New group"); await setBox("Name", "My shops"); await pickBox("Amazon"); await pickBox("Noon"); await appShot("group-new"); await js("await click('Make group')"); await sleep(500);
  check("a new group holds the chosen logins", (await labels()) === "My shops 2", await labels()); await appShot("group-made");
  await js("await click('Edit')"); await setBox("Name", "Favourite shops"); await pickBox("Noon"); await js("await click('Save')"); await sleep(500);
  check("a group can be renamed and a login taken out", (await labels()) === "Favourite shops 1", await labels());
  await choose(".list-toolbar", "All groups"); await js("[...document.querySelectorAll('.item-row')].find(e=>e.innerText.startsWith('Netflix')).click();await new Promise(r=>setTimeout(r,500))"); await appShot("group-one"); await choose(".detail", "Favourite shops");
  check("one login can be moved from its own page", (await labels()).includes("Favourite shops 2"), await labels());
  await choose(".list-toolbar", "Favourite shops"); const before = (await list("")).length; await js("await click('Edit');await click('Delete group')"); await sleep(500);
  check("deleting a group keeps its logins", !(await labels()).includes("Favourite") && (await labels()).includes("Entertainment 1") && (await list("")).length === before, await labels());

  // Backup codes from a downloaded file, for the right one of two Cloudflare accounts
  await add("Cloudflare", "work@example.com", "https://dash.cloudflare.com", "Made-up-Group-9!");
  const download = path.join(WORK, "cloudflare codes work@example.com.txt"); fs.writeFileSync(download, "Cloudflare backup codes\r\n\r\n1. a1b2-c3d4\r\n2. e5f6-a7b8\r\n3. c9d0-e1f2\r\n");
  await reload(); await js("await click('Backup Codes')"); await appShot("codes-empty"); await js("await click('Import from a file')");
  for (const part of [path.parse(WORK).root.slice(0, 2), ...path.resolve(WORK).split(path.sep).slice(1), path.basename(download)]) await js(`for(let i=0;i<40;i++){const b=[...document.querySelectorAll('.files button')].find(b=>b.textContent.trim().replace(/[\\\\/]+$/,'').endsWith(${safe(part)}));if(b){b.scrollIntoView();b.click();await new Promise(r=>setTimeout(r,500));return}await new Promise(r=>setTimeout(r,100))}throw Error('no '+${safe(part)}+' in '+document.querySelector('.files').innerText)`);
  await appShot("codes-choose"); await js("[...document.querySelectorAll('.modal-actions button')].pop().click();await new Promise(r=>setTimeout(r,900))"); await appShot("codes-form");
  check("the codes are read and the right account is found", await js("const t=document.querySelector('.editor');return t.innerText.includes('work@example.com')&&t.querySelector('textarea').value==='a1b2-c3d4\\ne5f6-a7b8\\nc9d0-e1f2'"), await js("return document.querySelector('.editor')?.innerText.replace(/\\s+/g,' ').slice(0,160)"));
  await js("await click('Save');await new Promise(r=>setTimeout(r,600))"); await appShot("codes-ask"); await js("await click('Delete the file');await new Promise(r=>setTimeout(r,500))");
  check("the downloaded file is deleted after a yes", !fs.existsSync(download));
  await js("await click('Show codes')"); await js("[...document.querySelectorAll('.code button')].find(b=>b.textContent==='Mark used').click();await new Promise(r=>setTimeout(r,900))"); await appShot("codes-list");
  check("a code can be marked used", await js("return document.querySelector('.codes-head').innerText.includes('2 of 3 left')&&document.querySelector('.item-sub').innerText==='work@example.com · 2 left'"), await js("return document.querySelector('.item-sub')?.innerText"));
  await js("await click('Open')"); await appShot("codes-login");
  check("the login shows its backup codes", await js("return document.querySelector('.detail').innerText.includes('Backup codes')&&document.querySelector('.detail').innerText.includes('2 left')"));

  }

  if (part("window", "window-cards", "form", "refused", "away")) {
  // The assistant asks through its own small server, and the person answers in the Ahiram window
  const mcp = spawn(EXE, ["--mcp"], { env, stdio: ["pipe", "pipe", "ignore"] }); let out = "", rid = 0; const rwait = new Map(); let heard = ""; const forms = []; let noticeSaid = "";
  const reply = (action, content) => mcp.stdin.write(JSON.stringify({ jsonrpc: "2.0", id: forms.at(-1).id, result: { action, ...(content ? { content } : {}) } }) + "\n");
  const formAfter = (n) => until(() => forms.length > n, 20000);
  const flip = (label) => js(`await click('AI assistants');[...document.querySelectorAll('.switches .check')].find(l=>l.textContent.startsWith(${safe(label)})).querySelector('input').click();await new Promise(r=>setTimeout(r,700))`);
  const place = (where) => js(`await click('AI assistants');document.querySelector('.full-pane [role=combobox]').click();await new Promise(r=>setTimeout(r,200));[...document.querySelectorAll('[role=option]')].find(o=>o.textContent.startsWith(${safe(where)})).click();await new Promise(r=>setTimeout(r,700))`);
  mcp.stdout.on("data", (d) => { out += d; heard += d; const lines = out.split("\n"); out = lines.pop(); for (const l of lines) { const m = JSON.parse(l); if (m.method === "elicitation/create") { forms.push(m); continue; } { const done = rwait.get(m.id); if (typeof done === "function") done(m.result); } rwait.delete(m.id); } });
  const rpc = (method, params = {}) => { const id = ++rid; mcp.stdin.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n"); return new Promise((r) => rwait.set(id, r)); };
  const tool = async (name, args) => { const x = await rpc("tools/call", { name, arguments: args }); return x.content[0].text; };
  const hello = await rpc("initialize", { protocolVersion: "2025-11-25", capabilities: { elicitation: { form: {}, url: {} } }, clientInfo: { name: "trial", version: "1" } }); mcp.stdin.write('{"jsonrpc":"2.0","method":"notifications/initialized"}\n');
  check("The assistant's server answers", hello.serverInfo.name === "ahiram" && (await rpc("tools/list")).tools.map((t) => t.name).join() === "sign_in,sign_up,fill_card");
  check("The assistant gets nothing until it is turned on", (await tool("sign_in", { site: "example.com", why: "x" })).includes("turned off"));
  await flip("Sign in to websites"); check("each switch is separate", (await tool("fill_card", { site: "shop.test", what: "x", amount: "$1" })).includes("Payment cards are turned off") && (await tool("sign_up", { site: "new.test", username: "x", why: "x" })).includes("Making accounts is turned off"));
  await flip("Fill in payment cards"); await flip("Make new accounts");
  let asking, n;
  if (part("window", "window-cards")) await place("In the Ahiram window");
  if (part("window")) { await appShot("assistant-page-window");
  accept = changed; await go("https://accounts.example.com/login");
  asking = tool("sign_in", { site: "example.com", why: "to check your billing page" });
  check("the Ahiram window asks", await until(() => js("return document.body.innerText.includes('An AI assistant wants to sign in')&&document.body.innerText.includes('accounts.example.com')"), 15000)); await appShot("assistant-asks");
  check("Allow needs an account when there are two", await js("return btn('Allow once').disabled")); await sleep(2500);
  check("nothing is filled before the answer", (await val("[name=password]")) === "");
  await js("[...document.querySelectorAll('.asks button')].find(b=>b.textContent.includes('ada@')).click();await new Promise(r=>setTimeout(r,1200));await click('Allow once')");
  const told = await asking; check("The assistant hears it is done", told.includes("was filled in"), told);
  check("and Chrome is signed in", await until(async () => (await ev("location.pathname")) === "/home", 8000));
  await go("https://accounts.example.com/step"); asking = tool("sign_in", { site: "accounts.example.com", why: "two pages" }); await until(() => js("return document.body.innerText.includes('An AI assistant wants to sign in')"), 15000);
  await js("[...document.querySelectorAll('.asks button')].find(b=>b.textContent.includes('ada@')).click();await new Promise(r=>setTimeout(r,1200));await click('Allow once')");
  check("a two-page sign-in works", (await asking).includes("was filled in") && await until(() => ev("!document.getElementById('b')"), 8000));
  await go("https://accounts.example.com/tricky"); asking = tool("sign_in", { site: "example.com", why: "many buttons" }); await until(() => js("return document.body.innerText.includes('An AI assistant wants to sign in')"), 15000);
  check("Allow can't be hit in the first moment", await js("[...document.querySelectorAll('.asks button')][0].click();await new Promise(r=>setTimeout(r,50));return btn('Allow once').disabled"));
  await js("[...document.querySelectorAll('.asks button')].find(b=>b.textContent.includes('ada@')).click();await new Promise(r=>setTimeout(r,1200));await click('Allow once')"); await asking;
  check("the right button is pressed among many", await until(async () => (await ev("location.pathname")) === "/home", 8000), await ev("document.title+' '+location.pathname"));
  }
  if (part("window-cards")) {
  accept = changed; await go("https://shop.test/splitpay"); await sleep(1000); asking = tool("fill_card", { site: "shop.test", what: "a book", amount: "$20" });
  check("a card request shows the shop, the card box and the amount", await until(() => js("const t=document.body.innerText;return t.includes('An AI assistant wants to use a card')&&t.includes('shop.test')&&t.includes('js.payco.test')&&t.includes('$20, a book')"), 20000)); await appShot("assistant-card");
  await ev("window.got=[];addEventListener('message',e=>got.push(e.data))"); await sleep(1200); await js("await click('Allow once')");
  check("every part of a split card box is filled and nothing is paid", (await asking).includes("Nothing was paid") && await until(async () => (await ev("got")).filter((g) => g === "js.payco.test 4242424242424242|09/29|123").length >= 2, 6000));
  await go("https://shop.test/pay"); check("two companies' card boxes are refused", (await tool("fill_card", { site: "shop.test", what: "a book", amount: "$20" })).includes("won't guess"));
  await go("https://example.com.evil.net/login"); asking = tool("sign_in", { site: "example.com.evil.net", why: "x" });
  check("a fake site has no login to give", (await asking).includes("no login for that site"), await asking);
  check("The assistant can't quickly try many sites", (await tool("sign_in", { site: "example.com", why: "x" })).includes("just said no")); await sleep(5500);
  await go("https://accounts.example.com/login"); asking = tool("sign_in", { site: "example.com", why: "again" }); await until(() => js("return document.body.innerText.includes('An AI assistant wants to sign in')"), 15000); await js("await click(\"Don't allow\")");
  check("no means no", (await asking).includes("said no") && (await val("[name=password]")) === "" && (await tool("sign_in", { site: "example.com", why: "please" })).includes("just said no"));
  await js("await inv('lock_vault')"); check("a locked vault stays locked", (await tool("sign_in", { site: "example.com", why: "x" })).includes("locked")); await js(`await inv('unlock_vault',{masterPassword:'${PW}',secretKey:null})`);
  check("The assistant never saw a username, password or card", !/ada@|grace@|4242|Made-up/.test(heard) && !heard.includes(changed));
  await reload();

  }

  // The same, answered in a form in the AI app
  if (part("form", "refused", "away")) { await place("In the AI app"); accept = changed; if (!ONLY) await sleep(5500); }
  if (part("form")) {
  await go("https://accounts.example.com/login"); n = forms.length; asking = tool("sign_in", { site: "example.com", why: "to check your billing page" });
  check("The assistant is asked to show a form", await formAfter(n)); const shown = forms.at(-1)?.params;
  check("the form names the site and hides most of each name", shown?.message.startsWith("Let your AI assistant sign in to accounts.example.com/login?") && shown.message.includes("It says: to check your billing page") && shown.requestedSchema.properties.item.oneOf.map((o) => o.title).join(" / ").includes("a•••@example.com"), JSON.stringify(shown?.requestedSchema.properties.item.oneOf.map((o) => o.title)));
  await sleep(2500); check("nothing is filled before the answer in the AI app", (await val("[name=password]")) === "" && !(await js("return document.body.innerText.includes('An AI assistant wants to')")));
  reply("accept", { item: shown.requestedSchema.properties.item.oneOf.find((o) => o.title.includes("a•••@"))?.const });
  const told2 = await asking; check("a yes in the AI app signs in, and the assistant is told to say so", told2.includes("tell the person that you used Ahiram to sign in to accounts.example.com") && await until(async () => (await ev("location.pathname")) === "/home", 8000), told2);
  const note = await until(async () => (await (await fetch("http://127.0.0.1:9333/json")).json()).find((t) => t.url.includes("#notice=")), 6000);
  check("a notice shows on the screen", note && decodeURIComponent(note.url.replaceAll("+", " ")).includes("An AI assistant used Ahiram to sign in to accounts.example.com"), note?.url);
  if (note) { await sleep(1500); const nws = new WebSocket(note.webSocketDebuggerUrl); await new Promise((r) => { nws.onopen = r; }); const words = await new Promise((r) => { nws.onmessage = (m) => r(JSON.parse(m.data)); nws.send(JSON.stringify({ id: 2, method: "Runtime.evaluate", params: { expression: "document.body.innerText+\u0027|\u0027+String(typeof window.__TAURI_INTERNALS__?.invoke)", returnByValue: true } })); }); nws.onmessage = null; const tried = await new Promise((r) => { nws.onmessage = (m) => { const d = JSON.parse(m.data); if (d.id === 3) r(d); }; nws.send(JSON.stringify({ id: 3, method: "Runtime.evaluate", params: { expression: "window.__TAURI_INTERNALS__.invoke('assistant_settings').then(()=>'worked',e=>String(e))", awaitPromise: true, returnByValue: true } })); }); noticeSaid = tried.result.result.value; check("the notice can be read", words.result.result.value.startsWith("An AI assistant used Ahiram to sign in"), words.result.result.value); const png = await new Promise((r) => { nws.onmessage = (m) => r(JSON.parse(m.data)); nws.send(JSON.stringify({ id: 1, method: "Page.captureScreenshot", params: { format: "png" } })); }); fs.writeFileSync(path.join(WORK, "notice.png"), Buffer.from(png.result.data, "base64")); nws.close(); }
  check("the notice goes away by itself", await until(async () => !(await (await fetch("http://127.0.0.1:9333/json")).json()).some((t) => t.url.includes("#notice=")), 12000));
  check("and closing it doesn't lock Ahiram", !(await js("return (await inv('vault_status')).locked")));

  await go("https://new2.test/signup"); n = forms.length; asking = tool("sign_up", { site: "new2.test", username: "suggested@example.com", why: "you asked for an account" }); await formAfter(n);
  check("a sign-up form suggests the name", forms.at(-1).params.requestedSchema.properties.username.default === "suggested@example.com"); reply("accept", { username: "mine@example.com" }); const told3 = await asking; await sleep(700);
  const madeUp = await val("[name=password]"); const newOne = (await list("new2.test"))[0];
  check("the new account is filled in and saved, not sent", told3.includes("sign up on new2.test") && madeUp?.length === 20 && madeUp === (await val("[name=confirm]")) && (await val("[name=email]")) === "mine@example.com" && newOne && (await saved(newOne.id, "password")) === madeUp && (await ev("location.pathname")) === "/signup", told3);
  check("The assistant never saw the new password", !heard.includes(madeUp));
  await ev("document.querySelector('[name=password]').type='text'"); await sleep(200);
  check("a page can't show a password filled for the assistant", (await ev("document.querySelector('[name=password]').type")) === "password");

  check("the notice window can't use the app", noticeSaid.includes("Not from this window"), noticeSaid);

  }

  // Pages that look like a sign-in or a sign-up, but are not
  if (part("refused")) {
  await go("https://accounts.example.com/delete"); check("a page that deletes an account isn't taken for a sign-in", await until(async () => (await tool("sign_in", { site: "example.com", why: "x" })).includes("No page of that site"), 90000));
  for (const wrong of ["/onebox", "/setnew"]) { await go("https://new3.test" + wrong); n = forms.length; asking = tool("sign_up", { site: "new3.test", username: "a@example.com", why: wrong }); await sleep(6000); check("not taken for a sign-up form: " + wrong, forms.length === n); mcp.stdin.write(JSON.stringify({ jsonrpc: "2.0", method: "notifications/cancelled", params: { requestId: rid } }) + "\n"); await asking; }
  check("nothing was saved for them", (await list("new3.test")).length === 0);
  }

  if (part("away")) {
  // Away: the window locks, but a yes in the AI app still works
  await js("await click('AI assistants');await click('4 hours')"); await appShot("assistant-page"); await js("document.querySelector('[aria-label=\"Lock and close\"]').click();await new Promise(r=>setTimeout(r,1500))");
  check("while away the window is locked", await js("return (await inv('vault_status')).locked && !!(await inv('list_items',{query:null,category:null,tag:null,favoritesOnly:false}).then(()=>'',e=>String(e)))"));
  await go("https://accounts.example.com/login"); await clickOn("[name=password]"); check("and the extension menu is locked too", await until(async () => (await boxText()).includes("Ahiram is locked"), 5000)); await c("Input.dispatchKeyEvent", { type: "keyDown", key: "Escape" });
  n = forms.length; asking = tool("sign_in", { site: "example.com", why: "while you are out" }); await formAfter(n); reply("accept", { item: forms.at(-1)?.params.requestedSchema.properties.item.oneOf.find((o) => o.title.includes("a•••@"))?.const });
  check("a request allowed in the AI app works while away", (await asking).includes("was filled in") && await until(async () => (await ev("location.pathname")) === "/home", 8000));
  await js(`await inv('unlock_vault',{masterPassword:'${PW}',secretKey:null})`); await reload(); await js("await click('AI assistants');await new Promise(r=>setTimeout(r,600));document.querySelector('.activity').scrollIntoView({block:'start'})"); await appShot("assistant-activity");
  check("coming back ends away time", (await js("return (await inv('assistant_settings')).away_until")) === 0);
  const log = await js("return (await inv('assistant_activity')).map(a=>a.kind+' '+a.site+' '+a.result)");
  check("everything is in the activity list", ["login accounts.example.com Signed in", ...(ONLY ? [] : ["signup new2.test Account details filled in", "card shop.test Card filled in", "login accounts.example.com You said no", "login example.com.evil.net No saved login"])].every((x) => log.includes(x)), log.length + " entries");
  await go("https://accounts.example.com/login"); n = forms.length; asking = tool("sign_in", { site: "example.com", why: "again" }); await formAfter(n); reply("decline"); check("a no in the AI app means no", (await asking).includes("said no") && (await val("[name=password]")) === "");
  }
  mcp.kill(); await reload();
  }

  // Locked, closed, disconnected
  if (part("library")) {
  await js("await inv('lock_vault')"); await go("https://accounts.example.com/login"); await clickOn("[name=password]");
  check("a locked vault only offers to open Ahiram", await until(async () => (await boxText()).includes("Ahiram is locked"), 5000) && !(await boxText()).includes("ada@"), await boxText()); await shot("locked");
  await js(`await inv('unlock_vault',{masterPassword:'${PW}',secretKey:null})`); await ev("document.activeElement.blur()"); await clickOn("[name=password]");
  check("it works again after unlocking, without a new code", await until(async () => (await boxText()).includes("ada@example.com"), 5000));
  await js("await inv('disconnect_chrome')"); await ev("document.activeElement.blur()"); await clickOn("[name=password]"); await sleep(1000);
  check("after Disconnect Chrome gets nothing", (await box()).length === 0, await boxText());
  ws.close(); const gone = new Promise((r) => app.on("exit", r)); app.kill(); await gone; app = null; await sleep(500);
  await ev("location.reload()", popup).catch(() => {});
  check("a closed app is reported", await until(() => ev("document.getElementById('state').textContent==='Closed'", popup), 8000), await ev("document.getElementById('say').textContent", popup));
  await ev("document.getElementById('open').click()", popup); await until(async () => { await sleep(1500); await ev("location.reload()", popup).catch(() => {}); await sleep(500); return ev("document.getElementById('state').textContent==='Locked'", popup); }, 20000);
  check("Open Ahiram starts the app", await until(() => ev("document.getElementById('state').textContent==='Locked'", popup), 15000), await ev("document.getElementById('state').textContent", popup));
  }
} catch (e) { bad++; console.log("STOPPED  " + (e.stack || e)); try { await shot("stopped"); } catch {} }
finally {
  try { await c("Browser.close", {}, null); } catch {}
  // The copy that "Open Ahiram" started: end only trial copies, by their own path.
  try { execFileSync("powershell", ["-NoProfile", "-Command", `Get-Process ahiram -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq '${EXE.replaceAll("/", "\\")}' } | Stop-Process -Force`]); } catch {}
  app?.kill(); server.close();
  try { execFileSync("reg", ["delete", "HKCU\\Software\\Google\\Chrome\\NativeMessagingHosts\\com.strongbox.trial", "/f"], { stdio: "ignore" }); } catch {}
}
console.log(bad ? `${bad} PROBLEMS` : "ALL PASSED"); process.exit(bad ? 1 : 0);
