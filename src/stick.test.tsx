import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import App from "./App";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: Record<string, unknown>) => invoke(cmd, args) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => undefined }));

const status = {
  initialized: true, locked: true, vault_id: "A3-TEST01",
  hello_available: false, hello_enabled: true, hello_needs_stick: true, hello_requires_master_password: false,
  data_dir: "C:\\Temp\\vault", test_version_banner: true, test_version_banner_text: "Test version",
  os: { os_name: "Windows", build_number: 22631, windows_11_or_newer: true, windows_10_or_newer: true, mica_supported: true, capture_exclusion_supported: true, capture_exclusion_active: true, hello_hardware_note: "", notice: "" },
};
const settings = {
  auto_lock_minutes: 5, clipboard_clear_seconds: 30, quick_search_shortcut: "Ctrl+Shift+Space", hello_enabled: false, backup_keep: 14,
  backup_primary_dir: "", backup_secondary_dir: "", totp_enabled: false, last_secondary_backup_at: 0, last_secondary_reminder_at: 0, pending_backup_verify: "",
};
const unlocks = () => invoke.mock.calls.filter(([cmd]) => cmd === "hello_unlock").length;
const pause = (ms: number) => new Promise((r) => setTimeout(r, ms));

function answers(now: { status: object; hello?: object; plugged: boolean }, more: Record<string, (args?: Record<string, unknown>) => unknown> = {}) {
  invoke.mockImplementation(async (cmd: string, args?: Record<string, unknown>) => {
    if (more[cmd]) return more[cmd](args);
    if (cmd === "vault_status") return now.status;
    if (cmd === "hello_status") return now.hello;
    if (cmd === "stick_plugged_in") return now.plugged;
    if (cmd === "stored_secret_key_available") return true;
    if (cmd === "get_settings") return settings;
    if (cmd === "assistant_request") return null;
    if (cmd === "backup_health") return { warnings: [] };
    return [];
  });
}

beforeEach(() => {
  (window as unknown as { __TAURI_INTERNALS__: object }).__TAURI_INTERNALS__ = {};
  invoke.mockReset();
});
afterEach(() => {
  cleanup();
  delete (window as unknown as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__;
});

it("plugging the stick in opens the vault", async () => {
  const now = { status: status as object, plugged: false };
  answers(now, { hello_unlock: () => { now.status = { ...status, locked: false }; return now.status; } });
  render(<App />);
  await screen.findByText(/Or plug in your USB stick/);
  await pause(300);
  expect(unlocks()).toBe(0);
  now.plugged = true;
  await waitFor(() => expect(screen.queryByText("Unlock vault")).toBeNull(), { timeout: 4000 });
  expect(unlocks()).toBe(1);
});

it("a stick that was already in does not ask by itself, and a cancelled PIN is not asked again", async () => {
  const now = { status, plugged: true };
  answers(now, { hello_unlock: () => { throw "Windows Hello was cancelled"; } });
  render(<App />);
  await screen.findByText(/Your USB stick is plugged in/);
  await pause(2300);
  expect(unlocks()).toBe(0);
  await userEvent.click(screen.getByRole("button", { name: "Use USB stick" }));
  expect(await screen.findByText("Windows Hello was cancelled")).toBeTruthy();
  await pause(2300);
  expect(unlocks()).toBe(1);
}, 10000);

it("a stick can be chosen in Settings", async () => {
  const now = { status: { ...status, locked: false, hello_enabled: false, hello_needs_stick: false }, hello: { available: true, enabled: false, message: "" } as object, plugged: false };
  answers(now, {
    stick_list: () => [{ root: "E:\\", label: "MADE UP (E:)" }],
    hello_turn_on: () => { now.hello = { available: true, enabled: true, message: "", stick: true, stick_behind: true }; },
  });
  render(<App />);
  await userEvent.click(await screen.findByRole("button", { name: "Settings / Backup" }));
  await userEvent.click(await screen.findByRole("radio", { name: "MADE UP (E:)" }));
  await userEvent.type(screen.getByLabelText("Master Password to turn this on"), "made-up");
  await userEvent.click(screen.getByRole("button", { name: "Turn on Windows Hello" }));
  expect(await screen.findByText(/only together with your USB stick/)).toBeTruthy();
  expect(screen.getByText(/pulled out before Ahiram could give it a new code/)).toBeTruthy();
  expect(invoke).toHaveBeenCalledWith("hello_turn_on", { masterPassword: "made-up", stickRoot: "E:\\" });
});
