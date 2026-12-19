#!/usr/bin/env node
// Builds the ModForge runtime bundle that ships inside the installer.
//   node scripts/build-runtime.mjs            build + write manifest into src-tauri/resources/runtime
//   node scripts/build-runtime.mjs --verify   re-check the bundle against its manifest (used by CI after the build)
// Fails if the app, Tauri and runtime versions differ, so they can never ship out of step.
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync, rmSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const out = join(root, "src-tauri", "resources", "runtime");
const sha = (b) => createHash("sha256").update(b).digest("hex");
const die = (m) => { console.error("build-runtime: " + m); process.exit(1); };

// ---- version sync
const cargo = readFileSync(join(root, "Cargo.toml"), "utf8").match(/^version\s*=\s*"([^"]+)"/m)?.[1];
const pkg = JSON.parse(readFileSync(join(root, "package.json"), "utf8")).version;
const tauri = JSON.parse(readFileSync(join(root, "src-tauri", "tauri.conf.json"), "utf8")).version;
if (!cargo || cargo !== pkg || cargo !== tauri) die(`version mismatch: Cargo ${cargo}, package.json ${pkg}, tauri.conf.json ${tauri}`);
const version = cargo;
const dynamicCrt = (b) => /vcruntime\d*\.dll|api-ms-win-crt-/i.test(b.toString("latin1"));

if (process.argv.includes("--verify")) {
  const m = JSON.parse(readFileSync(join(out, "manifest.json"), "utf8"));
  if (m.runtimeVersion !== version) die(`bundle is runtime ${m.runtimeVersion}, app is ${version}`);
  if (m.loader) die("a third-party loader is listed in the manifest; ModForge bundles only its own loader");
  for (const f of ["dinput8.dll", "LICENSE-loader.txt", "THIRD_PARTY_NOTICES.txt"]) if (existsSync(join(out, f))) die(f + " must not ship in the runtime bundle");
  if (!m.modforgeLoader) die("the ModForge Loader is not bundled");
  const files = [m.asi, m.modforgeLoader];
  for (const f of files) {
    const b = readFileSync(join(out, f.name));
    if (b.length !== f.size || sha(b) !== f.sha256) die(`${f.name} does not match the manifest`);
  }
  if (process.argv.includes("--require-static-crt") && dynamicCrt(readFileSync(join(out, m.asi.name)))) die("the bundled runtime depends on the dynamic Visual C++ runtime");
  if (process.argv.includes("--require-own-loader") && !m.modforgeLoader) die("the ModForge Loader is required in this build but is not bundled");
  if (m.modforgeLoader && process.argv.includes("--require-static-crt") && dynamicCrt(readFileSync(join(out, m.modforgeLoader.name)))) die("the ModForge Loader depends on the dynamic Visual C++ runtime");
  { const lb = readFileSync(join(out, m.modforgeLoader.name)); for (const needle of ["ModForge Loader", "modforge_runtime.asi", "DirectInput8Create"]) if (!lb.includes(Buffer.from(needle))) die(`the ModForge Loader does not contain "${needle}"; ModForge could not recognise it as its own later`); }
  console.log(`runtime bundle OK: v${m.runtimeVersion}, asi ${m.asi.sha256.slice(0, 12)}…, ModForge Loader bundled (experimental), no third-party loader`);
  process.exit(0);
}

if (process.platform !== "win32" && !process.env.FORCE_RUNTIME_BUILD) {
  console.warn("build-runtime: not Windows; skipping (the runtime is Windows-only). Set FORCE_RUNTIME_BUILD=1 to override.");
  process.exit(0);
}

// ---- compile the ASI
const args = ["build", "--release", "-p", "mf-ingame", "--locked"];
if (process.env.RUNTIME_TARGET) args.push("--target", process.env.RUNTIME_TARGET);
// On MSVC the Rust default links the Visual C++ runtime dynamically (VCRUNTIME140.dll). A plugin loaded into someone else's process must
// not depend on a redistributable that may be missing, so the runtime is built with the C runtime linked statically. A separate target
// directory keeps these flags from forcing a rebuild of the desktop app.
const target = process.env.RUNTIME_TARGET ?? "";
const msvc = target ? target.includes("msvc") : process.platform === "win32";
const env = { ...process.env };
let tdir = process.env.CARGO_TARGET_DIR || join(root, "target");
if (msvc) {
  env.RUSTFLAGS = `${env.RUSTFLAGS ?? ""} -C target-feature=+crt-static`.trim();
  tdir = join(tdir, "runtime-static");
  env.CARGO_TARGET_DIR = tdir;
}
execFileSync("cargo", args, { cwd: root, stdio: "inherit", env });
const dll = join(tdir, process.env.RUNTIME_TARGET ?? "", "release", "modforge_runtime.dll");
if (!existsSync(dll)) die("compiled library not found at " + dll);
// The experimental ModForge Loader (crates/mf-loader, built as dinput8.dll). Same static-CRT rule: it runs inside someone else's process.
execFileSync("cargo", ["build", "--release", "-p", "mf-loader", "--locked", ...(process.env.RUNTIME_TARGET ? ["--target", process.env.RUNTIME_TARGET] : [])], { cwd: root, stdio: "inherit", env });
const ownDll = join(tdir, process.env.RUNTIME_TARGET ?? "", "release", "dinput8.dll");
if (!existsSync(ownDll)) die("compiled ModForge Loader not found at " + ownDll);

mkdirSync(out, { recursive: true });
for (const f of ["modforge_runtime.asi", "dinput8.dll", "modforge-loader.dll", "manifest.json", "LICENSE-loader.txt", "THIRD_PARTY_NOTICES.txt"]) rmSync(join(out, f), { force: true });
copyFileSync(dll, join(out, "modforge_runtime.asi"));
const asiBytes = readFileSync(join(out, "modforge_runtime.asi"));
if (dynamicCrt(asiBytes)) {
  const m = "the runtime imports the dynamic Visual C++ / UCRT libraries; it would fail to load on a PC without them";
  if (process.argv.includes("--require-static-crt")) die(m); else console.warn("build-runtime: WARNING: " + m);
} else console.log("build-runtime: runtime has no dynamic C runtime dependency");

// Ultimate ASI Loader is no longer downloaded or bundled: ModForge ships and installs only its own loader (crates/mf-loader).
const loader = null;

copyFileSync(ownDll, join(out, "modforge-loader.dll"));
const ownBytes = readFileSync(join(out, "modforge-loader.dll"));
if (dynamicCrt(ownBytes)) {
  const m = "the ModForge Loader imports the dynamic Visual C++ / UCRT libraries";
  if (process.argv.includes("--require-static-crt")) die(m); else console.warn("build-runtime: WARNING: " + m);
}
const modforgeLoader = { name: "modforge-loader.dll", sha256: sha(ownBytes), size: ownBytes.length, version };

const manifest = {
  schema: 1,
  runtimeVersion: version,
  protocol: 1,
  asi: { name: "modforge_runtime.asi", sha256: sha(asiBytes), size: asiBytes.length },
  modforgeLoader,
  compat: { game: "gta5", editions: ["legacy"], knownBuilds: [], nativeAccess: false, requiresLoader: true },
  commit: process.env.GITHUB_SHA ?? null,
};
writeFileSync(join(out, "manifest.json"), JSON.stringify(manifest, null, 2));
console.log(`runtime bundle written: v${version}, asi ${manifest.asi.sha256.slice(0, 12)}…`);
