import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: Record<string, unknown>) => invoke(cmd, args) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => undefined }));

const status = {
  initialized: true, locked: true, vault_id: "A3-TEST01",
  hello_available: false, hello_enabled: true, hello_requires_master_password: false,
  data_dir: "C:\\Temp\\vault", test_version_banner: true, test_version_banner_text: "Test version",
  os: { os_name: "Windows", build_number: 22631, windows_11_or_newer: true, windows_10_or_newer: true, mica_supported: true, capture_exclusion_supported: true, capture_exclusion_active: true, hello_hardware_note: "", notice: "" },
};
const settings = {
  auto_lock_minutes: 5, clipboard_clear_seconds: 30, quick_search_shortcut: "Ctrl+Shift+Space", hello_enabled: false, backup_keep: 14,
  backup_primary_dir: "", backup_secondary_dir: "", totp_enabled: false, last_secondary_backup_at: 0, last_secondary_reminder_at: 0, pending_backup_verify: "",
};
const BUTTON = "Use face, fingerprint or PIN";

/** A small made-up app: what it answers can change while the test runs. */
function answers(now: { status: object; hello: object }, more: Record<string, (args?: Record<string, unknown>) => unknown> = {}) {
  invoke.mockImplementation(async (cmd: string, args?: Record<string, unknown>) => {
    if (more[cmd]) return more[cmd](args);
    if (cmd === "vault_status") return now.status;
    if (cmd === "hello_status") return now.hello;
    if (cmd === "stick_status") return { available: false, enabled: false, message: "No stick here", behind: false };
    if (cmd === "stored_secret_key_available") return true;
    if (cmd === "get_settings") return settings;
    if (cmd === "assistant_request") return null;
    if (cmd === "backup_health") return { warnings: [] };
    return [];
  });
}

describe("Windows Hello", () => {
  beforeEach(() => {
    (window as unknown as { __TAURI_INTERNALS__: object }).__TAURI_INTERNALS__ = {};
    invoke.mockReset();
  });
  afterEach(() => {
    cleanup();
    delete (window as unknown as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__;
  });

  it("opens the vault from the unlock page", async () => {
    const now = { status: { ...status } as object, hello: {} };
    answers(now, { hello_unlock: () => { now.status = { ...status, locked: false }; return now.status; } });
    render(<App />);
    await userEvent.click(await screen.findByRole("button", { name: BUTTON }));
    expect(await screen.findByRole("button", { name: "Settings / Backup" })).toBeTruthy();
    expect(invoke.mock.calls.some(([cmd]) => cmd === "unlock_vault")).toBe(false);
  });

  it("leaves the Master Password usable when Windows says no", async () => {
    answers({ status, hello: {} }, { hello_unlock: () => { throw "Windows Hello was cancelled"; } });
    render(<App />);
    await userEvent.click(await screen.findByRole("button", { name: BUTTON }));
    expect(await screen.findByText("Windows Hello was cancelled")).toBeTruthy();
    await userEvent.type(screen.getByLabelText("Master Password"), "made-up");
    await userEvent.click(screen.getByRole("button", { name: "Unlock" }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("unlock_vault", { masterPassword: "made-up", secretKey: null }));
  });

  it("is not offered when it is off, or when the Master Password is due", async () => {
    answers({ status: { ...status, hello_enabled: false }, hello: {} });
    render(<App />);
    await screen.findByText("Unlock vault");
    expect(screen.queryByRole("button", { name: BUTTON })).toBeNull();
    cleanup();
    answers({ status: { ...status, hello_requires_master_password: true }, hello: {} });
    render(<App />);
    expect(await screen.findByText(/every two weeks/)).toBeTruthy();
    expect(screen.queryByRole("button", { name: BUTTON })).toBeNull();
  });

  it("is turned on in Settings with the Master Password, after a warning about the PIN", async () => {
    const now = { status: { ...status, locked: false, hello_enabled: false }, hello: { available: true, enabled: false, message: "" } };
    answers(now, { hello_turn_on: () => { now.hello = { available: true, enabled: true, message: "" }; } });
    render(<App />);
    await userEvent.click(await screen.findByRole("button", { name: "Settings / Backup" }));
    const turnOn = await screen.findByRole("button", { name: "Turn on Windows Hello" });
    expect((turnOn as HTMLButtonElement).disabled).toBe(true);
    expect(screen.getByText(/always accepts your Windows PIN/)).toBeTruthy();
    await userEvent.type(screen.getByLabelText("Master Password to turn on Windows Hello"), "made-up");
    await userEvent.click(turnOn);
    expect(await screen.findByRole("button", { name: "Turn off Windows Hello" })).toBeTruthy();
    expect(invoke).toHaveBeenCalledWith("hello_turn_on", { masterPassword: "made-up" });
  });

  it("says why a PC can't use it", async () => {
    answers({ status: { ...status, locked: false, hello_enabled: false }, hello: { available: false, enabled: false, message: "No security chip here" } });
    render(<App />);
    await userEvent.click(await screen.findByRole("button", { name: "Settings / Backup" }));
    expect(await screen.findByText("No security chip here")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Turn on Windows Hello" })).toBeNull();
  });
});
