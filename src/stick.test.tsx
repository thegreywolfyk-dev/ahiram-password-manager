import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import App from "./App";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: Record<string, unknown>) => invoke(cmd, args) }));
const listeners = new Map<string, Set<() => void>>();
vi.mock("@tauri-apps/api/event", () => ({
  listen: async (name: string, run: () => void) => {
    const all = listeners.get(name) ?? new Set();
    listeners.set(name, all.add(run));
    return () => all.delete(run);
  },
}));
const send = (name: string) => act(async () => listeners.get(name)?.forEach((run) => run()));

const status = {
  initialized: true, locked: true, vault_id: "A3-TEST01",
  hello_available: false, hello_enabled: false, stick_enabled: true, hello_requires_master_password: false,
  data_dir: "C:\\Temp\\vault", test_version_banner: true, test_version_banner_text: "Test version",
  os: { os_name: "Windows", build_number: 22631, windows_11_or_newer: true, windows_10_or_newer: true, mica_supported: true, capture_exclusion_supported: true, capture_exclusion_active: true, hello_hardware_note: "", notice: "" },
};
const settings = {
  auto_lock_minutes: 5, clipboard_clear_seconds: 30, quick_search_shortcut: "Ctrl+Shift+Space", hello_enabled: false, backup_keep: 14,
  backup_primary_dir: "", backup_secondary_dir: "", totp_enabled: false, last_secondary_backup_at: 0, last_secondary_reminder_at: 0, pending_backup_verify: "",
};
const unlocks = () => invoke.mock.calls.filter(([cmd]) => cmd === "stick_unlock").length;

function answers(now: { status: object; stick?: object }, more: Record<string, (args?: Record<string, unknown>) => unknown> = {}) {
  invoke.mockImplementation(async (cmd: string, args?: Record<string, unknown>) => {
    if (more[cmd]) return more[cmd](args);
    if (cmd === "vault_status") return now.status;
    if (cmd === "hello_status") return { available: true, enabled: false, message: "" };
    if (cmd === "stick_status") return now.stick;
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
  listeners.clear();
});
afterEach(() => {
  cleanup();
  delete (window as unknown as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__;
});

it("plugging the stick in opens the vault, and pulling it out shows the unlock page", async () => {
  const now = { status: status as object };
  answers(now, { stick_unlock: () => { now.status = { ...status, locked: false }; return now.status; } });
  render(<App />);
  await screen.findByText(/Plug in your USB stick to open Ahiram/);
  expect(unlocks()).toBe(0);
  await waitFor(() => expect(listeners.get("stick-plugged-in")?.size).toBe(1));
  await send("stick-plugged-in");
  await waitFor(() => expect(screen.queryByText("Unlock vault")).toBeNull());
  expect(unlocks()).toBe(1);
  now.status = status;
  await waitFor(() => expect(listeners.get("vault-locked")?.size).toBe(2));
  await send("vault-locked");
  expect(await screen.findByText("Unlock vault")).toBeTruthy();
  expect(unlocks()).toBe(1);
});

it("a stick that is already in opens it with one press, and a no is shown", async () => {
  answers({ status }, { stick_unlock: () => { throw "This USB stick holds an old code"; } });
  render(<App />);
  await userEvent.click(await screen.findByRole("button", { name: "Use USB stick" }));
  expect(await screen.findByText("This USB stick holds an old code")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Use face, fingerprint or PIN" })).toBeNull();
});

it("does not react to a stick when the Master Password is due", async () => {
  answers({ status: { ...status, hello_requires_master_password: true } });
  render(<App />);
  expect(await screen.findByText(/After that, your USB stick opens it again/)).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Use USB stick" })).toBeNull();
  await send("stick-plugged-in");
  expect(unlocks()).toBe(0);
});

it("a stick can be chosen in Settings, which says what it means", async () => {
  const now = { status: { ...status, locked: false, stick_enabled: false }, stick: { available: true, enabled: false, message: "", behind: false } as object };
  answers(now, {
    stick_list: () => [{ root: "E:\\", label: "MADE UP (E:)" }],
    stick_turn_on: () => { now.stick = { available: true, enabled: true, message: "", behind: true }; },
  });
  render(<App />);
  await userEvent.click(await screen.findByRole("button", { name: "Settings / Backup" }));
  await userEvent.type(await screen.findByLabelText("Master Password to turn on the stick"), "made-up");
  const button = screen.getByRole<HTMLButtonElement>("button", { name: "Turn on USB stick" });
  expect(button.disabled).toBe(true);
  expect(screen.getByText(/There is no PIN/)).toBeTruthy();
  await userEvent.click(await screen.findByRole("radio", { name: "MADE UP (E:)" }));
  await userEvent.click(button);
  expect(await screen.findByText(/Your USB stick opens this vault/)).toBeTruthy();
  expect(screen.getByText(/pulled out before Ahiram could give it a new code/)).toBeTruthy();
  expect(invoke).toHaveBeenCalledWith("stick_turn_on", { masterPassword: "made-up", stickRoot: "E:\\" });
});
