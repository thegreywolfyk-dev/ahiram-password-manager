// Nothing in Ahiram may talk to the internet. These fail when a change would make that possible.
import { readdirSync, readFileSync } from "node:fs";
import { expect, test } from "vitest";

const read = (path: string) => readFileSync(path, "utf8");
const manifest = JSON.parse(read("extension/manifest.json"));
const window = JSON.parse(read("src-tauri/tauri.conf.json"));
const NETWORK = /XMLHttpRequest|WebSocket|WebTransport|EventSource|sendBeacon|RTCPeerConnection|importScripts/;

test("the extension asks for no more than it needs, and Chrome keeps it off the internet", () => {
  expect(manifest.permissions).toEqual(["nativeMessaging", "storage"]);
  for (const key of ["host_permissions", "optional_permissions", "optional_host_permissions", "externally_connectable", "web_accessible_resources"]) expect(manifest[key]).toBeUndefined();
  const rules = manifest.content_security_policy.extension_pages;
  for (const rule of ["default-src 'none'", "script-src 'self'", "connect-src 'self'", "form-action 'none'"]) expect(rules).toContain(rule);
  expect(rules).not.toMatch(/https?:|\*/);
});

test("the extension's code loads only its own typeface", () => {
  for (const file of ["background.js", "content.js", "popup.js"]) expect(read(`extension/${file}`)).not.toMatch(NETWORK);
  const fetches = ["background.js", "content.js", "popup.js"].flatMap((file) => read(`extension/${file}`).match(/\bfetch\([^;]*/g) ?? []);
  expect(fetches).toHaveLength(1);
  expect(fetches[0]).toContain('chrome.runtime.getURL("inter.woff2")');
});

test("the app's window can reach only the app", () => {
  const rules: string = window.app.security.csp;
  for (const rule of ["default-src 'self'", "script-src 'self'", "form-action 'none'", "base-uri 'none'"]) expect(rules).toContain(rule);
  for (const address of rules.match(/https?:\/\/[^\s;]+/g) ?? []) expect(address).toMatch(/^https?:\/\/(ipc|asset)\.localhost$/);
  const code = readdirSync("src").filter((name) => /\.tsx?$/.test(name) && !name.includes(".test.")).map((name) => read(`src/${name}`));
  for (const text of code) expect(text).not.toMatch(new RegExp(`${NETWORK.source}|\\bfetch\\(`));
});

test("the app has no part that makes internet requests, and crash reports stay on the PC", () => {
  const parts = read("src-tauri/Cargo.toml");
  expect(parts).not.toMatch(/^(reqwest|hyper|ureq|curl|isahc|surf|attohttpc|tungstenite|sentry|tauri-plugin-(http|updater|websocket|upload|shell|opener))\b/m);
  expect(read("src-tauri/src/reports.rs")).toContain("set_is_custom_crash_reporting_enabled(true)");
  const grants = JSON.parse(read("src-tauri/capabilities/default.json"));
  expect(JSON.stringify(grants.permissions)).not.toMatch(/http:|shell:|opener:|updater:|fs:/);
  expect(grants.remote).toBeUndefined();
});
