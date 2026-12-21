import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import tauriConf from "../src-tauri/tauri.conf.json";

const styles = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "styles.css"), "utf8");

const invoke = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => invoke(cmd, args),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async () => () => undefined,
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: async () => "C:\\Backups\\strongbox-backup-1.db",
  save: async () => null,
  confirm: async () => true,
}));

const os = {
  os_name: "Windows", build_number: 20348, windows_11_or_newer: false, windows_10_or_newer: true,
  mica_supported: false, capture_exclusion_supported: true, capture_exclusion_active: false,
  hello_hardware_note: "", notice: "",
};

function status(initialized: boolean, locked: boolean) {
  return {
    initialized, locked, vault_id: initialized ? "A3-TEST01" : null,
    hello_available: false, hello_enabled: false, hello_requires_master_password: false,
    data_dir: "C:\\Temp\\vault", test_version_banner: true,
    test_version_banner_text: "Test version: don't store real passwords",
    os,
  };
}

function expectScrollableCenterScreen() {
  const frame = document.querySelector(".app-frame");
  const center = document.querySelector(".app-frame > .center-screen") as HTMLElement | null;
  expect(frame).toBeTruthy();
  expect(center).toBeTruthy();
  const overflowY = getComputedStyle(center!).overflowY;
  expect(["auto", "scroll"]).toContain(overflowY);
  expect(getComputedStyle(center!).overflowY).not.toBe("hidden");
}

describe("Tall setup, unlock, Emergency Kit, and restore pages can scroll", () => {
  beforeEach(() => {
    (window as unknown as { __TAURI_INTERNALS__: object }).__TAURI_INTERNALS__ = {};
    invoke.mockReset();
    const style = document.createElement("style");
    style.setAttribute("data-test-styles", "true");
    style.textContent = styles;
    document.head.appendChild(style);
  });

  afterEach(() => {
    cleanup();
    document.querySelectorAll("style[data-test-styles]").forEach((node) => node.remove());
    delete (window as unknown as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__;
  });

  it("lets the setup page scroll when the window is short", async () => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "vault_status") return status(false, true);
      if (cmd === "password_strength") {
        return { score: 4, label: "Excellent", accepted: true, message: "Strong enough", entropy_bits: 80 };
      }
      throw new Error(`unexpected ${cmd}`);
    });
    render(<App />);
    expect(await screen.findByRole("heading", { name: "Create your vault" })).toBeTruthy();
    expectScrollableCenterScreen();
  });

  it("lets the Emergency Kit page scroll so its buttons stay reachable", async () => {
    const user = userEvent.setup();
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "vault_status") return status(false, true);
      if (cmd === "password_strength") {
        return { score: 4, label: "Excellent", accepted: true, message: "Strong enough", entropy_bits: 80 };
      }
      if (cmd === "create_vault") {
        return { secret_key: "A3-TESTKEY-TESTKEY-TESTK-TESTK-TESTK-TESTK", vault_id: "A3-TEST01" };
      }
      throw new Error(`unexpected ${cmd}`);
    });
    render(<App />);
    expect(await screen.findByRole("heading", { name: "Create your vault" })).toBeTruthy();
    await user.type(screen.getByLabelText("Master Password"), "MasterPassword-TEST");
    await user.type(screen.getByLabelText("Confirm Master Password"), "MasterPassword-TEST");
    await user.click(screen.getByRole("button", { name: "Create vault" }));
    expect(await screen.findByRole("heading", { name: "Save your Secret Key" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Save Emergency Kit" })).toBeTruthy();
    expectScrollableCenterScreen();
  });

  it("lets the unlock page scroll when the window is short", async () => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "vault_status") return status(true, true);
      if (cmd === "stored_secret_key_available") return true;
      throw new Error(`unexpected ${cmd}`);
    });
    render(<App />);
    expect(await screen.findByRole("heading", { name: "Unlock vault" })).toBeTruthy();
    expectScrollableCenterScreen();
  });

  it("lets the restore page scroll when the window is short", async () => {
    const user = userEvent.setup();
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "vault_status") return status(true, true);
      if (cmd === "stored_secret_key_available") return true;
      throw new Error(`unexpected ${cmd}`);
    });
    render(<App />);
    expect(await screen.findByRole("heading", { name: "Unlock vault" })).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "Restore from backup" }));
    expect(await screen.findByRole("heading", { name: "Restore from backup" })).toBeTruthy();
    expectScrollableCenterScreen();
  });

  it("keeps the configured opening window within a 720px laptop screen", () => {
    const windowConfig = tauriConf.app.windows[0];
    expect(windowConfig.height).toBeLessThanOrEqual(720);
    expect(windowConfig.width).toBeLessThanOrEqual(1280);
  });
});
