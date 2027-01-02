// Drives the real trial app through its own window. Made-up data only.
import { spawn, execFileSync } from "node:child_process";
import fs from "node:fs"; import path from "node:path";
const HERE = import.meta.dirname, REPO = path.join(HERE, "..", "..");
const EXE = path.resolve(process.argv[2]), WORK = path.join(REPO, "test-work", "app"), DIR = path.join(WORK, "vault"), SHOTS = path.join(WORK, "shots"), STICK = path.join(WORK, "stick"), COPY = path.join(WORK, "stick-copy");
fs.rmSync(WORK, { recursive: true, force: true, maxRetries: 20, retryDelay: 500 });
fs.mkdirSync(DIR, { recursive: true }); fs.mkdirSync(SHOTS, { recursive: true });
const PW = "Violet-Harbor-Cactus-58-TRIAL", PW2 = "Marble-Tundra-Whistle-73-TRIAL";
// A value written into a script: quotes and the few characters that JSON leaves alone are escaped.
const safe = (v) => JSON.stringify(v).replace(/[<>\u2028\u2029]/g, (ch) => "\\u" + ch.charCodeAt(0).toString(16).padStart(4, "0"));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const began = Date.now(), at0 = () => ((Date.now() - began) / 1000).toFixed(0).padStart(3) + "s";
let app, ws, seq = 0, bad = 0; const wait = new Map(), consoleErrors = [];
const check = (name, ok, extra = "") => { if (!ok) bad++; console.log(`${at0()} ${ok ? "PASS" : "FAIL"}  ${name}${extra ? "  | " + extra : ""}`); };
function send(method, params = {}) { const id = ++seq; ws.send(JSON.stringify({ id, method, params })); return new Promise((r) => wait.set(id, r)); }
async function js(expression) {
  const r = await send("Runtime.evaluate", { expression: `(async()=>{${expression}})()`, awaitPromise: true, returnByValue: true });
  if (r.result?.exceptionDetails) throw new Error(r.result.exceptionDetails.exception?.description || r.result.exceptionDetails.exception?.value || JSON.stringify(r.result.exceptionDetails));
  return r.result?.result?.value;
}
const HELP = `window.T={
 vis:e=>!!e&&e.offsetParent!==null,
 btn:t=>[...document.querySelectorAll('button')].find(b=>b.textContent.trim()===t&&T.vis(b)),
 click:async t=>{for(let i=0;i<60;i++){const b=T.btn(t);if(b&&!b.disabled){b.click();await new Promise(r=>setTimeout(r,350));return true}await new Promise(r=>setTimeout(r,100))}throw 'no button '+t},
 field:t=>[...document.querySelectorAll('label')].filter(l=>l.textContent.trim().startsWith(t)&&T.vis(l)).map(l=>l.querySelector('input,textarea,select'))[0],
 set:async(t,v)=>{const e=T.field(t);if(!e)throw 'no field '+t;const p=e.tagName==='TEXTAREA'?HTMLTextAreaElement:HTMLInputElement;Object.getOwnPropertyDescriptor(p.prototype,'value').set.call(e,v);e.dispatchEvent(new Event('input',{bubbles:true}));await new Promise(r=>setTimeout(r,200))},
 text:()=>document.body.innerText, has:async(t,ms=8000)=>{const e=Date.now()+ms;while(Date.now()<e){if(document.body.innerText.includes(t))return true;await new Promise(r=>setTimeout(r,100))}return false},
 inv:(c,a)=>window.__TAURI_INTERNALS__.invoke(c,a), err:async(c,a)=>{try{await T.inv(c,a);return ''}catch(e){return String(e.message||e)}}};`;
