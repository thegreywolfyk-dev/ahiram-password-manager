import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";

const invoke = vi.fn();
const confirmDialog = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => invoke(cmd, args),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async () => () => undefined,
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: async () => "C:\\Backups\\strongbox-backup-1.db",
  save: async () => null,
  confirm: (...args: unknown[]) => confirmDialog(...args),
}));

const unlocked = {
  initialized: true, locked: false, vault_id: "A3-TEST01",
  hello_available: false, hello_enabled: false, hello_requires_master_password: false,
  data_dir: "C:\\Temp\\vault", test_version_banner: true,
  test_version_banner_text: "Test version: don't store real passwords",
  os: { os_name: "Windows", build_number: 20348, windows_11_or_newer: false, windows_10_or_newer: true, mica_supported: false, capture_exclusion_supported: true, capture_exclusion_active: false, hello_hardware_note: "", notice: "" },
};

describe("Smaller restore and notes behaviour", () => {
  beforeEach(() => {
    (window as unknown as { __TAURI_INTERNALS__: object }).__TAURI_INTERNALS__ = {};
    invoke.mockReset();
    confirmDialog.mockReset();
    confirmDialog.mockResolvedValue(true);
  });

  afterEach(() => {
    cleanup();
    delete (window as unknown as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__;
  });

  it("uses the masked restore screen from Settings and locks the UI if restore fails", async () => {
    const user = userEvent.setup();
    let locked = false;
    const prompt = vi.spyOn(window, "prompt");
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "vault_status") return { ...unlocked, locked };
      if (cmd === "list_items") return [];
      if (cmd === "list_tags") return [];
      if (cmd === "get_settings") {
        return { auto_lock_minutes: 5, clipboard_clear_seconds: 30, quick_search_shortcut: "Ctrl+Shift+Space", hello_enabled: false, backup_keep: 14, backup_primary_dir: "", backup_secondary_dir: "", totp_enabled: false, last_secondary_backup_at: 0, last_secondary_reminder_at: 0, pending_backup_verify: "" };
      }
      if (cmd === "backup_health") {
        return { newest_backup_at: 1, newest_age_days: 0, stale: false, primary_missing: false, secondary_configured: false, secondary_missing: false, secondary_reminder: false, pending_verify: false, warnings: [] };
      }
      if (cmd === "list_backups") return [];
      if (cmd === "touch_activity") return undefined;
      if (cmd === "stored_secret_key_available") return true;
      if (cmd === "restore_from_backup") {
        locked = true;
        throw new Error("Restore failed: disk full. The previous vault was put back. Safety copy is at C:\\Temp\\vault\\replaced-vault-9");
      }
      throw new Error(`unexpected ${cmd}`);
    });

    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Settings / Backup" }));
    await user.click(await screen.findByRole("button", { name: "Restore backup…" }));
    expect(await screen.findByRole("heading", { name: "Restore from backup" })).toBeTruthy();
    expect(prompt).not.toHaveBeenCalled();
    const password = screen.getByLabelText("Master Password") as HTMLInputElement;
    expect(password.type).toBe("password");
    await user.click(screen.getByRole("button", { name: "Choose backup file" }));
    await user.type(screen.getByLabelText("Secret Key"), "A3-TESTKEY-TESTKEY-TESTK-TESTK-TESTK-TESTK");
    await user.type(password, "MasterPassword-TEST");
    await user.click(screen.getByRole("button", { name: "Restore vault" }));
    await waitFor(() => expect(screen.getByRole("heading", { name: "Unlock vault" })).toBeTruthy());
    expect(screen.getByText(/Restore failed: disk full/)).toBeTruthy();
    expect(screen.getByText(/Safety copy is at C:\\Temp\\vault\\replaced-vault-9/)).toBeTruthy();
  });

  it("does not show notes on the item page until Reveal", async () => {
    const user = userEvent.setup();
    invoke.mockImplementation(async (cmd: string, args?: Record<string, unknown>) => {
      if (cmd === "vault_status") return unlocked;
      if (cmd === "list_items") return [{ id: "item-1", category: "login", favorite: false, title: "Demo Login", subtitle: "demo-user", url: "https://example.test", tags: [], updated_at: 1, has_totp: false }];
      if (cmd === "list_tags") return [];
      if (cmd === "get_settings") {
        return { auto_lock_minutes: 5, clipboard_clear_seconds: 30, quick_search_shortcut: "Ctrl+Shift+Space", hello_enabled: false, backup_keep: 14, backup_primary_dir: "", backup_secondary_dir: "", totp_enabled: false, last_secondary_backup_at: 0, last_secondary_reminder_at: 0, pending_backup_verify: "" };
      }
      if (cmd === "backup_health") {
        return { newest_backup_at: 1, newest_age_days: 0, stale: false, primary_missing: false, secondary_configured: false, secondary_missing: false, secondary_reminder: false, pending_verify: false, warnings: [] };
      }
      if (cmd === "get_item_detail") {
        return { id: "item-1", category: "login", favorite: false, created_at: 1, updated_at: 1, title: "Demo Login", username: "demo-user", url: "https://example.test", notes: "", tags: [], cardholder: "", card_expiry: "", has_notes: true, has_password: true, has_totp: false, has_card_number: false, has_card_cvv: false, has_card_pin: false, has_api_key: false, has_api_secret: false, has_license_key: false };
      }
      if (cmd === "reveal_secret" && args?.field === "notes") return "made-up hidden note";
      if (cmd === "touch_activity") return undefined;
      throw new Error(`unexpected ${cmd}`);
    });
    render(<App />);
    expect(await screen.findByText("Demo Login")).toBeTruthy();
    expect(screen.queryByText("made-up hidden note")).toBeNull();
    const reveals = await screen.findAllByRole("button", { name: "Reveal" });
    await user.click(reveals[reveals.length - 1]);
    expect(await screen.findByText("made-up hidden note")).toBeTruthy();
  });
});
