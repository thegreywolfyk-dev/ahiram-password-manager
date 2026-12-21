import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";

const invoke = vi.fn();
const openDialog = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => invoke(cmd, args),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async () => () => undefined,
}));
const confirmDialog = vi.fn();

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: (...args: unknown[]) => openDialog(...args),
  save: async () => null,
  confirm: (...args: unknown[]) => confirmDialog(...args),
}));

const status = {
  initialized: true,
  locked: false,
  vault_id: "A3-TEST01",
  hello_available: false,
  hello_enabled: false,
  hello_requires_master_password: false,
  data_dir: "C:\\Temp\\strongbox-live",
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

describe("Finding 2 restore confirmation", () => {
  beforeEach(() => {
    (window as unknown as { __TAURI_INTERNALS__: object }).__TAURI_INTERNALS__ = {};
    invoke.mockReset();
    openDialog.mockReset();
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "vault_status") return status;
      if (cmd === "list_items") return [];
      if (cmd === "list_tags") return [];
      if (cmd === "get_settings") {
        return {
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
      }
      if (cmd === "backup_health") {
        return { newest_backup_at: 1, newest_age_days: 0, stale: false, primary_missing: false, secondary_configured: false, secondary_missing: false, secondary_reminder: false, pending_verify: false, warnings: [] };
      }
      if (cmd === "hello_status") return { available: false, enabled: false, message: "off" };
      if (cmd === "list_backups") return [];
      if (cmd === "touch_activity") return undefined;
      throw new Error(`unexpected ${cmd}`);
    });
  });

  afterEach(() => {
    cleanup();
    delete (window as unknown as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__;
    vi.restoreAllMocks();
  });

  it("asks before restoring and does not call restore when the user cancels", async () => {
    const user = userEvent.setup();
    confirmDialog.mockResolvedValue(false);
    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Settings / Backup" }));
    await user.click(await screen.findByRole("button", { name: "Restore backup…" }));
    expect(confirmDialog).toHaveBeenCalled();
    expect(String(confirmDialog.mock.calls[0][0])).toMatch(/safety copy/i);
    expect(openDialog).not.toHaveBeenCalled();
    expect(invoke.mock.calls.some((call) => call[0] === "restore_from_backup" || call[0] === "restore_backup")).toBe(false);
  });
});
