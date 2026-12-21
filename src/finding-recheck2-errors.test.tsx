import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";

const invoke = vi.fn();
const openDialog = vi.fn();
const saveDialog = vi.fn();
const confirmDialog = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => invoke(cmd, args),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async () => () => undefined,
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: (...args: unknown[]) => openDialog(...args),
  save: (...args: unknown[]) => saveDialog(...args),
  confirm: (...args: unknown[]) => confirmDialog(...args),
}));

const unlocked = {
  initialized: true,
  locked: false,
  vault_id: "A3-TEST01",
  hello_available: false,
  hello_enabled: false,
  hello_requires_master_password: false,
  data_dir: "C:\\Temp\\vault",
  test_version_banner: true,
  test_version_banner_text: "Test version: don't store real passwords",
  os: {
    os_name: "Windows",
    build_number: 20348,
    windows_11_or_newer: false,
    windows_10_or_newer: true,
    mica_supported: false,
    capture_exclusion_supported: true,
    capture_exclusion_active: false,
    hello_hardware_note: "",
    notice: "",
  },
};

const settings = {
  auto_lock_minutes: 5,
  clipboard_clear_seconds: 30,
  quick_search_shortcut: "Ctrl+Shift+Space",
  hello_enabled: false,
  backup_keep: 14,
  backup_primary_dir: "",
  backup_secondary_dir: "",
  totp_enabled: false,
  last_secondary_backup_at: 0,
  last_secondary_reminder_at: 0,
  pending_backup_verify: "",
};

function mockSettings(failCmd: string, message: string) {
  invoke.mockImplementation(async (cmd: string) => {
    if (cmd === "vault_status") return unlocked;
    if (cmd === "list_items") return [];
    if (cmd === "list_tags") return [];
    if (cmd === "get_settings") return settings;
    if (cmd === "backup_health") {
      return {
        newest_backup_at: 1, newest_age_days: 0, stale: false, primary_missing: false,
        secondary_configured: false, secondary_missing: false, secondary_reminder: false,
        pending_verify: false, warnings: [],
      };
    }
    if (cmd === "list_backups") return [];
    if (cmd === "touch_activity") return undefined;
    if (cmd === failCmd) throw new Error(message);
    throw new Error(`unexpected ${cmd}`);
  });
}

describe("RECHECK-2 item 7 visible backup and export errors", () => {
  beforeEach(() => {
    (window as unknown as { __TAURI_INTERNALS__: object }).__TAURI_INTERNALS__ = {};
    invoke.mockReset();
    openDialog.mockReset();
    saveDialog.mockReset();
    confirmDialog.mockReset();
    confirmDialog.mockResolvedValue(true);
    window.alert = vi.fn();
  });

  afterEach(() => {
    cleanup();
    delete (window as unknown as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__;
  });

  it("shows a visible error when Create primary backup fails", async () => {
    const user = userEvent.setup();
    mockSettings("create_backup", "Primary backup folder is missing");
    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Settings / Backup" }));
    await user.click(await screen.findByRole("button", { name: "Create primary backup" }));
    expect(await screen.findByText(/Primary backup folder is missing/)).toBeTruthy();
  });

  it("shows a visible error when Save backup as fails", async () => {
    const user = userEvent.setup();
    openDialog.mockResolvedValue("D:\\Offline Backups");
    mockSettings("create_backup", "Could not write the backup into the chosen folder");
    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Settings / Backup" }));
    await user.click(await screen.findByRole("button", { name: "Save backup as…" }));
    expect(await screen.findByText(/Could not write the backup into the chosen folder/)).toBeTruthy();
  });

  it("shows a visible error when CSV export fails", async () => {
    const user = userEvent.setup();
    saveDialog.mockResolvedValue("D:\\Exports\\strongbox-export.csv");
    mockSettings("export_plaintext_csv", "CSV export could not write the file");
    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Settings / Backup" }));
    await user.click(await screen.findByRole("button", { name: "Export plain CSV" }));
    expect(await screen.findByText(/CSV export could not write the file/)).toBeTruthy();
  });
});
