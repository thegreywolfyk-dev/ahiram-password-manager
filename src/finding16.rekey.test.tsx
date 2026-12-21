import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";

const invoke = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => invoke(cmd, args),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async () => () => undefined,
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: async () => null,
  save: async () => null,
  confirm: async () => true,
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

describe("Finding 16 vault key rotation option", () => {
  beforeEach(() => {
    (window as unknown as { __TAURI_INTERNALS__: object }).__TAURI_INTERNALS__ = {};
    invoke.mockReset();
  });

  afterEach(() => {
    cleanup();
    delete (window as unknown as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__;
  });

  it("explains vault-key rotation and sends the option when changing the Master Password", async () => {
    const user = userEvent.setup();
    invoke.mockImplementation(async (cmd: string, args?: Record<string, unknown>) => {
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
      if (cmd === "password_strength") {
        return { score: 4, label: "Excellent", accepted: true, message: "Strong enough" };
      }
      if (cmd === "change_master_password") {
        expect(args?.rotateVaultKey).toBe(true);
        expect(args?.currentPassword).toBe("MasterPassword-TEST");
        expect(args?.newPassword).toBe("MasterPassword-NEW-TEST");
        return undefined;
      }
      throw new Error(`unexpected ${cmd}`);
    });

    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Settings / Backup" }));
    expect(await screen.findByText(/Change the vault key too/)).toBeTruthy();
    expect(screen.getByText(/old backup, your Secret Key, and the old Master Password/)).toBeTruthy();
    await user.type(screen.getByLabelText("Current Master Password"), "MasterPassword-TEST");
    await user.type(screen.getByLabelText("New Master Password"), "MasterPassword-NEW-TEST");
    await user.type(screen.getByLabelText("Confirm new Master Password"), "MasterPassword-NEW-TEST");
    await user.click(screen.getByLabelText("Change the vault key too"));
    await user.click(screen.getByRole("button", { name: "Change Master Password" }));
    await waitFor(() => {
      expect(invoke.mock.calls.some((call) => call[0] === "change_master_password")).toBe(true);
    });
  });
});
