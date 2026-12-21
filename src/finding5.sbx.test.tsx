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
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: (...args: unknown[]) => openDialog(...args),
  save: async () => null,
  confirm: async () => true,
}));

describe("Finding 5 restore accepts .sbx", () => {
  beforeEach(() => {
    (window as unknown as { __TAURI_INTERNALS__: object }).__TAURI_INTERNALS__ = {};
    invoke.mockReset();
    openDialog.mockReset();
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "vault_status") {
        return {
          initialized: false,
          locked: true,
          vault_id: null,
          hello_available: false,
          hello_enabled: false,
          hello_requires_master_password: false,
          data_dir: "C:\\Temp\\new-pc",
          test_version_banner: true,
          test_version_banner_text: "Test version: don't store real passwords",
          os: { os_name: "Windows", build_number: 20348, windows_11_or_newer: false, windows_10_or_newer: true, mica_supported: false, capture_exclusion_supported: true, capture_exclusion_active: false, hello_hardware_note: "", notice: "" },
        };
      }
      throw new Error(`unexpected ${cmd}`);
    });
  });

  afterEach(() => {
    cleanup();
    delete (window as unknown as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__;
  });

  it("offers .sbx files on the first-run restore screen", async () => {
    const user = userEvent.setup();
    openDialog.mockResolvedValue("C:\\Backups\\vault-export.sbx");
    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Restore from backup" }));
    expect(await screen.findByText(/\.sbx encrypted export/i)).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Choose backup file" }));
    expect(openDialog).toHaveBeenCalledWith(expect.objectContaining({
      filters: [expect.objectContaining({ extensions: ["db", "sbx"] })],
    }));
    expect(await screen.findByText("C:\\Backups\\vault-export.sbx")).toBeTruthy();
  });
});
