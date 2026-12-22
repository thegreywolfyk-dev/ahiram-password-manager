import { expect, it } from "vitest";
import { accountsFor, readCodes, writeCodes } from "./codes";
import type { ItemSummary } from "./types";

const login = (id: string, title: string, subtitle: string, url: string): ItemSummary => ({ id, category: "login", favorite: false, title, subtitle, url, tags: [], updated_at: 0, has_totp: false });
const logins = [
  login("cf1", "dash.cloudflare.com", "ada@example.com", "https://dash.cloudflare.com"),
  login("cf2", "dash.cloudflare.com", "work@example.com", "https://dash.cloudflare.com"),
  login("gh", "GitHub", "ada", "https://github.com/login"),
  login("g", "accounts.google.com", "ada.lovelace@gmail.com", "https://accounts.google.com"),
];

it("finds the account a codes file belongs to, and never guesses between two", () => {
  expect(accountsFor("github-recovery-codes", logins).sure?.id).toBe("gh");
  expect(accountsFor("cloudflare codes for work@example.com", logins).sure?.id).toBe("cf2");
  expect(accountsFor("Backup-codes-ada.lovelace Keep these somewhere safe but accessible.", logins).sure?.id).toBe("g");
  const two = accountsFor("cloudflare_backup_codes", logins);
  expect(two.sure).toBeNull();
  expect(two.sorted.slice(0, 2).map((l) => l.id).sort()).toEqual(["cf1", "cf2"]);
  expect(accountsFor("codes", logins).sure).toBeNull();
});

it("keeps track of used codes", () => {
  const codes = readCodes("aaaa-1111\nused bbbb-2222\n\n 1234 5678 ");
  expect(codes).toEqual([{ code: "aaaa-1111", used: false }, { code: "bbbb-2222", used: true }, { code: "1234 5678", used: false }]);
  expect(writeCodes(codes)).toBe("aaaa-1111\nused bbbb-2222\n1234 5678");
});
