import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import App from "./App";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => invoke(cmd, args),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => undefined }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: async () => null, save: async () => null, confirm: async () => true }));

const has = { has_password: true, has_notes: false, has_totp: false, has_card_number: false, has_card_cvv: false, has_card_pin: false, has_api_key: false, has_api_secret: false, has_license_key: false };
let item = { id: "item-1", category: "login", favorite: false, created_at: 1, updated_at: 1, title: "Demo Login", username: "old-user", url: "https://example.test", notes: "", tags: ["work"], cardholder: "", card_expiry: "" };

beforeEach(() => {
  (window as unknown as { __TAURI_INTERNALS__: object }).__TAURI_INTERNALS__ = {};
  item = { ...item, username: "old-user", tags: ["work"] };
  invoke.mockReset();
  invoke.mockImplementation(async (cmd: string, args?: Record<string, unknown>) => {
    switch (cmd) {
      case "vault_status":
        return {
          initialized: true, locked: false, vault_id: "A3-TEST01", hello_available: false, hello_enabled: false, hello_requires_master_password: false,
          data_dir: "C:\\Temp\\vault", test_version_banner: true, test_version_banner_text: "Test version: don't store real passwords",
          os: { os_name: "Windows", build_number: 19045, windows_11_or_newer: false, windows_10_or_newer: true, mica_supported: false, capture_exclusion_supported: true, capture_exclusion_active: false, hello_hardware_note: "", notice: "" },
        };
      case "list_items":
        return [{ id: item.id, category: "login", favorite: false, title: item.title, subtitle: "row", url: item.url, tags: item.tags, updated_at: 1, has_totp: false }];
      case "list_tags": return item.tags;
      case "list_backups": return [];
      case "get_settings":
        return { auto_lock_minutes: 5, clipboard_clear_seconds: 30, quick_search_shortcut: "Ctrl+Shift+Space", hello_enabled: false, backup_keep: 14, backup_primary_dir: "", backup_secondary_dir: "", totp_enabled: false, last_secondary_backup_at: 0, last_secondary_reminder_at: 0, pending_backup_verify: "" };
      case "backup_health":
        return { newest_backup_at: 1, newest_age_days: 0, stale: false, primary_missing: false, secondary_configured: false, secondary_missing: false, secondary_reminder: false, pending_verify: false, warnings: [] };
      case "get_item_detail":
      case "get_item_for_edit": return { ...item, ...has };
      case "save_item_edit":
        item = { ...item, ...(args?.item as typeof item) };
        return { ...item, ...has };
      case "view_emergency_kit":
        return { vault_id: "A3-TEST01", secret_key: "A3-MADE-UP-SECRET-KEY", created_at: "2026-12-21", saved_path: null };
      case "touch_activity": return undefined;
      default: throw new Error(`unexpected ${cmd}`);
    }
  });
});

afterEach(() => {
  cleanup();
  delete (window as unknown as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__;
});

it("lets a second tag be typed, and shows the saved details straight away", async () => {
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Edit" }));
  await user.type(await screen.findByLabelText("Tags (comma separated)"), ", home");
  const username = screen.getByLabelText("Username");
  await user.clear(username);
  await user.type(username, "new-user");
  await user.click(screen.getByRole("button", { name: "Save" }));

  const saved = invoke.mock.calls.find((call) => call[0] === "save_item_edit")?.[1]?.item;
  expect(saved.tags).toEqual(["work", "home"]);
  expect(await screen.findByText("new-user")).toBeTruthy();
  expect(screen.queryByText("old-user")).toBeNull();
});

it("hides the Secret Key again and forgets the typed Master Password", async () => {
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Settings / Backup" }));
  const password = (await screen.findByLabelText("Master Password for Emergency Kit")) as HTMLInputElement;
  await user.type(password, "Violet-Harbor-Cactus-58-TEST");
  await user.click(screen.getByRole("button", { name: "View Emergency Kit" }));
  expect(await screen.findByText("A3-MADE-UP-SECRET-KEY")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Hide Emergency Kit" }));
  await waitFor(() => expect(screen.queryByText("A3-MADE-UP-SECRET-KEY")).toBeNull());
  expect(password.value).toBe("");
});
