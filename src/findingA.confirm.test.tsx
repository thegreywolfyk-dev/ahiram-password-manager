import { cleanup, render, screen, waitFor } from "@testing-library/react";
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

function delayedNo() {
  return new Promise<boolean>((resolve) => {
    window.setTimeout(() => resolve(false), 25);
  });
}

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

const health = {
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

describe("A delayed Cancel stops every confirmation", () => {
  beforeEach(() => {
    (window as unknown as { __TAURI_INTERNALS__: object }).__TAURI_INTERNALS__ = {};
    invoke.mockReset();
    openDialog.mockReset();
    saveDialog.mockReset();
    confirmDialog.mockReset();
    confirmDialog.mockImplementation(() => delayedNo());
  });

  afterEach(() => {
    cleanup();
    delete (window as unknown as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__;
  });

  it("does not restore from the first-run screen when Cancel arrives later", async () => {
    const user = userEvent.setup();
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "vault_status") return { ...unlocked, initialized: false, locked: true };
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

  it("does not restore from Settings when Cancel arrives later", async () => {
    const user = userEvent.setup();
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "vault_status") return unlocked;
      if (cmd === "list_items") return [];
      if (cmd === "list_tags") return [];
      if (cmd === "get_settings") return settings;
      if (cmd === "backup_health") return health;
      if (cmd === "list_backups") return [];
      if (cmd === "touch_activity") return undefined;
      throw new Error(`unexpected ${cmd}`);
    });
    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Settings / Backup" }));
    await user.click(await screen.findByRole("button", { name: "Restore backup…" }));
    await waitFor(() => expect(confirmDialog).toHaveBeenCalled());
    await new Promise((resolve) => window.setTimeout(resolve, 40));
    expect(openDialog).not.toHaveBeenCalled();
    expect(invoke.mock.calls.some((call) => call[0] === "restore_from_backup")).toBe(false);
  });

  it("does not delete an item when Cancel arrives later", async () => {
    const user = userEvent.setup();
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "vault_status") return unlocked;
      if (cmd === "list_items") {
        return [{ id: "item-1", category: "login", favorite: false, title: "Demo Login", subtitle: "demo-user", url: "https://example.test", tags: [], updated_at: 1, has_totp: false }];
      }
      if (cmd === "list_tags") return [];
      if (cmd === "get_settings") return settings;
      if (cmd === "backup_health") return health;
      if (cmd === "get_item_detail") {
        return {
          id: "item-1", category: "login", favorite: false, created_at: 1, updated_at: 1,
          title: "Demo Login", username: "demo-user", url: "https://example.test", notes: "", tags: [],
          cardholder: "", card_expiry: "", has_password: true, has_totp: false, has_card_number: false,
          has_card_cvv: false, has_card_pin: false, has_api_key: false, has_api_secret: false, has_license_key: false,
        };
      }
      if (cmd === "touch_activity") return undefined;
      if (cmd === "delete_item") return undefined;
      throw new Error(`unexpected ${cmd}`);
    });
    render(<App />);
    expect(await screen.findByText("Demo Login")).toBeTruthy();
    await user.click(await screen.findByRole("button", { name: "Delete" }));
    await waitFor(() => expect(confirmDialog).toHaveBeenCalled());
    await new Promise((resolve) => window.setTimeout(resolve, 40));
    expect(invoke.mock.calls.some((call) => call[0] === "delete_item")).toBe(false);
  });

  it("does not export a plain CSV when Cancel arrives later", async () => {
    const user = userEvent.setup();
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "vault_status") return unlocked;
      if (cmd === "list_items") return [];
      if (cmd === "list_tags") return [];
      if (cmd === "get_settings") return settings;
      if (cmd === "backup_health") return health;
      if (cmd === "list_backups") return [];
      if (cmd === "touch_activity") return undefined;
      if (cmd === "export_plaintext_csv") return { path: "x.csv", encrypted: false, warning: "plain" };
      throw new Error(`unexpected ${cmd}`);
    });
    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Settings / Backup" }));
    await user.click(await screen.findByRole("button", { name: "Export plain CSV" }));
    await waitFor(() => expect(confirmDialog).toHaveBeenCalled());
    await new Promise((resolve) => window.setTimeout(resolve, 40));
    expect(saveDialog).not.toHaveBeenCalled();
    expect(invoke.mock.calls.some((call) => call[0] === "export_plaintext_csv")).toBe(false);
  });

  it("does not delete the plaintext CSV when Cancel arrives later", async () => {
    const user = userEvent.setup();
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "vault_status") return unlocked;
      if (cmd === "list_items") return [];
      if (cmd === "list_tags") return [];
      if (cmd === "get_settings") return settings;
      if (cmd === "backup_health") return health;
      if (cmd === "preview_sample_import") {
        return {
          import_id: "imp-1",
          format: "chrome_edge",
          total: 1,
          importable: 1,
          skipped: 0,
          duplicates: [],
          sample_titles: ["Demo"],
          source_path: "C:\\Temp\\made-up.csv",
        };
      }
      if (cmd === "commit_import") {
        return {
          imported: 1,
          skipped: 0,
          overwritten: 0,
          source_path: "C:\\Temp\\made-up.csv",
          plaintext_csv_warning: "Delete the CSV.",
        };
      }
      if (cmd === "touch_activity") return undefined;
      if (cmd === "delete_import_csv") return undefined;
      throw new Error(`unexpected ${cmd}`);
    });
    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Import" }));
    await user.click(await screen.findByRole("button", { name: "Preview sample CSV" }));
    await user.click(await screen.findByRole("button", { name: "Import into vault" }));
    await user.click(await screen.findByRole("button", { name: "Delete CSV file" }));
    await waitFor(() => expect(confirmDialog).toHaveBeenCalled());
    await new Promise((resolve) => window.setTimeout(resolve, 40));
    expect(invoke.mock.calls.some((call) => call[0] === "delete_import_csv")).toBe(false);
  });
});
