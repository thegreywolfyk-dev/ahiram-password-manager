// Passes requests between web pages, the popup and the Ahiram app on this PC. Nothing goes to the internet.
const HOST = "com.strongbox.app";
const MINUTE = 60 * 1000;
const PENDING_MS = 10 * MINUTE;

// Pages and content scripts can't read the pairing key.
chrome.storage.local.setAccessLevel({ accessLevel: "TRUSTED_CONTEXTS" });

let port = null;
let sent = 0;
let idle;
const waiting = new Map();
let card = null; // the card a person just picked, for at most 3 seconds

function connect() {
  if (port) return port;
  port = chrome.runtime.connectNative(HOST);
  port.onMessage.addListener((reply) => {
    waiting.get(reply.id)?.(reply);
    waiting.delete(reply.id);
  });
  port.onDisconnect.addListener(() => {
    void chrome.runtime.lastError;
    port = null;
    for (const done of waiting.values()) done({ error: "not_installed" });
    waiting.clear();
  });
  return port;
}

async function ask(message) {
  const { token = "" } = await chrome.storage.local.get("token");
  const id = ++sent;
  clearTimeout(idle);
  idle = setTimeout(() => {
    port?.disconnect();
    port = null;
    // Closing it ourselves gives no notice, so answer whoever is still waiting.
    for (const done of waiting.values()) done({ error: "not_running" });
    waiting.clear();
  }, 25000);
  return new Promise((done) => {
    waiting.set(id, done);
    connect().postMessage({ ...message, id, token });
  });
}

// What was typed is kept in memory only, and only until it is saved, refused or too old.
const pendingKey = (tab) => `pending-${tab}`;
const stepKey = (tab) => `step-${tab}`;
async function fresh(key) {
  const value = (await chrome.storage.session.get(key))[key];
  // A password Ahiram made is kept much longer: without it the new account would be lost.
  if (value && Date.now() - value.at < (value.made ? 24 * 60 * MINUTE : PENDING_MS)) return value;
  if (value) await chrome.storage.session.remove(key);
  return null;
}
chrome.tabs.onRemoved.addListener((tab) => chrome.storage.session.remove([pendingKey(tab), stepKey(tab), `card-${tab}`]));

