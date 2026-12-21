import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";

const invoke = vi.fn();
const openDialog = vi.fn();
const confirmDialog = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => invoke(cmd, args),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async () => () => undefined,
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: (...args: unknown[]) => openDialog(...args),
  save: async () => null,
  confirm: (...args: unknown[]) => confirmDialog(...args),
}));

const locked = {
  initialized: true,
  locked: true,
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

describe("C restore from the unlock screen", () => {
  beforeEach(() => {
    (window as unknown as { __TAURI_INTERNALS__: object }).__TAURI_INTERNALS__ = {};
    invoke.mockReset();
    openDialog.mockReset();
    confirmDialog.mockReset();
    confirmDialog.mockResolvedValue(true);
  });

  afterEach(() => {
    cleanup();
    delete (window as unknown as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__;
  });

  it("restores a backup from the unlock screen when the vault cannot be opened", async () => {
    const user = userEvent.setup();
    let lockedNow = true;
    invoke.mockImplementation(async (cmd: string, args?: Record<string, unknown>) => {
      if (cmd === "vault_status") return { ...locked, locked: lockedNow };
      if (cmd === "stored_secret_key_available") return true;
      if (cmd === "unlock_vault") throw new Error("Wrong Master Password or Secret Key");
      if (cmd === "restore_from_backup") {
        expect(args?.path).toBe("C:\\Backups\\strongbox-backup-1.db");
        lockedNow = false;
        return { ...locked, locked: false };
      }
      if (cmd === "list_items") return [];
      if (cmd === "list_tags") return [];
      if (cmd === "get_settings") {
        return { auto_lock_minutes: 5, clipboard_clear_seconds: 30, quick_search_shortcut: "Ctrl+Shift+Space", hello_enabled: false, backup_keep: 14, backup_primary_dir: "", backup_secondary_dir: "", totp_enabled: false, last_secondary_backup_at: 0, last_secondary_reminder_at: 0, pending_backup_verify: "" };
      }
      if (cmd === "backup_health") {
        return { newest_backup_at: 1, newest_age_days: 0, stale: false, primary_missing: false, secondary_configured: false, secondary_missing: false, secondary_reminder: false, pending_verify: false, warnings: [] };
      }
      if (cmd === "touch_activity") return undefined;
      throw new Error(`unexpected ${cmd}`);
    });
    openDialog.mockResolvedValue("C:\\Backups\\strongbox-backup-1.db");

    render(<App />);
    expect(await screen.findByRole("heading", { name: "Unlock vault" })).toBeTruthy();
    await user.type(screen.getByLabelText("Master Password"), "wrong-password");
    await user.click(screen.getByRole("button", { name: "Unlock" }));
    expect(await screen.findByText(/Wrong Master Password/)).toBeTruthy();

    await user.click(screen.getByRole("button", { name: "Restore from backup" }));
    expect(await screen.findByRole("heading", { name: "Restore from backup" })).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Choose backup file" }));
    await user.type(screen.getByLabelText("Secret Key"), "A3-TESTKEY-TESTKEY-TESTK-TESTK-TESTK-TESTK");
    await user.type(screen.getByLabelText("Master Password"), "MasterPassword-TEST");
    await user.click(screen.getByRole("button", { name: "Restore vault" }));
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith("restore_from_backup", expect.objectContaining({
        path: "C:\\Backups\\strongbox-backup-1.db",
        masterPassword: "MasterPassword-TEST",
      }));
    });
    expect(await screen.findByRole("heading", { name: "All Items" })).toBeTruthy();
  });

  it("does not restore from the unlock screen when Cancel arrives later", async () => {
    const user = userEvent.setup();
    confirmDialog.mockImplementation(() => new Promise((resolve) => window.setTimeout(() => resolve(false), 25)));
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "vault_status") return locked;
      if (cmd === "stored_secret_key_available") return true;
      throw new Error(`unexpected ${cmd}`);
    });
    openDialog.mockResolvedValue("C:\\Backups\\strongbox-backup-1.db");
    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Restore from backup" }));
    await user.click(screen.getByRole("button", { name: "Choose backup file" }));
    await user.type(screen.getByLabelText("Secret Key"), "A3-TESTKEY-TESTKEY-TESTK-TESTK-TESTK-TESTK");
    await user.type(screen.getByLabelText("Master Password"), "MasterPassword-TEST");
    await user.click(screen.getByRole("button", { name: "Restore vault" }));
    await waitFor(() => expect(confirmDialog).toHaveBeenCalled());
    await new Promise((resolve) => window.setTimeout(resolve, 40));
    expect(invoke.mock.calls.some((call) => call[0] === "restore_from_backup")).toBe(false);
  });
});
