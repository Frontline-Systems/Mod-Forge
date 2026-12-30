#!/usr/bin/env node
// Checks a latest.json before it can reach installed copies. The app applies the same rules (crates/mf-update).
//   node scripts/check-feed.mjs latest.json --tag v2.0.0-alpha.2
import { readFileSync } from "node:fs";
const [file, , tag] = process.argv.slice(2);
const die = (m) => { console.error("check-feed: " + m); process.exit(1); };
if (!file || !tag) die("usage: check-feed.mjs <latest.json> --tag <tag>");
const m = JSON.parse(readFileSync(file, "utf8"));
if (`v${String(m.version).replace(/^v/, "")}` !== tag) die(`the feed says ${m.version} but the release is ${tag}`);
const win = Object.entries(m.platforms ?? {}).filter(([k]) => k.startsWith("windows-x86_64"));
if (!win.length) die("there is no Windows x64 package");
for (const [k, p] of win) {
  if (!String(p.url).startsWith(`https://github.com/Frontline-Systems/Mod-Forge/releases/download/${tag}/`)) die(`${k}: unexpected address ${p.url}`);
  const sig = Buffer.from(String(p.signature ?? ""), "base64").toString("utf8");
  if (!sig.includes("trusted comment:")) die(`${k}: the package is not signed`);
  if (!sig.includes(`version:${tag.slice(1)}`)) die(`${k}: the signature is not bound to ${tag}`);
}
console.log(`feed OK: ${tag}, ${win.map(([k]) => k).join(", ")}`);
