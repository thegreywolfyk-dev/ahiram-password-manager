import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";

const invoke = vi.fn();
const save = vi.fn();
const confirm = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => invoke(cmd, args),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async () => () => undefined,
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: async () => null,
  save: (...args: unknown[]) => save(...args),
  confirm: (...args: unknown[]) => confirm(...args),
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

describe("Finding 17 Emergency Kit from Settings", () => {
  beforeEach(() => {
    (window as unknown as { __TAURI_INTERNALS__: object }).__TAURI_INTERNALS__ = {};
    invoke.mockReset();
    save.mockReset();
    confirm.mockReset();
    confirm.mockResolvedValue(true);
  });

  afterEach(() => {
    cleanup();
    delete (window as unknown as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__;
  });

  it("requires the Master Password, saves one PDF, warns on cloud folders, and deletes the file", async () => {
    const user = userEvent.setup();
    let deleted = false;
    save.mockResolvedValue("C:\\Users\\Ada\\OneDrive\\Strongbox-Emergency-Kit.pdf");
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
      if (cmd === "view_emergency_kit") {
        if (args?.masterPassword !== "MasterPassword-TEST") {
          throw new Error("Master Password is required to view the Emergency Kit");
        }
        return {
          vault_id: "A3-TEST01",
          secret_key: "A3-TEST-SECRET-KEY-VALUE",
          created_at: "2026-12-21 00:00 UTC",
          saved_path: deleted ? null : "C:\\Users\\Ada\\OneDrive\\Strongbox-Emergency-Kit.pdf",
        };
      }
      if (cmd === "emergency_kit_cloud_warning") {
        return "This folder looks like a cloud-synced folder (OneDrive, Dropbox, Google Drive, or iCloud).";
      }
      if (cmd === "save_emergency_kit") {
        expect(args?.path).toBe("C:\\Users\\Ada\\OneDrive\\Strongbox-Emergency-Kit.pdf");
        expect(args?.masterPassword).toBe("MasterPassword-TEST");
        return {
          path: "C:\\Users\\Ada\\OneDrive\\Strongbox-Emergency-Kit.pdf",
          warning: "This folder looks like a cloud-synced folder (OneDrive, Dropbox, Google Drive, or iCloud).",
        };
      }
      if (cmd === "delete_emergency_kit") {
        deleted = true;
        return undefined;
      }
      throw new Error(`unexpected ${cmd}`);
    });

    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Settings / Backup" }));
    expect(await screen.findByText(/Do not save the kit in OneDrive, Dropbox, Google Drive, or a synced Documents folder/)).toBeTruthy();

    await user.click(screen.getByRole("button", { name: "View Emergency Kit" }));
    expect(await screen.findByText(/Master Password is required to view the Emergency Kit/)).toBeTruthy();
    expect(screen.queryByText("A3-TEST-SECRET-KEY-VALUE")).toBeNull();

    await user.type(screen.getByLabelText("Master Password for Emergency Kit"), "MasterPassword-TEST");
    await user.click(screen.getByRole("button", { name: "View Emergency Kit" }));
    expect(await screen.findByText("A3-TEST-SECRET-KEY-VALUE")).toBeTruthy();

    await user.click(screen.getByRole("button", { name: "Save Emergency Kit PDF…" }));
    await waitFor(() => {
      expect(save).toHaveBeenCalled();
      expect(confirm).toHaveBeenCalled();
      expect(invoke.mock.calls.some((call) => call[0] === "save_emergency_kit")).toBe(true);
    });
    expect(await screen.findByText(/cloud-synced folder/)).toBeTruthy();

    await user.click(screen.getByRole("button", { name: "Delete saved Emergency Kit file" }));
    await waitFor(() => {
      expect(invoke.mock.calls.some((call) => call[0] === "delete_emergency_kit")).toBe(true);
    });
  });
});
