import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";

type InvokeArgs = Record<string, unknown> | undefined;

const invoke = vi.fn();
const openDialog = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: InvokeArgs) => invoke(cmd, args),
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

const unlockedStatus = {
  initialized: true,
  locked: false,
  vault_id: "A3-TEST01",
  hello_available: false,
  hello_enabled: false,
  hello_requires_master_password: false,
  data_dir: "C:\\Temp\\strongbox-new-pc",
  test_version_banner: true,
  test_version_banner_text: "Test version: don't store real passwords",
  os: {
    os_name: "Windows 10 or Server (build 20348)",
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

describe("Finding 1 restore through the real screens", () => {
  beforeEach(() => {
    (window as unknown as { __TAURI_INTERNALS__: object }).__TAURI_INTERNALS__ = {};
    invoke.mockReset();
    openDialog.mockReset();
  });

  afterEach(() => {
    cleanup();
    delete (window as unknown as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__;
  });

  it("restores from the first-run screen with Secret Key and Master Password, then unlocks from the saved key", async () => {
    const user = userEvent.setup();
    let initialized = false;
    let locked = true;
    let storedKey = false;

    invoke.mockImplementation(async (cmd: string, args?: InvokeArgs) => {
      if (cmd === "vault_status") {
        return { ...unlockedStatus, initialized, locked };
      }
      if (cmd === "stored_secret_key_available") return storedKey;
      if (cmd === "restore_from_backup") {
        expect(args?.path).toBe("C:\\Backups\\strongbox-backup-1.db");
        expect(args?.masterPassword).toBe("MasterPassword-TEST");
        expect(args?.secretKey).toBe("A3-TESTKEY-TESTKEY-TESTK-TESTK-TESTK-TESTK");
        initialized = true;
        locked = false;
        storedKey = true;
        return { ...unlockedStatus, initialized: true, locked: false };
      }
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
        return {
          newest_backup_at: null,
          newest_age_days: null,
          stale: true,
          primary_missing: false,
          secondary_configured: false,
          secondary_missing: false,
          secondary_reminder: false,
          pending_verify: false,
          warnings: [],
        };
      }
      if (cmd === "touch_activity") return undefined;
      throw new Error(`unexpected command ${cmd}`);
    });

    openDialog.mockResolvedValue("C:\\Backups\\strongbox-backup-1.db");
    confirmDialog.mockResolvedValue(true);

    render(<App />);
    expect(await screen.findByRole("heading", { name: "Create your vault" })).toBeTruthy();
    expect(screen.getByText("Test version: don't store real passwords")).toBeTruthy();

    await user.click(screen.getByRole("button", { name: "Restore from backup" }));
    expect(await screen.findByRole("heading", { name: "Restore from backup" })).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Choose backup file" }));
    await user.type(screen.getByLabelText("Secret Key"), "A3-TESTKEY-TESTKEY-TESTK-TESTK-TESTK-TESTK");
    await user.type(screen.getByLabelText("Master Password"), "MasterPassword-TEST");
    await user.click(screen.getByRole("button", { name: "Restore vault" }));

    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith(
        "restore_from_backup",
        expect.objectContaining({
          path: "C:\\Backups\\strongbox-backup-1.db",
          masterPassword: "MasterPassword-TEST",
          secretKey: "A3-TESTKEY-TESTKEY-TESTK-TESTK-TESTK-TESTK",
        }),
      );
    });
    expect(await screen.findByRole("heading", { name: "All Items" })).toBeTruthy();
  });

  it("offers Use a different Secret Key on the unlock screen when a key is already saved", async () => {
    const user = userEvent.setup();
    invoke.mockImplementation(async (cmd: string, args?: InvokeArgs) => {
      if (cmd === "vault_status") {
        return { ...unlockedStatus, initialized: true, locked: true };
      }
      if (cmd === "stored_secret_key_available") return true;
      if (cmd === "unlock_vault") {
        expect(args?.secretKey).toBe("A3-REALKEY-REALKEY-REALK-REALK-REALK-REALK");
        return { ...unlockedStatus, locked: false };
      }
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
        return {
          newest_backup_at: 1,
          newest_age_days: 0,
          stale: false,
          primary_missing: false,
          secondary_configured: false,
          secondary_missing: false,
          secondary_reminder: false,
          pending_verify: false,
          warnings: [],
        };
      }
      if (cmd === "touch_activity") return undefined;
      throw new Error(`unexpected command ${cmd}`);
    });

    render(<App />);
    expect(await screen.findByRole("heading", { name: "Unlock vault" })).toBeTruthy();
    expect(screen.queryByLabelText("Secret Key")).toBeNull();
    await user.click(screen.getByRole("button", { name: "Use a different Secret Key" }));
    await user.type(screen.getByLabelText("Secret Key"), "A3-REALKEY-REALKEY-REALK-REALK-REALK-REALK");
    await user.type(screen.getByLabelText("Master Password"), "MasterPassword-TEST");
    await user.click(screen.getByRole("button", { name: "Unlock" }));
    await waitFor(() => {
      expect(invoke).toHaveBeenCalledWith(
        "unlock_vault",
        expect.objectContaining({
          masterPassword: "MasterPassword-TEST",
          secretKey: "A3-REALKEY-REALKEY-REALK-REALK-REALK-REALK",
        }),
      );
    });
  });
});
