import type { ItemSummary } from "./types";

/** The name in an address: "cloudflare" for dash.cloudflare.com, "shop" for www.shop.co.uk. */
function siteWord(url: string): string {
  try {
    const parts = new URL(url.includes("://") ? url : `https://${url}`).hostname.split(".");
    const at = parts.length > 2 && parts[parts.length - 1].length === 2 && parts[parts.length - 2].length <= 3 ? 3 : 2;
    return parts[parts.length - at] ?? "";
  } catch { return ""; }
}

/** Orders the logins by how well they fit the file, and says which one it must be when only one fits best. */
export function accountsFor(about: string, logins: ItemSummary[]): { sorted: ItemSummary[]; sure: ItemSummary | null } {
  // Google's own file never says "Google".
  const text = `${about} ${/somewhere safe but accessible/i.test(about) ? "google" : ""}`.toLowerCase();
  const has = (word: string, min: number) => word.length >= min && text.includes(word.toLowerCase());
  const score = (login: ItemSummary) => {
    const user = login.subtitle === login.url ? "" : login.subtitle;
    const site = has(siteWord(login.url), 3) || login.title.split(/\W+/).some((word) => has(word, 4)) ? 4 : 0;
    return site + (has(user, 4) ? 2 : has(user.split("@")[0], 4) ? 1 : 0);
  };
  const scored = logins.map((login) => ({ login, points: score(login) })).sort((a, b) => b.points - a.points || a.login.title.localeCompare(b.login.title));
  const sure = scored[0]?.points > 0 && scored[0].points > (scored[1]?.points ?? 0) ? scored[0].login : null;
  return { sorted: scored.map((s) => s.login), sure };
}

export interface BackupCode { code: string; used: boolean }
const USED = "used ";
export const readCodes = (text: string): BackupCode[] => text.split("\n").map((line) => line.trim()).filter(Boolean)
  .map((line) => line.startsWith(USED) ? { code: line.slice(USED.length).trim(), used: true } : { code: line, used: false });
export const writeCodes = (codes: BackupCode[]) => codes.map(({ code, used }) => (used ? USED : "") + code).join("\n");
