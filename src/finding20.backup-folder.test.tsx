import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";

const invoke = vi.fn();
const openDialog = vi.fn();
const saveDialog = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => invoke(cmd, args),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async () => () => undefined,
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: (...args: unknown[]) => openDialog(...args),
  save: (...args: unknown[]) => saveDialog(...args),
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

describe("Finding 20 Save backup as folder picker", () => {
  beforeEach(() => {
    (window as unknown as { __TAURI_INTERNALS__: object }).__TAURI_INTERNALS__ = {};
    invoke.mockReset();
    openDialog.mockReset();
    saveDialog.mockReset();
  });

  afterEach(() => {
    cleanup();
    delete (window as unknown as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__;
  });

  it("asks for a folder and writes the backup into that folder", async () => {
    const user = userEvent.setup();
    openDialog.mockResolvedValue("D:\\Offline Backups");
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
      if (cmd === "create_backup") {
        expect(args?.destination).toBe("D:\\Offline Backups");
        return {
          path: "D:\\Offline Backups\\strongbox-backup-1.db",
          file_name: "strongbox-backup-1.db",
          created_at: 1,
          size_bytes: 100,
        };
      }
      throw new Error(`unexpected ${cmd}`);
    });

    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Settings / Backup" }));
    await user.click(await screen.findByRole("button", { name: "Save backup as…" }));
    await waitFor(() => {
      expect(openDialog).toHaveBeenCalledWith(expect.objectContaining({ directory: true }));
      expect(saveDialog).not.toHaveBeenCalled();
      expect(invoke.mock.calls.some((call) => call[0] === "create_backup")).toBe(true);
    });
  });
});
