#!/usr/bin/env node
// Confirms that a built ModForge program is a production build: no rehearsal code, and the production update key.
//   node scripts/check-build.mjs target/release/modforge.exe
import { readFileSync } from "node:fs";
const file = process.argv[2];
const die = (m) => { console.error("check-build: " + m); process.exit(1); };
if (!file) die("give the program file");
const b = readFileSync(file);
for (const s of ["modforge-rehearsal", "127.0.0.1:47820", "MODFORGE_TEST_"]) if (b.includes(s)) die(`found "${s}": this is a rehearsal build`);
const { pubkey, endpoints, dangerousInsecureTransportProtocol } = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8")).plugins.updater;
if (dangerousInsecureTransportProtocol) die("the configuration allows insecure updates");
if (!b.includes(pubkey)) die("the production public key is not in the program");
if (!endpoints.every((e) => e.startsWith("https://github.com/Frontline-Systems/Mod-Forge/"))) die("unexpected update address");
console.log("production build OK: no rehearsal code, production update key");
