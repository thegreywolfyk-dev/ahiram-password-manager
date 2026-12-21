import { cleanup, render, screen } from "@testing-library/react";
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

const NOTES = "recovery-one\nrecovery-two\nrecovery-three";

describe("B edit clicks do not wipe secrets", () => {
  beforeEach(() => {
    (window as unknown as { __TAURI_INTERNALS__: object }).__TAURI_INTERNALS__ = {};
    invoke.mockReset();
    invoke.mockImplementation(async (cmd: string, args?: Record<string, unknown>) => {
      if (cmd === "vault_status") {
        return {
          initialized: true, locked: false, vault_id: "A3-TEST01",
          hello_available: false, hello_enabled: false, hello_requires_master_password: false,
          data_dir: "C:\\Temp\\vault", test_version_banner: true,
          test_version_banner_text: "Test version: don't store real passwords",
          os: { os_name: "Windows", build_number: 20348, windows_11_or_newer: false, windows_10_or_newer: true, mica_supported: false, capture_exclusion_supported: true, capture_exclusion_active: false, hello_hardware_note: "", notice: "" },
        };
      }
      if (cmd === "list_items") return [{ id: "item-1", category: "login", favorite: false, title: "Demo Login", subtitle: "demo-user", url: "https://example.test", tags: [], updated_at: 1, has_totp: false }];
      if (cmd === "list_tags") return [];
      if (cmd === "get_settings") {
        return { auto_lock_minutes: 5, clipboard_clear_seconds: 30, quick_search_shortcut: "Ctrl+Shift+Space", hello_enabled: false, backup_keep: 14, backup_primary_dir: "", backup_secondary_dir: "", totp_enabled: false, last_secondary_backup_at: 0, last_secondary_reminder_at: 0, pending_backup_verify: "" };
      }
      if (cmd === "backup_health") {
        return { newest_backup_at: 1, newest_age_days: 0, stale: false, primary_missing: false, secondary_configured: false, secondary_missing: false, secondary_reminder: false, pending_verify: false, warnings: [] };
      }
      if (cmd === "get_item_detail") {
        return { id: "item-1", category: "login", favorite: false, created_at: 1, updated_at: 1, title: "Demo Login", username: "demo-user", url: "https://example.test", notes: "", tags: [], cardholder: "", card_expiry: "", has_password: true, has_totp: false, has_card_number: false, has_card_cvv: false, has_card_pin: false, has_api_key: false, has_api_secret: false, has_license_key: false };
      }
      if (cmd === "get_item_for_edit") {
        return { id: "item-1", category: "login", favorite: false, created_at: 1, updated_at: 1, title: "Demo Login", username: "demo-user", url: "https://example.test", tags: [], cardholder: "", card_expiry: "", has_password: true, has_notes: true, has_totp: false, has_card_number: false, has_card_cvv: false, has_card_pin: false, has_api_key: false, has_api_secret: false, has_license_key: false };
      }
      if (cmd === "reveal_secret") {
        if (args?.field === "notes") return NOTES;
        return "Made-up-Edit-Password-12!";
      }
      if (cmd === "save_item_edit") {
        return { id: "item-1", category: "login", favorite: false, created_at: 1, updated_at: 2, title: "Demo Login", username: "demo-user", url: "https://example.test", notes: "", tags: [], cardholder: "", card_expiry: "", has_password: true, has_totp: false, has_card_number: false, has_card_cvv: false, has_card_pin: false, has_api_key: false, has_api_secret: false, has_license_key: false };
      }
      if (cmd === "touch_activity") return undefined;
      throw new Error(`unexpected ${cmd}`);
    });
  });

  afterEach(() => {
    cleanup();
    delete (window as unknown as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__;
  });

  it("does not Replace when the Password name or revealed text is clicked", async () => {
    const user = userEvent.setup();
    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Edit" }));
    await user.click(await screen.findByText("Password"));
    expect(screen.getAllByText("unchanged").length).toBeGreaterThan(0);
    expect(screen.queryByDisplayValue("Made-up-Edit-Password-12!")).toBeNull();
    await user.click(screen.getAllByRole("button", { name: "Reveal" })[0]);
    const revealed = await screen.findByText("Made-up-Edit-Password-12!");
    await user.click(revealed);
    expect(screen.getAllByText("unchanged").length).toBeGreaterThan(0);
    await user.click(screen.getByRole("button", { name: "Save" }));
    const saveCall = invoke.mock.calls.find((call) => call[0] === "save_item_edit");
    expect(saveCall?.[1]?.secrets).toEqual({});
  });

  it("keeps multi-line notes after Reveal and save", async () => {
    const user = userEvent.setup();
    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Edit" }));
    const notesReveal = screen.getAllByRole("button", { name: "Reveal" }).at(-1)!;
    await user.click(notesReveal);
    const box = await screen.findByRole("textbox", { name: "" }).catch(() => null);
    const notesBox = document.querySelector("textarea");
    expect(notesBox).toBeTruthy();
    expect(notesBox?.value).toBe(NOTES);
    expect(box === null || notesBox).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Save" }));
    const saveCall = invoke.mock.calls.find((call) => call[0] === "save_item_edit");
    expect(saveCall?.[1]?.secrets).toEqual({ notes: NOTES });
  });
});
