// Shows the Ahiram menu on sign-in boxes. It fills nothing until you click, and it never sees a password you didn't pick.
(() => {
  if (self.origin === "null") return; // shown in a sandbox: the site itself doesn't trust this page
  const send = (message) => chrome.runtime.sendMessage(message).catch(() => ({ error: "Reload this page to use Ahiram." }));
  const wait = (ms) => new Promise((done) => setTimeout(done, ms));

  // ---- Finding the boxes ----
  let held = null; // the box being clicked, see quiet() below
  const visible = (el) => el.isConnected && !el.disabled && (!el.readOnly || el === held) && el.checkVisibility({ visibilityProperty: true, opacityProperty: true }) && el.getBoundingClientRect().width > 20;
  const words = (el) => `${el.name} ${el.id} ${el.placeholder} ${el.getAttribute("aria-label") || ""}`.toLowerCase();
  const auto = (el) => (el.getAttribute("autocomplete") || "").toLowerCase();
  const CARD = [
    ["number", /cc-number/, /card.?(number|no\b|num)|cc.?num|pan\b/],
    ["month", /cc-exp-month/, /exp\w*.?(month|mm\b)|card.?month/],
    ["year", /cc-exp-year/, /exp\w*.?(year|yy)|card.?year/],
    ["expiry", /cc-exp$/, /exp(iry|iration|.?date|\b)|valid.?(thru|until)|mm ?\/ ?yy/],
    ["code", /cc-csc/, /cv[cv]|csc|security.?code|card.?code/],
    ["name", /cc-name/, /name.?on.?card|card.?holder|cc.?name/],
  ];
  const cardPart = (el) => (el instanceof HTMLInputElement && ["text", "tel", "number", "password"].includes(el.type)) || el instanceof HTMLSelectElement
    ? (CARD.find(([, tag]) => tag.test(auto(el))) || CARD.find(([, , pattern]) => pattern.test(words(el))))?.[0] : undefined;
  const isPassword = (el) => el instanceof HTMLInputElement && el.type === "password" && !/one-time|cc-/.test(auto(el)) && !cardPart(el);
  const isUsername = (el) => el instanceof HTMLInputElement && ["text", "email", "tel"].includes(el.type)
    && !/one-time|cc-/.test(auto(el)) && !cardPart(el) && !/search|coupon|captcha|otp|code/.test(words(el))
    && (el.type === "email" || /username|email/.test(auto(el)) || /user|login|e-?mail|identifier|account/.test(words(el)));
  const scopeOf = (el) => el.form || el.getRootNode();
  const inputs = (scope) => [...scope.querySelectorAll("input")].filter(visible);

  /** Splits the password boxes of a form into the current one and the new ones. */
  function passwords(scope) {
    const all = inputs(scope).filter(isPassword);
    const says = (el, tag, pattern) => auto(el).includes(tag) || pattern.test(words(el));
    const current = all.find((el) => says(el, "current-password", /current|old|existing/));
    const rest = all.filter((el) => el !== current);
    if (current) return { current, fresh: rest };
    if (all.length >= 3) return { current: all[0], fresh: all.slice(1) };
    if (all.length === 2 || (all[0] && says(all[0], "new-password", /new[-_ ]?pass|create/))) return { current: null, fresh: all };
    return { current: all[0] || null, fresh: [] };
  }
  function usernameIn(scope) {
    const all = inputs(scope);
    const before = all.slice(0, Math.max(0, all.findIndex(isPassword)));
    return all.find((el) => isUsername(el) && /username|email/.test(auto(el))) || before.filter(isUsername).pop()
      || before.filter((el) => ["text", "email", "tel"].includes(el.type)).pop() || all.find(isUsername) || null;
  }
  /** True when the form around a box would send it over the internet without encryption. */
  function sentOpenly(el) {
    const form = el.form;
    if (!form) return false;
    const places = [form, ...form.querySelectorAll("button, input[type=submit]")].map((e) => e.getAttribute(e === form ? "action" : "formaction"));
    return places.some((place) => {
      if (!place) return false;
      try { const to = new URL(place, document.baseURI); return to.protocol === "http:" && !["localhost", "127.0.0.1"].includes(to.hostname); } catch { return false; }
    });
  }
  const OPENLY = "Nothing was filled, because this page would send it without encryption.";

  let filling = false; // so that filling a box doesn't open the menu again
  function type(el, value, focus = true) {
    filling = true;
    // Frameworks watch the real setter and these events, so a plain "el.value =" would be forgotten.
    if (focus) el.focus();
    Object.getOwnPropertyDescriptor(Object.getPrototypeOf(el), "value").set.call(el, value);
    el.dispatchEvent(new InputEvent("input", { bubbles: true, composed: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
    filling = false;
  }

  // ---- Cards ----
  /** Boxes outside the page or too small to see are a trick to get more than the person meant to give. */
  const onPage = (el) => { const at = el.getBoundingClientRect(); return at.height > 5 && at.right + scrollX > 0 && at.bottom + scrollY > 0; };
  /** Puts a card in the visible card boxes of this frame. */
  function fillCard(card, forAssistant) {
    const [month = "", year = ""] = (card.expiry || "").match(/\d+/g) || [];
    const mm = month.padStart(2, "0"), yy = year.slice(-2), yyyy = `20${yy}`;
    for (const el of [...document.querySelectorAll("input, select")].filter((el) => visible(el) && onPage(el) && !sentOpenly(el))) {
      const long = /y{4}/i.test(words(el)) || el.maxLength === 4 || el.maxLength === 7;
      const values = { number: [card.number.replace(/\D/g, "")], name: [card.name], code: [card.code], month: [mm, String(Number(mm))], year: long ? [yyyy, yy] : [yy, yyyy], expiry: [`${mm}/${long ? yyyy : yy}`] }[cardPart(el)];
      if (!values?.[0] || (!yy && /month|year|expiry/.test(cardPart(el)))) continue;
      if (el instanceof HTMLSelectElement) {
        const option = [...el.options].find((o) => values.includes(o.value) || values.includes(o.text.trim()));
        if (option) type(el, option.value);
      } else {
        // Dots on the screen, so an assistant that looks at pictures of the page doesn't see the card.
        if (forAssistant && ["number", "code"].includes(cardPart(el))) el.style.setProperty("-webkit-text-security", "disc", "important");
        type(el, values[0]);
      }
    }
  }
  const hasCard = () => [...document.querySelectorAll("input, select")].some((el) => cardPart(el) && visible(el));
  chrome.runtime.onMessage.addListener((message, sender) => {
    if (sender.id !== chrome.runtime.id || sender.tab) return;
    if (message.cmd === "card_ready" && hasCard()) send({ cmd: "take_card" }).then((card) => { if (card.number) fillCard(card); });
    if (message.cmd === "show_cards" && window === top) showCards(message);
  });
  document.addEventListener("focusin", (event) => {
    const field = event.composedPath()[0];
    // Only after a real click or key press in this very frame, so an advert can't call up the cards by itself.
    if (!filling && cardPart(field) && visible(field) && navigator.userActivation.isActive) send({ cmd: "cards" });
  }, true);
  // ---- Requests from the assistant that the person allowed in the Ahiram window ----
  const pageWords = () => `${location.hostname} ${location.pathname} ${document.title}`;
  const signInPage = () => /(^|[^a-z])(log.?in|sign.?in|sso|auth|identifier)([^a-z]|$)/i.test(pageWords());
  /** A lone password box can also be for signing up, or for confirming a deletion. */
  const forSigningIn = (el) => signInPage() || !/sign.?up|regist|join|creat|delet|remov|confirm|chang|reset/i.test(`${pageWords()} ${(el.form?.innerText || "").slice(0, 600)}`);
  /** Presses the sign-in button that goes with a box, once the page has made it ready. When in doubt it presses nothing. */
  async function sendForm(el) {
    const label = (b) => (b.innerText || b.value || b.getAttribute("aria-label") || "").trim();
    const right = (b) => /^((sign|log).?in(?!.*\bwith\b).*|next|continue|submit)$/i.test(label(b));
    const ready = (b) => b.checkVisibility({ visibilityProperty: true, opacityProperty: true });
    for (let i = 0; i < 15; i++) {
      let button;
      // The nearest one around the box, so a "Sign in" at the top of the page isn't taken.
      for (let place = el.parentElement; place && !button; place = place === el.form ? null : place.parentElement) {
        const near = [...place.querySelectorAll("button, input[type=submit], [role=button]")].filter(ready);
        button = near.find(right);
        // Another language: only when the form has a single button that says it sends the form.
        const sends = near.filter((b) => b.getAttribute("type") === "submit");
        if (!button && place === el.form && sends.length === 1) button = sends[0];
      }
      if (!button) return;
      if (!button.disabled && button.getAttribute("aria-disabled") !== "true") { button.click(); return; }
      await wait(200);
    }
  }
  /** The empty password boxes of a sign-up form. Not those for signing in, or for changing or resetting a password. */
  function newBoxes(boxes) {
    const signUp = /sign.?up|regist|join|creat/i, other = /reset|forgot|chang|delet|remov|current pass|old pass/i;
    if (other.test(pageWords())) return [];
    for (const el of boxes.filter(isPassword)) {
      const { current, fresh } = passwords(scopeOf(el));
      if (other.test((el.form?.innerText || "").slice(0, 600))) continue;
      if (fresh.length && !current) return fresh;
      // One plain password box: only when a button of this very form says it makes an account.
      const buttons = [...(el.form?.querySelectorAll("button, input[type=submit]") || [])].map((b) => b.innerText || b.value || "");
      if (current && !signInPage() && buttons.some((b) => signUp.test(b)) && !buttons.some((b) => /(log|sign).?in/i.test(b))) return [current];
    }
    return [];
  }
  /** A password filled for the assistant stays dots, also when "Show password" is pressed: the assistant may have pressed it. */
  function keepHidden(el) {
    let turns = 0;
    const watch = new MutationObserver(() => {
      if (el.type === "password") return;
      if (++turns > 5) { watch.disconnect(); type(el, "", false); return; } // the page insists, so take it away
      el.type = "password";
    });
    watch.observe(el, { attributes: true, attributeFilter: ["type"] });
  }
  /** A sign-in that still isn't through after a minute doesn't leave its password in the page. */
  const forgetLater = (el, value) => setTimeout(() => { if (visible(el) && el.value === value) type(el, "", false); }, 60000);
  const next = {};
  let busy = false;
  async function work(kind, boxes, password, username) {
    if (Date.now() < (next[kind] || 0)) return;
    if ([password, ...boxes].some((el) => el && sentOpenly(el))) return;
    const reply = await send({ cmd: "job", kind, password: Boolean(password), path: window === top ? location.pathname : "", top: location.ancestorOrigins[location.ancestorOrigins.length - 1] || "" });
    // Locked, closed or turned off: ask less often. A filled card isn't filled twice.
    next[kind] = Date.now() + (reply.off || reply.error || reply.card || reply.signup ? 15000 : reply.idle ? 5000 : 1500);
    if (reply.login) {
      if (username && reply.login.username) type(username, reply.login.username);
      if (password && reply.login.password) { keepHidden(password); type(password, reply.login.password); forgetLater(password, reply.login.password); }
      await sendForm(password || username);
    }
    if (reply.signup) {
      if (username) type(username, reply.signup.username);
      for (const el of boxes) { keepHidden(el); type(el, reply.signup.password); } // not sent: the rest of the form is still empty
    }
    if (reply.card) fillCard(reply.card, true);
  }
  setInterval(async () => {
    if (busy) return;
    busy = true;
    try {
      if (window === top) {
        const boxes = inputs(document);
        const password = boxes.map((el) => isPassword(el) && passwords(scopeOf(el)).current).find((el) => el && forSigningIn(el));
        const username = password ? usernameIn(scopeOf(password)) : signInPage() && !boxes.some(isPassword) && boxes.find(isUsername);
        if (password || username) await work("login", [], password, username);
        const fresh = newBoxes(boxes);
        if (fresh.length) await work("signup", fresh, fresh[0], usernameIn(scopeOf(fresh[0])));
      }
      if (hasCard()) await work("card", []);
    } catch { /* an odd page: try again on the next round */ } finally { busy = false; filling = false; }
  }, 1500);

  // Frames of other companies inside a page stop here: they never see logins.
  if (window !== top) return;

  function showCards({ items, error, host, from, framed }) {
    closeMenu();
    menu = floating(() => { menu = null; });
    menu.head("", closeMenu);
    menu.add(menu.box, "div", framed ? `Card box by ${host}` : "Pay with a card", "title");
    menu.add(menu.box, "div", framed ? `Shown on ${location.hostname}. Go on only if you trust both.` : location.hostname, "note");
    if (error) menu.row(menu.box, "lock", "Open Ahiram", ERRORS[error] || error, openApp);
    else {
      const rows = menu.add(menu.box, "div", "", "rows");
      for (const item of items) menu.row(rows, "card", item.title, item.ends ? `\u2022\u2022\u2022\u2022 ${item.ends}` : "", async () => {
        const reply = await send({ cmd: "fill_card", item: item.id, from });
        if (reply.error) menu?.say(ERRORS[reply.error] || reply.error); else closeMenu();
      });
    }
    const field = document.activeElement;
    if (!framed && cardPart(field)) placeMenu(field); else menu.place(Math.max(8, innerWidth - 336), 16);
  }

  // ---- The menu itself ----
  // The same colours, sizes, icons and typeface as the Ahiram window. Nothing here uses the browser's own look.
  const STYLE = `
    .card { --panel: #fff; --text: #14211f; --muted: #536763; --line: #d3dedb; --strong: #8fa39e; --accent: #0b6e63; --accent-hover: #095a51; --on: #fff; --soft: #d9e8e4; --soft-hover: #c9ded9; --danger: #a93226; --ok: #1c7a45; --shadow: 0 16px 48px rgba(10, 40, 35, 0.22);
      box-sizing: border-box; width: 320px; padding: 8px; background: var(--panel); color: var(--text); border: 1px solid var(--line); border-radius: 16px; box-shadow: var(--shadow); font: 400 14px/20px "Ahiram Inter", sans-serif; text-align: left; letter-spacing: normal; -webkit-font-smoothing: antialiased; }
    @media (prefers-color-scheme: dark) { .card { --panel: #172120; --text: #e6efed; --muted: #9db1ad; --line: #283634; --strong: #5b716c; --accent: #4fc7b3; --accent-hover: #6cd6c4; --on: #06211d; --soft: #223431; --soft-hover: #2c423e; --danger: #f0897c; --ok: #6fce97; --shadow: 0 16px 48px rgba(0, 0, 0, 0.45); } }
    .box { display: grid; gap: 4px; }
    svg { display: block; flex: none; }
    .head { display: flex; align-items: center; gap: 8px; height: 32px; padding: 0 0 0 8px; font-size: 12px; font-weight: 600; }
    .head .site { margin-left: auto; padding-right: 8px; color: var(--muted); font-weight: 400; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .rows { display: grid; gap: 4px; max-height: 220px; overflow: auto; }
    .rows::-webkit-scrollbar { width: 12px; } .rows::-webkit-scrollbar-thumb { background: var(--strong); border: 4px solid transparent; border-radius: 999px; background-clip: content-box; }
    button { all: unset; box-sizing: border-box; cursor: pointer; }
    button:focus-visible { outline: 2px solid var(--accent); outline-offset: -2px; }
    .row { display: grid; grid-template-columns: 36px minmax(0, 1fr); align-items: center; gap: 12px; min-height: 52px; padding: 8px; border-radius: 10px; }
    .row:hover { background: color-mix(in srgb, var(--soft) 60%, transparent); }
    .tile { display: grid; place-items: center; width: 36px; height: 36px; border-radius: 10px; background: var(--soft); color: var(--accent); font-size: 16px; font-weight: 650; }
    .row:hover .tile { background: var(--accent); color: var(--on); }
    .words { display: grid; min-width: 0; } .words > * { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .words b { font-weight: 600; } .words span { color: var(--muted); font-size: 12px; line-height: 16px; }
    .link { display: flex; align-items: center; gap: 12px; height: 40px; margin-top: 4px; padding: 0 8px 0 18px; border-radius: 10px; color: var(--muted); font-size: 12px; font-weight: 550; } .link:hover { background: color-mix(in srgb, var(--soft) 60%, transparent); color: var(--text); }
    .link svg { margin-right: 8px; }
    .title { margin: 4px 8px 0; font-size: 16px; line-height: 24px; font-weight: 650; overflow-wrap: anywhere; }
    .note { margin: 0 8px 8px; color: var(--muted); font-size: 12px; line-height: 16px; overflow-wrap: anywhere; }
    .field { display: grid; gap: 2px; margin: 0 8px 4px; padding: 8px 12px; border: 1px solid var(--line); border-radius: 10px; min-width: 0; }
    .field span { color: var(--muted); font-size: 12px; line-height: 16px; } .field b { font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .actions { display: flex; justify-content: flex-end; gap: 8px; padding: 8px; }
    .main, .quiet { height: 40px; padding: 0 16px; display: grid; place-items: center; border-radius: 10px; font-weight: 600; white-space: nowrap; }
    .main { background: var(--accent); color: var(--on); } .main:hover { background: var(--accent-hover); } .quiet { background: var(--soft); } .quiet:hover { background: var(--soft-hover); }
    .main:focus-visible, .quiet:focus-visible { outline-offset: 2px; }
    .shut { display: grid; place-items: center; width: 32px; height: 32px; margin-left: auto; border-radius: 10px; color: var(--muted); } .shut:hover { background: var(--soft); color: var(--text); }
    .error { margin: 4px 8px 8px; color: var(--danger); font-size: 12px; line-height: 16px; }`;

  // The app's own drawings, as [shape, attributes].
  const p = (d) => ["path", { d }], ring = (cx, cy, radius) => ["circle", { cx, cy, r: radius }];
  const ICONS = {
    spark: [p("M12 4l1.7 5.3L19 11l-5.3 1.7L12 18l-1.7-5.3L5 11l5.3-1.7zM18.5 16.5v4M16.5 18.5h4")],
    lock: [["rect", { x: 5.5, y: 11, width: 13, height: 9, rx: 2 }], p("M8.2 11V8.4a3.8 3.8 0 0 1 7.6 0V11")],
    card: [["rect", { x: 3.5, y: 6, width: 17, height: 12, rx: 2.2 }], p("M3.5 10h17"), p("M7 14.5h4")],
    vault: [["rect", { x: 4, y: 5, width: 16, height: 14, rx: 2.4 }], ring(12, 12, 3.1), p("M12 12h2.4")],
    plus: [p("M12 5v14M5 12h14")], check: [p("m5.5 12.5 4 4 9-9")], close: [p("m7 7 10 10M17 7 7 17")],
  };
  function draw(shapes, attributes) {
    const make = (tag, all) => { const el = document.createElementNS("http://www.w3.org/2000/svg", tag); for (const [k, v] of Object.entries(all)) el.setAttribute(k, v); return el; };
    const svg = make("svg", { "aria-hidden": "true", ...attributes });
    for (const [tag, all] of shapes) svg.append(make(tag, all));
    return svg;
  }
  const icon = (name, size = 18) => draw(ICONS[name], { width: size, height: size, viewBox: "0 0 24 24", fill: "none", stroke: "currentColor", "stroke-width": 1.8, "stroke-linecap": "round", "stroke-linejoin": "round" });
  const logo = () => draw([["rect", { width: 64, height: 64, rx: 16, fill: "#0f8274" }], ["circle", { cx: 32, cy: 32, r: 19, fill: "none", stroke: "#fff", "stroke-width": 5 }],
    ["path", { d: "M32 8v6M32 50v6M8 32h6M50 32h6", stroke: "#fff", "stroke-width": 5, "stroke-linecap": "round" }], ["path", { d: "M32 23a6 6 0 0 0-3 11.2L27.5 41h9L35 34.2A6 6 0 0 0 32 23z", fill: "#fff" }]], { width: 20, height: 20, viewBox: "0 0 64 64" });

  /** Ahiram's typeface, loaded the first time something is shown. */
  let typeface;
  const loadTypeface = () => typeface ||= send({ cmd: "font" }).then(async ({ font }) => {
    if (font) document.fonts.add(await new FontFace("Ahiram Inter", Uint8Array.from(atob(font), (c) => c.charCodeAt(0)), { weight: "100 900" }).load());
  }).catch(() => {});

  /** One floating box. Clicks count only when a person made them and the browser confirms nothing hides or covers the box. */
  function floating(onClose) {
    const host = document.createElement("div");
    host.popover = "manual";
    for (const [key, value] of Object.entries({ all: "initial", position: "fixed", inset: "auto", margin: "0", padding: "0", border: "0", background: "transparent", overflow: "visible" })) host.style.setProperty(key, value, "important");
    const root = host.attachShadow({ mode: "closed" });
    const style = document.createElement("style");
    style.textContent = STYLE;
    const card = document.createElement("div");
    card.className = "card";
    card.setAttribute("role", "dialog");
    card.setAttribute("aria-label", "Ahiram");
    // The covering check below calls anything with round corners covered, so it watches this square inside.
    const box = document.createElement("div");
    box.className = "box";
    card.append(box);
    root.append(style, card);
    document.documentElement.append(host);
    host.showPopover();
    // A page could open this box, or move it, right under a finger that is already clicking. So a click counts only
    // after the box has stood still and in sight for a moment, and a click that comes too early starts that moment again.
    const STILL = 500;
    let clear = false, since = 0, place = "";
    const where = () => { const at = card.getBoundingClientRect(); return `${Math.round(at.left)} ${Math.round(at.top)}`; };
    const watch = new IntersectionObserver((seen) => {
      const now = seen[seen.length - 1].isVisible;
      if ((now && !clear) || where() !== place) { since = performance.now(); place = where(); }
      clear = now;
    }, { trackVisibility: true, delay: 100, threshold: [0, 0.5, 1] });
    watch.observe(box);
    // On a busy PC the first answer can come too early and then never change, so keep asking.
    const again = setInterval(() => { watch.unobserve(box); watch.observe(box); }, 300);
    loadTypeface();
    const guard = (act) => (event) => {
      if (!event.isTrusted) return;
      if (!clear) { self.say("Nothing was filled, because this page may be covering Ahiram. Wait a moment, then click again."); return; }
      if (where() !== place || performance.now() - since < STILL) {
        since = performance.now();
        self.say("Nothing was filled yet. Look at this box first, then click again.");
        return;
      }
      act();
    };
    const self = {
      host, box,
      add(parent, tag, text, className = "") {
        const el = document.createElement(tag);
        el.className = className;
        el.textContent = text;
        parent.append(el);
        return el;
      },
      head(site, shut) {
        const head = self.add(box, "div", "", "head");
        head.append(logo(), "Ahiram");
        if (!shut) { self.add(head, "span", site, "site"); return; }
        const el = self.add(head, "button", "", "shut");
        el.setAttribute("aria-label", "Close");
        el.append(icon("close"));
        el.addEventListener("click", (event) => { if (event.isTrusted) shut(); });
      },
      /** A row with a picture (an icon's name, or the first letter), a name and a line below it. */
      row(parent, picture, text, sub, act) {
        const el = self.add(parent, "button", "", "row");
        const drawn = Object.hasOwn(ICONS, picture);
        self.add(el, "span", drawn ? "" : picture.slice(0, 1).toUpperCase(), "tile").append(drawn ? icon(picture) : "");
        const lines = self.add(el, "span", "", "words");
        self.add(lines, "b", text);
        if (sub) self.add(lines, "span", sub);
        el.addEventListener("click", guard(act));
      },
      link(text, act) {
        const el = self.add(box, "button", "", "link");
        el.append(icon("vault", 16), text);
        el.addEventListener("click", (event) => { if (event.isTrusted) act(); });
      },
      action(parent, text, act, className) { self.add(parent, "button", text, className).addEventListener("click", guard(act)); },
      say(text) {
        const el = box.querySelector(".error") || self.add(box, "div", "", "error");
        el.setAttribute("role", "alert");
        el.textContent = text;
      },
      place(left, top) {
        host.style.setProperty("left", `${left}px`, "important");
        host.style.setProperty("top", `${top}px`, "important");
      },
      close() { clearInterval(again); watch.disconnect(); host.remove(); onClose?.(); },
    };
    return self;
  }

  const DOTS = "\u2022".repeat(10);
  const openApp = async () => { closeMenu(); await send({ cmd: "show" }); };
  const ERRORS = { locked: "Ahiram is locked.", not_running: "Ahiram isn't open." };

  // ---- Signing in ----
  let menu = null;
  let asked = 0;
  function closeMenu() { asked++; menu?.close(); }

  function placeMenu(field) {
    if (!menu) return;
    if (!visible(field)) { closeMenu(); return; }
    const at = field.getBoundingClientRect();
    const height = menu.box.offsetHeight + 18;
    const below = at.bottom + 4 + height <= innerHeight || at.top < height + 4;
    menu.place(Math.max(8, Math.min(at.left, innerWidth - 328)), below ? at.bottom + 4 : at.top - height - 4);
  }

  async function openMenu(field) {
    closeMenu();
    const turn = asked;
    const scope = scopeOf(field);
    const { fresh } = passwords(scope);
    const makingNew = fresh.includes(field);
    // Filling checks again, so an old list can't give away anything after Ahiram locks.
    const reply = known?.reply.items?.length && Date.now() - known.at < 120000 ? known.reply : await send({ cmd: "list" });
    if (turn !== asked || !visible(field)) return;
    // Not set up yet: stay out of the way. The toolbar button explains what to do.
    if (reply.error && !ERRORS[reply.error]) return;
    // A lone email box is often a newsletter, so say nothing there unless there is a login for this site.
    if (!isPassword(field) && !reply.items?.length && !(reply.error && inputs(scope).some(isPassword))) return;
    if (!reply.error && !reply.items.length && !makingNew) return;

    menu = floating(() => { menu = null; });
    menu.head(location.hostname);
    if (reply.error) menu.row(menu.box, "lock", "Open Ahiram", ERRORS[reply.error], openApp);
    else {
      if (makingNew) menu.row(menu.box, "spark", "Use a strong password", "Made and saved by Ahiram", () => useNew(fresh, scope));
      else {
        const rows = menu.add(menu.box, "div", "", "rows");
        for (const item of reply.items) menu.row(rows, item.username || item.title, item.username || item.title, item.username ? DOTS : "No username saved", () => fill(item, scope, field));
      }
      menu.link("Open Ahiram", openApp);
    }
    placeMenu(field);
  }

  async function fill(item, scope, field) {
    const { current } = passwords(scope);
    const target = current || (isPassword(field) ? field : null);
    const username = isUsername(field) ? field : usernameIn(scope);
    if (sentOpenly(target || field)) { menu?.say(OPENLY); return; }
    if (!target) {
      // First of two pages: only the username is needed here.
      closeMenu();
      if (item.username) { type(field, item.username); send({ cmd: "step", username: item.username }); }
      return;
    }
    const reply = await send({ cmd: "fill", item: item.id });
    if (reply.error) { menu?.say(ERRORS[reply.error] || reply.error); return; }
    closeMenu();
    if (username && reply.username) type(username, reply.username);
    type(target, reply.password);
  }

  async function useNew(fresh, scope) {
    const reply = await send({ cmd: "generate" });
    if (reply.error) { menu?.say(ERRORS[reply.error] || reply.error); return; }
    closeMenu();
    for (const el of fresh) type(el, reply.password);
    made = { scope, password: reply.password };
    // Offer to save at once. A made-up password that isn't kept would lock the person out.
    await send({ cmd: "typed", username: usernameIn(scope)?.value.trim() || "", password: reply.password, made: true });
    offerSave();
  }

  // The usernames for this site are asked before the click, so the menu opens at once even on a busy PC. Never passwords.
  let known = null;
  let checked = 0;
  async function prepare(every) {
    if (window !== top || document.hidden || Date.now() - checked < every) return;
    checked = Date.now();
    const reply = await send({ cmd: "list" });
    known = { reply, at: Date.now() };
  }
  /** Chrome opens its own password list on the same click, on top of this one. It leaves read-only boxes alone, so a box is
   *  read-only while the mouse button is down. Only when Ahiram has something to show here, or hasn't answered yet. */
  function quiet(field) {
    if (window !== top || held || field.readOnly || (known && !known.reply.items?.length && !ERRORS[known.reply.error])) return;
    held = field;
    field.readOnly = true;
    const free = () => { if (held === field) { field.readOnly = false; held = null; } };
    for (const name of ["pointerup", "pointercancel"]) addEventListener(name, () => setTimeout(free, 50), { capture: true, once: true });
    setTimeout(free, 1500);
  }
  const signInBox = (el) => isPassword(el) || isUsername(el);
  document.addEventListener("pointerover", (event) => { if (signInBox(event.composedPath()[0])) prepare(5000); }, { capture: true, passive: true });
  const early = () => { if (!document.hidden && inputs(document).some(signInBox)) prepare(20000); };
  early();
  setInterval(early, 1000);

  document.addEventListener("focusin", (event) => {
    const field = event.composedPath()[0];
    if (!filling && signInBox(field)) openMenu(field);
  }, true);
  // On a slow page the person may have clicked a box before this script was here.
  const active = document.activeElement;
  if (navigator.userActivation.hasBeenActive && signInBox(active)) openMenu(active);
  document.addEventListener("pointerdown", (event) => {
    const field = event.composedPath()[0];
    if (event.isTrusted && event.button === 0 && signInBox(field)) quiet(field);
    if (menu && field !== menu.host && !isPassword(field) && !isUsername(field) && !cardPart(field)) closeMenu();
    else if (!menu && field === document.activeElement && (isPassword(field) || isUsername(field))) openMenu(field);
  }, true);
  document.addEventListener("keydown", (event) => {
    if (!event.isTrusted || !menu) return;
    if (event.key === "Escape" || (event.key.length === 1 && !event.ctrlKey && event.target !== menu.host)) closeMenu();
    else if (event.key === "ArrowDown" && event.target !== menu.host) { event.preventDefault(); menu.box.querySelector("button")?.focus(); }
  }, true);
  document.addEventListener("input", (event) => { if (menu && !filling && event.isTrusted) closeMenu(); }, true);
  for (const name of ["scroll", "resize"]) addEventListener(name, () => { if (menu) closeMenu(); }, { capture: true, passive: true });

  // ---- Saving ----
  let bar = null;
  let watching = 0;
  let made = null; // the form a new password was put in, so a username typed afterwards is saved with it

  /** Called when the person sends a form. Notes what was typed and offers to save it once the box is gone. */
  async function noteTyped(from) {
    const scope = from.form || (from.closest?.("form")) || from.getRootNode();
    const { current, fresh } = passwords(scope);
    const used = fresh.find((el) => el.value) || current;
    const username = usernameIn(scope)?.value.trim() || "";
    if (!used?.value) {
      if (username && isUsername(usernameIn(scope))) send({ cmd: "step", username });
      return;
    }
    // A made password that isn't saved yet must not be replaced by something typed later.
    if (made && used.value !== made.password) return;
    if (bar && !made) bar.close(); // that question was about an earlier login
    await send({ cmd: "typed", username, password: used.value, made: Boolean(made) });
    if (bar) return;
    // Still on this page after sending: wait for the password box to go, which means the site accepted it.
    const turn = ++watching;
    for (let i = 0; i < 60 && turn === watching; i++) {
      await wait(500);
      if (!visible(used)) { if (turn === watching) offerSave(); return; }
    }
    if (turn === watching && !made) send({ cmd: "dismiss" }); // still asking for the password: it was refused
  }
  document.addEventListener("submit", (event) => { if (event.isTrusted) noteTyped(event.target); }, true);
  document.addEventListener("keydown", (event) => {
    const field = event.composedPath()[0];
    if (event.isTrusted && event.key === "Enter" && field instanceof HTMLInputElement) noteTyped(field);
  }, true);
  document.addEventListener("click", (event) => {
    const button = event.isTrusted && event.composedPath().find((el) => el instanceof Element && el.matches("button, input[type=submit], [role=button]"));
    if (button) noteTyped(button);
  }, true);

  async function offerSave() {
    const reply = await send({ cmd: "pending" });
    if (bar || !["new", "update", "choose"].includes(reply.kind) && !ERRORS[reply.error]) return;
    bar = floating(() => { bar = null; });
    send({ cmd: "shown" });
    bar.place(Math.max(8, innerWidth - 336), 16);
    const no = () => { made = null; bar.close(); send({ cmd: "dismiss" }); };
    const save = async (item) => {
      const typedLater = made && usernameIn(made.scope)?.value.trim();
      if (typedLater) await send({ cmd: "typed", username: typedLater, password: made.password, made: true });
      const saved = await send({ cmd: "save", item });
      if (saved.error) { bar?.say(ERRORS[saved.error] || saved.error); return; }
      made = null;
      known = null;
      checked = 0;
      if (!bar) return;
      bar.box.replaceChildren();
      bar.head("", () => bar.close());
      bar.add(bar.box, "div", "Saved in Ahiram", "title");
      bar.add(bar.box, "div", reply.host, "note");
      await wait(2500);
      bar?.close();
    };
    bar.head("", no);
    const title = (text, note) => { bar.add(bar.box, "div", text, "title"); bar.add(bar.box, "div", note, "note"); };
    const field = (label, value) => { const el = bar.add(bar.box, "div", "", "field"); bar.add(el, "span", label); bar.add(el, "b", value); };
    if (reply.kind === "choose") {
      title("Whose password changed?", reply.host);
      const rows = bar.add(bar.box, "div", "", "rows");
      for (const item of reply.items) bar.row(rows, item.username || item.title, item.username || item.title, "Update this login", () => save(item.id));
      bar.row(rows, "plus", "Someone else", "Save it as a new login", () => save(""));
      return;
    }
    if (reply.error) title(reply.error === "locked" ? "Unlock Ahiram to save this login" : "Open Ahiram to save this login", reply.host);
    else if (reply.kind === "new") title("Save this login?", reply.host);
    else title("Update this password?", `${reply.host}. Ahiram keeps the old password too.`);
    if (reply.username) field("Username", reply.username);
    field("Password", DOTS);
    const buttons = bar.add(bar.box, "div", "", "actions");
    bar.action(buttons, "Not now", no, "quiet");
    if (!reply.error) { bar.action(buttons, reply.kind === "new" ? "Save" : "Update", () => save(reply.item), "main"); return; }
    bar.action(buttons, "Open Ahiram", async () => {
      await send({ cmd: "show" });
      while (bar) {
        await wait(2000);
        if (bar && !(await send({ cmd: "pending" })).error) { bar?.close(); offerSave(); return; }
      }
    }, "main");
  }

  // A login usually loads a new page, so the question is asked there. A password box still showing means it was refused.
  wait(1200).then(async () => {
    const reply = await send({ cmd: "pending" });
    if (!reply.made && reply.sameSite && inputs(document).some(isPassword)) { send({ cmd: "dismiss" }); return; }
    offerSave();
  });
})();
