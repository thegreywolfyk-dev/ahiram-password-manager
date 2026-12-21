import { cleanup, render, screen } from "@testing-library/react";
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

describe("Finding 7 main-screen backup warnings", () => {
  beforeEach(() => {
    (window as unknown as { __TAURI_INTERNALS__: object }).__TAURI_INTERNALS__ = {};
    invoke.mockReset();
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "vault_status") {
        return {
          initialized: true, locked: false, vault_id: "A3-TEST01",
          hello_available: false, hello_enabled: false, hello_requires_master_password: false,
          data_dir: "C:\\Temp\\vault", test_version_banner: true,
          test_version_banner_text: "Test version: don't store real passwords",
          os: { os_name: "Windows", build_number: 20348, windows_11_or_newer: false, windows_10_or_newer: true, mica_supported: false, capture_exclusion_supported: true, capture_exclusion_active: false, hello_hardware_note: "", notice: "" },
        };
      }
      if (cmd === "list_items") return [];
      if (cmd === "list_tags") return [];
      if (cmd === "get_settings") {
        return {
          auto_lock_minutes: 5, clipboard_clear_seconds: 30, quick_search_shortcut: "Ctrl+Shift+Space",
          hello_enabled: false, backup_keep: 14, backup_primary_dir: "", backup_secondary_dir: "E:\\Offline",
          totp_enabled: false, last_secondary_backup_at: 0, last_secondary_reminder_at: 0, pending_backup_verify: "",
        };
      }
      if (cmd === "backup_health") {
        return {
          newest_backup_at: 1, newest_age_days: 5, stale: true, primary_missing: false,
          secondary_configured: true, secondary_missing: true, secondary_reminder: true, pending_verify: false,
          warnings: [
            "Secondary backup drive is missing or unplugged.",
            "The newest encrypted backup is more than 3 days old, or no backup exists yet.",
            "Monthly reminder: update the secondary unplugged backup drive.",
            "Last backup error: Backup folder is missing or the drive is unplugged",
          ],
        };
      }
      if (cmd === "touch_activity") return undefined;
      throw new Error(`unexpected ${cmd}`);
    });
  });

  afterEach(() => {
    cleanup();
    delete (window as unknown as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__;
  });

  it("shows USB, stale, monthly, and backup-error warnings on the main vault screen", async () => {
    render(<App />);
    expect(await screen.findByText("Secondary backup drive is missing or unplugged.")).toBeTruthy();
    expect(screen.getByText("The newest encrypted backup is more than 3 days old, or no backup exists yet.")).toBeTruthy();
    expect(screen.getByText("Monthly reminder: update the secondary unplugged backup drive.")).toBeTruthy();
    expect(screen.getByText("Last backup error: Backup folder is missing or the drive is unplugged")).toBeTruthy();
    expect(screen.queryByRole("heading", { name: "Settings, Backups & Export" })).toBeNull();
    const banner = screen.getByText("Test version: don't store real passwords");
    const warnings = document.querySelector(".backup-warnings");
    const shell = document.querySelector(".app-shell");
    expect(warnings).toBeTruthy();
    expect(shell?.contains(warnings)).toBe(false);
    expect(banner.compareDocumentPosition(warnings!)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
    expect(warnings!.compareDocumentPosition(shell!)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
  });
});
