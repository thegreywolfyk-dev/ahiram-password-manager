const $ = (id) => document.getElementById(id);
const send = (message) => chrome.runtime.sendMessage(message);
// state: [short status, title, what to do]
const SAY = {
  ready: ["Connected", "Ready to sign you in", "Click a sign-in box or a card box on a website, and pick what to use."],
  locked: ["Locked", "Strongbox is locked", "Unlock it to use your logins and cards."],
  not_running: ["Closed", "Strongbox isn't open", "Open it and unlock it to use your logins and cards."],
  not_paired: ["Not connected", "Connect to Strongbox", "In Strongbox, open Settings and press Connect Chrome. Then type the code here."],
};
SAY.not_installed = SAY.not_paired;

async function refresh() {
  const { error } = await send({ cmd: "status" });
  const state = error || "ready";
  const [short, title, text] = SAY[state] || ["Problem", "Something went wrong", state];
  document.body.dataset.state = state;
  $("state").textContent = short;
  $("title").textContent = title;
  $("say").textContent = text;
  $("pair").hidden = !["not_paired", "not_installed"].includes(state);
  $("open").hidden = !["locked", "not_running"].includes(state);
  $("forget").hidden = state !== "ready";
  $("actions").hidden = $("open").hidden && $("forget").hidden;
  if (!$("pair").hidden) $("code").focus();
}

function fail(code) {
  $("error").textContent = SAY[code]?.[2] || code || "";
  $("error").hidden = !code;
}

$("pair").addEventListener("submit", async (event) => {
  event.preventDefault();
  if (!$("code").value.trim()) { fail("Type the code from Strongbox first."); return; }
  const reply = await send({ cmd: "pair", code: $("code").value });
  fail(reply.error);
  $("code").value = "";
  if (!reply.error) refresh();
});
$("open").addEventListener("click", async () => { fail((await send({ cmd: "show" })).error); });
$("forget").addEventListener("click", async () => { await send({ cmd: "forget" }); refresh(); });
refresh();