async function fromPage(message, tab, url, frame, front) {
  // A page can hold frames of other companies, such as the card boxes of a payment service.
  // Those may only ask for a card. Logins are for the page itself.
  const cardKey = `card-${tab}`;
  if (message.cmd === "job") {
    // Tells Ahiram which page is in front, in case the assistant asked for it. The person decides.
    // Only the tab in front counts. It still is that while the screen is locked or another window covers it.
    if (!front) return { idle: true };
    const kind = ["card", "signup"].includes(message.kind) ? message.kind : "login";
    if (frame !== 0 && kind !== "card") return { error: "Unknown request" };
    return ask({ cmd: "job", kind, tab, url: frame === 0 ? url : String(message.top), host: new URL(url).hostname, path: String(message.path), password: Boolean(message.password) });
  }
  if (message.cmd === "cards") {
    const reply = await ask({ cmd: "cards" });
    if (reply.error === "not_paired" || reply.error === "not_installed" || reply.items?.length === 0) return {};
    await chrome.storage.session.set({ [cardKey]: { url, at: Date.now() } });
    await chrome.tabs.sendMessage(tab, { cmd: "show_cards", items: reply.items, error: reply.error, from: url, host: new URL(url).hostname, framed: frame !== 0 }, { frameId: 0 });
    return {};
  }
  if (message.cmd === "font") {
    const bytes = new Uint8Array(await (await fetch(chrome.runtime.getURL("inter.woff2"))).arrayBuffer());
    return { font: btoa(Array.from(bytes, (b) => String.fromCharCode(b)).join("")) };
  }
  if (message.cmd === "take_card") {
    // Only the company whose box was clicked gets the card, and only right after the person picked it.
    if (!card || card.tab !== tab || card.url !== url || Date.now() - card.at > 3000) return {};
    return card.details;
  }
  if (frame !== 0) return { error: "Unknown request" };
  switch (message.cmd) {
    case "list": return ask({ cmd: "list", url });
    case "fill": return ask({ cmd: "fill", url, item: String(message.item) });
    case "generate": return ask({ cmd: "generate" });
    case "fill_card": {
      const wanted = await fresh(cardKey);
      // The card goes to the box the person saw named in the menu, never to one that asked in between.
      if (!wanted || wanted.url !== message.from) return { error: "Click the card box again." };
      const details = await ask({ cmd: "fill_card", url, item: String(message.item) });
      if (details.error) return details;
      const mine = card = { tab, url: wanted.url, at: Date.now(), details };
      setTimeout(() => { if (card === mine) card = null; }, 3000);
      await chrome.tabs.sendMessage(tab, { cmd: "card_ready" }).catch(() => {});
      return {};
    }
    case "show": return ask({ cmd: "show" });
    case "step":
      await chrome.storage.session.set({ [stepKey(tab)]: { url, username: String(message.username), at: Date.now() } });
      return {};
    case "typed": {
      const step = await fresh(stepKey(tab));
      const username = String(message.username || (step?.url === url ? step.username : ""));
      await chrome.storage.session.set({ [pendingKey(tab)]: { url, username, password: String(message.password), made: Boolean(message.made), at: Date.now() } });
      return {};
    }
    case "shown": {
      const typed = await fresh(pendingKey(tab));
      if (typed) await chrome.storage.session.set({ [pendingKey(tab)]: { ...typed, shown: true } });
      return {};
    }
    case "pending": {
      const typed = await fresh(pendingKey(tab));
      // An accepted login moves on within seconds. Later than that it was probably refused, so don't offer to save it.
      if (!typed || (!typed.made && !typed.shown && Date.now() - typed.at > MINUTE / 2)) {
        await chrome.storage.session.remove(pendingKey(tab));
        return { kind: "none" };
      }
      const reply = await ask({ cmd: "check", url: typed.url, username: typed.username, password: typed.password });
      if (reply.kind === "same" || ["not_paired", "not_installed"].includes(reply.error)) await chrome.storage.session.remove(pendingKey(tab));
      return { ...reply, username: typed.username, host: new URL(typed.url).hostname, sameSite: typed.url === url, made: typed.made };
    }
    case "save": {
      const typed = await fresh(pendingKey(tab));
      if (!typed) return { error: "Nothing to save any more." };
      const reply = await ask({ cmd: "save", url: typed.url, username: typed.username, password: typed.password, item: String(message.item || "") });
      if (!reply.error) await chrome.storage.session.remove([pendingKey(tab), stepKey(tab)]);
      return reply;
    }
    case "dismiss":
      await chrome.storage.session.remove([pendingKey(tab), stepKey(tab)]);
      return {};
  }
  return { error: "Unknown request" };
}

async function fromPopup(message) {
  switch (message.cmd) {
    case "status": return ask({ cmd: "status" });
    case "show": return ask({ cmd: "show" });
    case "pair": {
      const reply = await ask({ cmd: "pair", code: String(message.code) });
      if (reply.token) await chrome.storage.local.set({ token: reply.token });
      return { error: reply.error };
    }
    case "forget":
      await chrome.storage.local.remove("token");
      return {};
  }
  return { error: "Unknown request" };
}

chrome.runtime.onMessage.addListener((message, sender, reply) => {
  if (sender.id !== chrome.runtime.id) return false;
  const popup = sender.url === chrome.runtime.getURL("popup.html");
  // The address comes from Chrome, never from the page, so a page can't pretend to be another site.
  if (!popup && !sender.tab) return false;
  // A page that a site shows in a sandbox has the site's address but isn't trusted by it, so it gets nothing.
  const origin = new URL(sender.url).origin;
  if (!popup && sender.origin !== origin) { reply({ error: "Unknown request" }); return false; }
  const work = popup ? fromPopup(message) : fromPage(message, sender.tab.id, origin, sender.frameId, sender.tab.active);
  work.then(reply, (e) => reply({ error: String(e?.message || e) }));
  return true;
});
