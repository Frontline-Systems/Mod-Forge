#!/usr/bin/env node
// Builds the Windows update test kit: two signed test versions and a local feed, to prove an update end to end without
// publishing anything. Run on Windows:  node scripts/rehearsal.mjs <output folder>
//
// The signing keys are made here, used here and deleted here. They are unrelated to the production key, and their private
// halves never leave this process's temporary folder.
import { execFileSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { appendFileSync, copyFileSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const FROM = "1.99.0-alpha.1", TO = "1.99.0-alpha.2", LIE = "1.99.0-alpha.9";
const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const out = resolve(process.argv[2] ?? join(root, "rehearsal-kit"));
const tauri = join(root, "node_modules/@tauri-apps/cli/tauri.js");
const node = (args, opt = {}) => execFileSync(process.execPath, args, { cwd: root, stdio: "inherit", ...opt });
const version = () => JSON.parse(readFileSync(join(root, "package.json"), "utf8")).version;
const tmp = mkdtempSync(join(tmpdir(), "mf-rehearsal-"));
const original = version();

function makeKey(name) {
  const file = join(tmp, name), password = randomBytes(24).toString("hex");
  node([tauri, "signer", "generate", "--ci", "-w", file, "-p", password], { stdio: "ignore" });
  return { file, password, pub: readFileSync(file + ".pub", "utf8").trim() };
}
function sign(key, file, ver) {
  node([tauri, "signer", "sign", "-f", key.file, "--app-version", ver, file], { stdio: "ignore", env: { ...process.env, TAURI_SIGNING_PRIVATE_KEY_PASSWORD: key.password } });
  const sig = readFileSync(file + ".sig", "utf8").trim();
  rmSync(file + ".sig");
  return sig;
}
function build(ver, conf) {
  if (process.env.REHEARSAL_PREBUILT) return join(process.env.REHEARSAL_PREBUILT, `${ver}.exe`); // for testing this script
  node([join(root, "scripts/version.mjs"), "--set", ver]);
  const dir = join(root, "target/release/bundle/nsis");
  rmSync(dir, { recursive: true, force: true });
  node([tauri, "build", "--features", "rehearsal", "--config", conf]);
  const f = readdirSync(dir).find((n) => n.endsWith("-setup.exe") && n.includes(ver));
  if (!f) throw new Error("no installer was built for " + ver);
  const to = join(tmp, `${ver}.exe`);
  copyFileSync(join(dir, f), to);
  return to;
}

try {
  const key = makeKey("test.key"), other = makeKey("other.key");
  const conf = join(tmp, "rehearsal.conf.json");
  writeFileSync(conf, JSON.stringify({
    bundle: { createUpdaterArtifacts: false },
    plugins: { updater: { pubkey: key.pub, dangerousInsecureTransportProtocol: true, endpoints: ["http://127.0.0.1:47820/modforge-rehearsal/stable/latest.json"] } },
  }));
  const first = build(FROM, conf), second = build(TO, conf);

  rmSync(out, { recursive: true, force: true });
  const feed = join(out, "feed");
  mkdirSync(feed, { recursive: true });
  copyFileSync(first, join(out, `1 Install this first - ModForge ${FROM}.exe`));
  copyFileSync(second, join(feed, "update.exe"));
  const good = sign(key, join(feed, "update.exe"), TO), foreign = sign(other, join(feed, "update.exe"), TO);
  copyFileSync(second, join(feed, "tampered.exe"));
  appendFileSync(join(feed, "tampered.exe"), Buffer.from([0]));

  const manifest = (ver, file, signature) => JSON.stringify({
    version: ver, pub_date: new Date().toISOString(), notes: "Test update.\nIf you can read this on the Updates page, release notes work.",
    platforms: { "windows-x86_64": { url: `http://127.0.0.1:47820/modforge-rehearsal/files/${file}.exe`, signature } },
  }, null, 2);
  const put = (scenario, channel, text) => { mkdirSync(join(feed, scenario), { recursive: true }); writeFileSync(join(feed, scenario, channel + ".json"), text); };
  put("genuine", "development", manifest(TO, "update", good));
  put("tampered", "development", manifest(TO, "tampered", good));
  put("wrong-key", "development", manifest(TO, "update", foreign));
  put("wrong-version", "development", manifest(LIE, "update", good));
  put("interrupted", "development", manifest(TO, "broken", good));
  put("dev-on-stable", "stable", manifest(TO, "update", good));

  copyFileSync(join(root, "scripts/windows/feed.ps1"), join(feed, "feed.ps1"));
  writeFileSync(join(out, "2 Start the test feed.cmd"), "@echo off\r\ntitle ModForge update test feed\r\npowershell -NoProfile -ExecutionPolicy Bypass -File \"%~dp0feed\\feed.ps1\"\r\n");
  copyFileSync(join(root, "docs/WINDOWS_TEST_CHECKLIST.md"), join(out, "Windows test checklist.md"));
  writeFileSync(join(out, "versions.json"), JSON.stringify({ from: FROM, to: TO }));
  console.log(`update test kit ready: ${FROM} -> ${TO} in ${out}`);
} finally {
  rmSync(tmp, { recursive: true, force: true });
  if (version() !== original) node([join(root, "scripts/version.mjs"), "--set", original]);
}
