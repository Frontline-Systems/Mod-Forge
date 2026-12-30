#!/usr/bin/env node
// One version for the whole app.
//   node scripts/version.mjs                       check that every file agrees (and that no two names clash on Windows)
//   node scripts/version.mjs --set 2.0.0-alpha.2   change it everywhere
//   node scripts/version.mjs --tag v2.0.0-alpha.2  also require that the tag matches (used by the release workflow)
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const SEMVER = /^\d+\.\d+\.\d+(-(alpha|beta|rc)\.\d+)?$/;
const files = {
  "Cargo.toml": /^(version = ")([^"]+)(")/m,
  "package.json": /^(  "version": ")([^"]+)(")/m,
  "src-tauri/tauri.conf.json": /^(  "version": ")([^"]+)(")/m,
};
const die = (m) => { console.error("version: " + m); process.exit(1); };
const arg = (n) => { const i = process.argv.indexOf(n); return i < 0 ? null : process.argv[i + 1] ?? die(`${n} needs a value`); };
const read = (f) => readFileSync(join(root, f), "utf8");

const next = arg("--set");
if (next) {
  if (!SEMVER.test(next)) die(`"${next}" is not a version like 2.0.0 or 2.0.0-alpha.2`);
  for (const [f, re] of Object.entries(files)) writeFileSync(join(root, f), read(f).replace(re, `$1${next}$3`));
  const lock = JSON.parse(read("package-lock.json"));
  lock.version = next; lock.packages[""].version = next;
  writeFileSync(join(root, "package-lock.json"), JSON.stringify(lock, null, 2) + "\n");
  // Only the workspace's own entries change; no dependency is upgraded.
  execFileSync("cargo", ["update", "--workspace", "--quiet"], { cwd: root, stdio: "inherit" });
}
const found = Object.fromEntries(Object.entries(files).map(([f, re]) => [f, read(f).match(re)?.[2]]));
const v = found["Cargo.toml"];
if (!v || !SEMVER.test(v) || Object.values(found).some((x) => x !== v)) die("files disagree: " + JSON.stringify(found));
const pl = JSON.parse(read("package-lock.json")).version, cl = read("Cargo.lock").match(/name = "modforge"\r?\nversion = "([^"]+)"/)?.[1];
if (pl !== v || cl !== v) die(`lock files disagree with ${v}: package-lock ${pl}, Cargo.lock ${cl}`);
// Windows treats names that differ only in case as the same file, and imports leave the extension out.
const seen = new Map();
for (const f of execFileSync("git", ["ls-files"], { cwd: root, encoding: "utf8" }).split(/\r?\n/).filter(Boolean)) {
  const k = f.replace(/\.tsx?$/, "").toLowerCase();
  if (seen.has(k)) die(`${seen.get(k)} and ${f} are the same name on Windows`);
  seen.set(k, f);
}
const tag = arg("--tag");
if (tag && tag !== `v${v}`) die(`the tag is ${tag} but the files say ${v}. Run --set, commit, then tag that commit.`);
console.log(v);
