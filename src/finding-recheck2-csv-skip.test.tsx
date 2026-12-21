import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";

const invoke = vi.fn();
const saveDialog = vi.fn();
const confirmDialog = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => invoke(cmd, args),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async () => () => undefined,
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: async () => null,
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

describe("RECHECK-2 item 8 skip damaged CSV items", () => {
  beforeEach(() => {
    (window as unknown as { __TAURI_INTERNALS__: object }).__TAURI_INTERNALS__ = {};
    invoke.mockReset();
    saveDialog.mockReset();
    confirmDialog.mockReset();
    window.alert = vi.fn();
  });

  afterEach(() => {
    cleanup();
    delete (window as unknown as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__;
  });

  it("reports the damaged item and exports healthy items when skip is chosen", async () => {
    const user = userEvent.setup();
    saveDialog.mockResolvedValue("D:\\Exports\\strongbox-export.csv");
    confirmDialog.mockResolvedValue(true);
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
      if (cmd === "export_plaintext_csv" && !args?.skipDamaged) {
        return {
          path: "D:\\Exports\\strongbox-export.csv",
          encrypted: false,
          warning: "CSV export found damaged items: Damaged Login (damaged-1). Skip them to export the rest of the vault.",
          damaged_items: [{ id: "damaged-1", title: "Damaged Login" }],
          skipped_items: [],
          needs_skip_confirmation: true,
        };
      }
      if (cmd === "export_plaintext_csv" && args?.skipDamaged) {
        return {
          path: "D:\\Exports\\strongbox-export.csv",
          encrypted: false,
          warning: "This CSV is unencrypted. Skipped damaged items: Damaged Login (damaged-1).",
          damaged_items: [{ id: "damaged-1", title: "Damaged Login" }],
          skipped_items: [{ id: "damaged-1", title: "Damaged Login" }],
          needs_skip_confirmation: false,
        };
      }
      throw new Error(`unexpected ${cmd}`);
    });

    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Settings / Backup" }));
    await user.click(await screen.findByRole("button", { name: "Export plain CSV" }));
    await waitFor(() => {
      expect(confirmDialog).toHaveBeenCalledWith(expect.stringContaining("Damaged Login (damaged-1)"));
      expect(invoke.mock.calls.some((call) => call[0] === "export_plaintext_csv" && call[1]?.skipDamaged === true)).toBe(true);
    });
    expect(await screen.findByText(/Skipped damaged items: Damaged Login \(damaged-1\)/)).toBeTruthy();
  });
});
