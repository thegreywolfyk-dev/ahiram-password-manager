// Makes the folder for the Chrome Web Store from extension/. The store gives its copy its own address, so "key" stays out.
import fs from "node:fs";
const out = process.argv[2];
if (!out) throw new Error("Usage: node scripts/store-package.mjs <empty folder>");
fs.cpSync("extension", out, { recursive: true });
const { key, ...manifest } = JSON.parse(fs.readFileSync("extension/manifest.json", "utf8"));
if (!key) throw new Error("extension/manifest.json has no key any more");
if (manifest.version !== JSON.parse(fs.readFileSync("package.json", "utf8")).version) throw new Error("The extension and the app have different versions");
if (manifest.description.length > 132) throw new Error("The store allows 132 characters for the description");
fs.writeFileSync(out + "/manifest.json", JSON.stringify(manifest, null, 2) + "\n");
console.log(manifest.name, manifest.version, fs.readdirSync(out).join(", "));
