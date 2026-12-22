import { expect, it } from "vitest";
import { groupOf } from "./groups";

const at = (url: string, group = "", title = "x") => groupOf({ url, group, title });

it("puts logins in a group by their address, unless the person chose one", () => {
  expect(at("https://www.amazon.co.uk/ap/signin")).toBe("Shopping");
  expect(at("https://dash.cloudflare.com/login")).toBe("Tech");
  expect(at("https://accounts.google.com/")).toBe("Tech");
  expect(at("https://mail.google.com/")).toBe("Email");
  expect(at("github.com")).toBe("Tech");
  expect(at("https://online.some-bank.example")).toBe("Money");
  expect(at("https://portal.agency.gov.sa/login")).toBe("Government");
  expect(at("https://something.example")).toBe("Other");
  expect(at("https://www.amazon.com", "My shop")).toBe("My shop");
  expect(at("", "", "Netflix")).toBe("Entertainment");
  expect(at("", "", "")).toBe("Other");
  expect(at("android://abc@com.spotify.music/")).toBe("Entertainment");
});