async function start() {
  app = spawn(EXE, [], { env: { ...process.env, AHIRAM_DATA_DIR: DIR, AHIRAM_PRETEND_HELLO: "1", AHIRAM_PRETEND_STICK: STICK, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=9333 --remote-allow-origins=*", WEBVIEW2_USER_DATA_FOLDER: path.join(SHOTS, "..", "webview") }, stdio: "ignore" });
  let page;
  for (let i = 0; i < 100 && !page; i++) { await sleep(300); try { page = (await (await fetch("http://127.0.0.1:9333/json")).json()).find((p) => p.type === "page"); } catch {} }
  if (!page) throw new Error("the window never opened");
  ws = new WebSocket(page.webSocketDebuggerUrl); await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
  ws.onmessage = (m) => { const d = JSON.parse(m.data); if (d.id) { const done = wait.get(d.id); if (typeof done === "function") done(d); wait.delete(d.id); } else if (d.method === "Runtime.exceptionThrown") consoleErrors.push(d.params.exceptionDetails.exception?.description || d.params.exceptionDetails.text); else if (d.method === "Log.entryAdded" && d.params.entry.level === "error") consoleErrors.push(d.params.entry.text); };
  await send("Runtime.enable"); await send("Log.enable"); await send("Page.enable"); await send("Page.addScriptToEvaluateOnNewDocument", { source: HELP });
  // The window starts on a blank page and then loads the app, so wait for the app itself.
  for (let i = 0; ; i++) { await sleep(300); try { if (await js("return !!document.querySelector('.app-frame')&&!document.body.innerText.includes('Opening Ahiram')&&!!window.__TAURI_INTERNALS__")) break; } catch {} if (i > 100) throw new Error("the app page never loaded"); }
  await js(HELP);
  return js("return location.href");
}
async function kill() { ws?.close(); const done = new Promise((r) => app.on("exit", r)); app.kill(); await done; await sleep(1200); }
async function shot(n) { const r = await send("Page.captureScreenshot", { format: "png" }); fs.writeFileSync(path.join(SHOTS, n + ".png"), Buffer.from(r.result.data, "base64")); }
const clip = () => execFileSync("powershell", ["-NoProfile", "-Command", "Get-Clipboard -Raw"], { encoding: "utf8" }).trim();
const visible = () => /Tauri Window\|Ahiram\|visible=True/.test(execFileSync("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", path.join(HERE, "windows.ps1"), String(app.pid)], { encoding: "utf8" }));
const affinity = () => execFileSync("powershell", ["-NoProfile", "-Command", `Add-Type -Namespace A -Name B -MemberDefinition '[DllImport("user32.dll")] public static extern bool GetWindowDisplayAffinity(IntPtr h, out uint a); [DllImport("user32.dll")] public static extern IntPtr FindWindow(string c, string t);'; $a=0; $null=[A.B]::GetWindowDisplayAffinity((Get-Process -Id ${app.pid}).MainWindowHandle,[ref]$a); $a`], { encoding: "utf8" }).trim();

try {
  const url = await start();
  check("window opens on the create page", await js("return T.has('Create your vault')"), url);
  check("Test version banner shows", await js("return T.has('Test version')"));
  check("hidden from screenshots (0x11)", affinity() === "17", affinity()); await shot("1-create");
  await js("await T.set('Master Password','MasterPassword-TEST');await T.set('Confirm Master Password','MasterPassword-TEST');await T.click('Create vault')");
  check("weak Master Password refused", await js("return (await T.has('too easy to guess'))&&T.text().includes('Create your vault')"), await js("return document.querySelector('.error')?.innerText"));
  await js(`await T.set('Master Password','${PW}');await T.set('Confirm Master Password','${PW}');await T.click('Create vault')`);
  check("vault created, Secret Key shown once", await js("return T.has('Save your Secret Key',20000)"));
  const key = await js("return document.querySelector('.secret-key').innerText.trim()"); await shot("2-kit");
  check("Open vault button can be reached", await js("const b=T.btn('Open vault');b.scrollIntoView();const r=b.getBoundingClientRect();return r.top>=0&&r.bottom<=innerHeight+1"), await js("return innerWidth+'x'+innerHeight"));
  await js("document.querySelector('.check input').click();await T.click('Open vault')");
  check("vault opens empty", await js("return T.has('Load sample items')"));
  await js("await T.click('Load sample items')");
  const items = await js("return (await T.inv('list_items',{query:null,category:null,tag:null,favoritesOnly:false})).map(i=>[i.id,i.title])");
  check("sample items added", items.length > 0, items.length + " items");
  // Add a login by hand, with a comma list of tags
  await js("await T.click('Logins');await T.click('Add new login');await T.set('Title','Trial login');await T.set('Username','made-up-user');await T.set('Website','https://example.com');await T.set('Tags','one, two')");
  const pwField = await js("const l=[...document.querySelectorAll('label')].filter(T.vis).map(l=>l.innerText.split('\\n')[0]);return l.join('|')");
  await js("await T.click('Generate')");
  await js("await T.click('Save')");
  const mine = await js("const l=await T.inv('list_items',{query:'Trial login',category:null,tag:null,favoritesOnly:false});return l[0]");
  check("own login saved with two tags", !!mine && mine.tags?.length === 2, JSON.stringify(mine?.tags) + " fields " + pwField);
  const pw1 = await js(`return T.inv('reveal_secret',{id:'${mine.id}',field:'password'})`);
  check("generated password stored", pw1.length >= 12, pw1.length + " characters");
  await js("await T.click('Edit');await T.set('Title','Trial login 2');await T.click('Save')"); await shot("3-vault");
  check("editing the title keeps the password", (await js(`return T.inv('reveal_secret',{id:'${mine.id}',field:'password'})`)) === pw1);
  check("new title is shown", await js("return T.has('Trial login 2')"));
  // Clipboard, with the shortest allowed clear time
  await js("const s=await T.inv('get_settings');s.clipboard_clear_seconds=15;await T.inv('update_settings',{settings:s})");
  await js(`await T.inv('copy_secret_to_clipboard',{itemId:'${mine.id}',field:'password'})`);
  const t0 = Date.now(); const onClip = clip(); check("copy puts the password on the clipboard", onClip === pw1, `read ${Date.now() - t0} ms later`);
  // Backup, delete with the real message box, restore
  const backup = await js("return T.inv('create_backup',{destination:null})");
  check("backup made and checked", !!backup.path, path.basename(backup.path));
  await js("await T.click('Delete');T.btn('Cancel').click();await new Promise(r=>setTimeout(r,500))");
  check("Cancel on Delete keeps the item", (await js("return (await T.inv('list_items',{query:'Trial login 2',category:null,tag:null,favoritesOnly:false})).length")) === 1);
  await js("await T.click('Delete')"); await shot("6-ask"); await js("await T.click('Move to Trash');await new Promise(r=>setTimeout(r,700))");
  check("confirming Delete moves it to Trash", (await js("return (await T.inv('list_items',{query:'Trial login 2',category:null,tag:null,favoritesOnly:false})).length")) === 0);
  // The long card form must not push the menu out of the window
  await js("await T.click('Payment Cards');await T.click('Add new card')"); await shot("8-card"); check("the card button opens the card form", await js("return !!T.field('Cardholder')"));
  const inside = "const inside=t=>{const b=T.btn(t);const r=b?.getBoundingClientRect();return !!r&&r.top>=0&&r.bottom<=innerHeight&&r.right<=innerWidth};";
  check("menu, Save and Cancel stay visible on a long form", await js(inside + "return ['Lock','Settings / Backup','Trash','Save','Cancel'].every(inside)"));
  await js("await T.set('Title','Half typed');await T.click('Favorites')");
  check("leaving a half-typed form asks first", await js("return T.has('Leave this item without saving?')")); await js("await T.click('Leave')");
  check("then it leaves", await js("return !T.btn('Save')&&T.text().includes('Favorites')"));
  await js("await T.click('Settings / Backup');await T.click('Logins');await T.click('Add new login')"); check("a login can be added after Settings", await js("return !!T.btn('Save')"));
  await js("await T.click('Generate');await T.click('Favorites')"); check("a generated password also counts as unsaved work", await js("return T.has('Leave this item without saving?')")); await js("await T.click('Leave')");
  // Own file chooser, ending in a real second backup
  const second2 = path.join(SHOTS, "..", "second-backup"); fs.mkdirSync(path.join(second2, "inner"), { recursive: true });
  await js("await T.click('Settings / Backup');await T.click('Update secondary backup');await new Promise(r=>setTimeout(r,900))"); await shot("9-folder");
  check("second backup opens Ahiram's own folder chooser", await js("return T.has('Choose a folder for the second backup')&&!!T.btn('Downloads')"));
  await js("await T.click('Cancel')");
  await js(`const s=await T.inv('get_settings');s.backup_secondary_dir=${safe(second2)};await T.inv('update_settings',{settings:s});await T.click('Trash');await T.click('Settings / Backup');await T.click('Update secondary backup');await new Promise(r=>setTimeout(r,2500))`);
  check("second backup is written", fs.readdirSync(second2).some((f) => f.endsWith(".db")), fs.readdirSync(second2).join(", "));
  check("the list shows folders only for a folder chooser", (await js(`return (await T.inv('list_folder',{path:${safe(second2)},extensions:[]})).entries.map(e=>e.name).join()`)) === "inner");
  await js("await T.click('Password Generator');await new Promise(r=>setTimeout(r,400))"); await shot("10-generator"); await js("await T.click('Close');await T.click('Import')"); await shot("11-import"); await js("await T.click('Cancel');await T.click('All Items')");
  // The clipboard timer started a while ago
  await sleep(Math.max(0, t0 + 16000 - Date.now()));
  check("clipboard is cleared after the time set", clip() !== pw1);
  // The trial login is in the Trash by now, so copy another one
  await js("const l=await T.inv('list_items',{query:null,category:'login',tag:null,favoritesOnly:false});await T.inv('copy_secret_to_clipboard',{itemId:l[0].id,field:'password'})");
  const held = clip(); check("another password is on the clipboard", held.length > 0 && held !== pw1);
  // X locks. Opening again must not jump to Quick Search.
  await js("document.querySelector('[aria-label=\"Lock and close\"]').click();await new Promise(r=>setTimeout(r,1500))");
  check("X hides the window", !visible()); check("X locks the vault", await js("return (await T.inv('vault_status')).locked"));
  const again = spawn(EXE, [], { env: { ...process.env, AHIRAM_DATA_DIR: DIR }, stdio: "ignore" }); await new Promise((r) => again.on("exit", r)); await sleep(800);
  let shown = false; for (let i = 0; i < 8 && !shown; i++) { shown = visible(); if (!shown) await sleep(500); }
  check("opening it again brings the window back", shown); check("it shows the unlock page, not Quick Search", await js("return (await T.has('Unlock vault'))&&!document.querySelector('.qs-panel')")); await shot("13-reopened");
  await js("await T.set('Master Password','half typed');document.querySelector('[aria-label=\"Lock and close\"]').click();await new Promise(r=>setTimeout(r,1200))");
  check("a half-typed Master Password is cleared by X", (await js("return T.field('Master Password').value")) === "");
  await js(`await T.set('Master Password','${PW}');await T.click('Unlock');await T.has('All Items',15000);await new Promise(r=>setTimeout(r,500))`);
  check("still no Quick Search after unlocking", await js("return !document.querySelector('.qs-panel')"));
  // Lock
  await js("await T.click('Lock')"); check("Lock shows the unlock page", await js("return T.has('Unlock vault')")); await shot("4-locked");
  check("clipboard is cleared by locking", clip() !== held);
  check("nothing readable while locked", /lock/i.test(await js("return T.err('list_items',{query:null,category:null,tag:null,favoritesOnly:false})")));
  await js("await T.set('Master Password','Wrong-Password-TRIAL');await T.click('Unlock')"); await sleep(2500);
  check("wrong Master Password refused", await js("return T.text().includes('Unlock vault')&&!!document.querySelector('.error')"), await js("return document.querySelector('.error')?.innerText"));
  await js(`await T.set('Master Password','${PW}');await T.click('Unlock')`); check("right Master Password unlocks", await js("return T.has('All Items',15000)"));
  // Windows Hello, with a pretend answer because a build machine has no face
  await js("await T.click('Settings / Backup');await T.has('Turn on Windows Hello')"); await shot("14-hello");
  await js("await T.set('Master Password to turn on Windows Hello','Wrong-Password-TRIAL');await T.click('Turn on Windows Hello')");
  check("Hello needs the right Master Password", await js("return T.has('Wrong Master Password')"));
  await js(`await T.set('Master Password to turn on Windows Hello','${PW}');await T.click('Turn on Windows Hello')`);
  check("Hello can be turned on", await js("return T.has('Windows Hello is on for this vault',15000)"));
  await js("await T.click('Lock');await T.has('Unlock vault')"); await shot("15-hello-locked");
  await js("await T.click('Use face, fingerprint or PIN')"); check("Hello opens the vault", await js("return T.has('All Items',15000)"));
  // A USB stick opens it alone. A folder that comes and goes stands in for it.
  const keyFile = () => { const dir = path.join(STICK, "Ahiram key"); return fs.readdirSync(dir).map((f) => fs.readFileSync(path.join(dir, f), "utf8")).join(); };
  // Windows says no while Ahiram is just reading in there.
  const move = async (from, to) => { for (let i = 0; ; i++) { try { return fs.renameSync(from, to); } catch (err) { if (i > 40) throw err; await sleep(50); } } };
  fs.mkdirSync(STICK);
  await js("await T.click('Settings / Backup');await T.click('Trial stick')"); await shot("16-stick");
  await js(`await T.set('Master Password to turn on the stick','${PW}');await T.click('Turn on USB stick')`);
  check("a stick can be added", await js("return T.has('Your USB stick opens this vault',15000)"));
  fs.cpSync(STICK, COPY, { recursive: true }); const firstCode = keyFile();
  await move(STICK, STICK + "-out"); await sleep(1500);
  check("pulling it out does nothing when Hello opened the vault", await js("return !T.text().includes('Unlock vault')"));
  await js("await T.click('Lock');await T.has('Unlock vault');await T.click('Use USB stick')");
  check("without the stick nothing opens", await js("return (await T.has('Plug in your USB stick, or use'))&&T.text().includes('Unlock vault')")); await shot("17-stick-out");
  await sleep(1500); await move(STICK + "-out", STICK);
  check("plugging it in opens the vault, with no question", await js("return T.has('All Items',15000)"));
  for (let i = 0; i < 50 && keyFile() === firstCode; i++) await sleep(100);
  await sleep(500); check("the stick got a new code", keyFile() !== firstCode && fs.readdirSync(path.join(STICK, "Ahiram key")).length === 3);
  check("it stays open while the stick is in", await js("return !T.text().includes('Unlock vault')"));
  await move(STICK, STICK + "-out"); const pulled = Date.now();
  check("pulling the stick out locks at once", await js("return T.has('Unlock vault',3000)"), `${Date.now() - pulled} ms`);
  check("nothing readable after that", /lock/i.test(await js("return T.err('list_items',{query:null,category:null,tag:null,favoritesOnly:false})")));
  await sleep(1500); await move(COPY, STICK);
  check("an old copy of the stick is refused, and says so", await js("return T.has('Someone may have used a copy',15000)")); await shot("18-stick-copy");
  await move(STICK, COPY); await sleep(1500); await move(STICK + "-out", STICK);
  check("the real stick still opens it", await js("return T.has('All Items',15000)"));
  await js("await T.click('Lock');await T.has('Unlock vault')"); await sleep(2500);
  check("after Lock it stays locked with the stick still in", await js("return T.text().includes('Unlock vault')"));
  await js("await T.click('Use USB stick')"); check("the button opens it with the stick already in", await js("return T.has('All Items',15000)"));
  // Pressing the button before Ahiram noticed the plug-in must not make a later lock open again.
  await move(STICK, STICK + "-out"); await js("await T.has('Unlock vault',3000)"); await sleep(1500); await move(STICK + "-out", STICK);
  await js("document.querySelectorAll('button').forEach(b=>b.textContent.trim()==='Use USB stick'&&b.click());await T.has('All Items',15000);await new Promise(r=>setTimeout(r,1500));await T.click('Lock');await T.has('Unlock vault')"); await sleep(2500);
  check("it also stays locked when the button was faster", await js("return T.text().includes('Unlock vault')"));
  await js("await T.click('Use USB stick');await T.has('All Items',15000)");
  // Restore the backup
  await js(`await T.inv('restore_from_backup',{path:${safe(backup.path)},masterPassword:'${PW}',secretKey:'${key}'})`);
  check("restore brings the deleted item back", (await js("return (await T.inv('list_items',{query:'Trial login 2',category:null,tag:null,favoritesOnly:false})).length")) === 1);
  check("a restore turns Hello and the stick off", await js("const s=await T.inv('vault_status');return !s.hello_enabled&&!s.stick_enabled"));
  // Password change with a new vault key, then a sudden stop
  await js(`await T.inv('change_master_password',{currentPassword:'${PW}',newPassword:'${PW2}',secretKey:null,rotateVaultKey:true})`);
  check("item survives the key change", (await js(`return T.inv('reveal_secret',{id:'${mine.id}',field:'password'})`)) === pw1);
  // Second copy of the app
  const second = spawn(EXE, [], { env: { ...process.env, AHIRAM_DATA_DIR: DIR }, stdio: "ignore" });
  const code = await Promise.race([new Promise((r) => second.on("exit", (c) => r("exited " + c))), sleep(15000).then(() => "still running")]);
  if (code === "still running") second.kill(); check("a second copy closes itself", code.startsWith("exited"), code);
  await kill(); await start();
  check("after a sudden stop it starts locked", await js("return T.has('Unlock vault')"), JSON.stringify(await js("const s=await T.inv('vault_status');return s.restore_recovery_notice")));
  check("old Master Password no longer works", (await js(`return T.err('unlock_vault',{masterPassword:'${PW}',secretKey:null})`)) !== "");
  await js(`await T.set('Master Password','${PW2}');await T.click('Unlock')`); check("new Master Password unlocks", await js("return T.has('All Items',15000)"));
  check("item still there with its password", (await js(`return T.inv('reveal_secret',{id:'${mine.id}',field:'password'})`)) === pw1);
  for (const [i, name] of ["Security", "Watchtower", "Trash", "Settings"].entries()) { const ok = await js(`const b=[...document.querySelectorAll('.nav-btn')].find(b=>b.textContent.includes('${name}'));if(!b)return null;b.click();await new Promise(r=>setTimeout(r,900));return true`); if (ok) await shot(`5-${name}`); }
  await js("await T.click('All Items');document.querySelector('[aria-label^=\"Use the\"]').click();await new Promise(r=>setTimeout(r,400))"); await shot("12-dark");
  console.log("nav:", await js("return [...document.querySelectorAll('.nav-btn')].map(b=>b.textContent.trim()).join(', ')"));
  const raw = Buffer.concat(fs.readdirSync(DIR, { recursive: true }).map((f) => path.join(DIR, f)).filter((f) => fs.statSync(f).isFile()).map((f) => fs.readFileSync(f)));
  check("no readable password, key or title in the vault folder", ![pw1, PW, PW2, key, "Trial login", "made-up-user"].some((s) => raw.includes(s) || raw.includes(Buffer.from(s, "utf16le"))), fs.readdirSync(DIR).join(", "));
  check("no errors in the window", consoleErrors.length === 0, consoleErrors.slice(0, 4).join(" || "));
} catch (e) { bad++; console.log("STOPPED:", e.message || e); try { await shot("error"); console.log(await js("return T.text().slice(0,600)")); } catch {} }
finally { try { await kill(); } catch {} console.log(bad ? `${bad} problem(s)` : "ALL PASSED"); process.exit(bad ? 1 : 0); }
