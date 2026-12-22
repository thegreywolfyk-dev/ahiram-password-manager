import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import App from "./App";

const phrase = "abacus-abdomen-abdominal-abide-abiding-ability";
vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (cmd: string) => {
    if (cmd === "generate_diceware") return phrase;
    if (cmd === "password_strength") return { score: 4, label: "Excellent", accepted: true, message: "" };
    if (cmd === "vault_status") return { initialized: false, locked: true, vault_id: null, data_dir: "C:\\Temp\\vault", test_version_banner: true, test_version_banner_text: "Test version", os: { notice: "" } };
    return null;
  },
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => undefined }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: async () => null, save: async () => null, confirm: async () => true }));

beforeEach(() => { (window as unknown as { __TAURI_INTERNALS__: object }).__TAURI_INTERNALS__ = {}; });
afterEach(cleanup);

const box = (label: string) => screen.getByLabelText(label) as HTMLInputElement;

it("a typed Master Password can still be shown after moving to the confirm box", async () => {
  const user = userEvent.setup();
  render(<App />);
  await user.type(await screen.findByLabelText("Master Password"), "Made-up-First-1");
  await user.type(box("Confirm Master Password"), "Made-up-Other-2");
  expect(box("Master Password").type).toBe("password");
  await user.click(screen.getByRole("button", { name: "Show Master Password" }));
  expect(box("Master Password").type).toBe("text");
  expect(box("Confirm Master Password").type).toBe("text");
  expect(box("Master Password").value).toBe("Made-up-First-1");
  await user.click(screen.getByRole("button", { name: "Hide Master Password" }));
  expect(box("Master Password").type).toBe("password");
});

it("a generated passphrase is shown, so it can be written down", async () => {
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Generate 6-word passphrase" }));
  expect(box("Master Password").value).toBe(phrase);
  expect(box("Master Password").type).toBe("text");
});
