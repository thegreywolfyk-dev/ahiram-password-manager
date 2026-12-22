import { expect, it } from "vitest";
import { groupOf } from "./groups";

const at = (url: string, tags: string[] = [], title = "x") => groupOf({ url, tags, title });

it("puts logins in a group by their address, and by a tag when there is one", () => {
  expect(at("https://www.amazon.co.uk/ap/signin")).toBe("Shopping");
  expect(at("https://dash.cloudflare.com/login")).toBe("Tech");
  expect(at("https://accounts.google.com/")).toBe("Tech");
  expect(at("https://mail.google.com/")).toBe("Email");
  expect(at("github.com")).toBe("Tech");
  expect(at("https://online.some-bank.example")).toBe("Money");
  expect(at("https://portal.agency.gov.sa/login")).toBe("Government");
  expect(at("https://something.example")).toBe("Other");
  expect(at("https://something.example", ["shopping"])).toBe("Shopping");
  expect(at("", [], "Netflix")).toBe("Entertainment");
  expect(at("", [], "")).toBe("Other");
  expect(at("android://abc@com.spotify.music/")).toBe("Entertainment");
});
