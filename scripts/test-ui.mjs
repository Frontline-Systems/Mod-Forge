// Runs the pure-TypeScript UI logic tests (src/**/*.test.ts) with node:test.
// Compiles with the project's own tsc into a temp folder; nothing is written to the repo.
import { readdirSync, readFileSync, statSync, mkdtempSync, writeFileSync, renameSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { tmpdir } from "node:os";
import { spawnSync } from "node:child_process";

const root = fileURLToPath(new URL("..", import.meta.url));
const out = mkdtempSync(join(tmpdir(), "mf-uitest-"));
const files = [];
const tests = [];
(function walk(dir) {
  for (const n of readdirSync(dir)) {
    const p = join(dir, n);
    if (statSync(p).isDirectory()) { walk(p); continue; }
    if (!n.endsWith(".ts") || n.endsWith(".d.ts")) continue;
    const isTest = n.endsWith(".test.ts");
    // Only test files are roots; tsc follows what they import, so tests must import pure logic only.
    if (!isTest) continue;
    files.push(p);
    tests.push(p);
  }
})(join(root, "src"));
if (!tests.length) { console.error("no tests found"); process.exit(1); }

const tsc = join(root, "node_modules/typescript/lib/tsc.js");
const c = spawnSync(process.execPath, [tsc, "--outDir", out, "--rootDir", join(root, "src"), "--module", "esnext", "--moduleResolution", "bundler", "--target", "es2022", "--strict", "--skipLibCheck", "--types", "", "--ignoreConfig", join(root, "scripts/ui-test-shim.d.ts"), ...files], { stdio: "inherit" });
if (c.status !== 0) process.exit(c.status ?? 1);

const js = [];
(function walk(dir) {
  for (const n of readdirSync(dir)) { const p = join(dir, n); if (statSync(p).isDirectory()) walk(p); else if (n.endsWith(".js")) js.push(p); }
})(out);
for (const p of js) {
  const t = readFileSync(p, "utf8").replace(/(from\s+["'])(\.{1,2}\/[^"']+?)(["'])/g, "$1$2.mjs$3");
  writeFileSync(p.replace(/\.js$/, ".mjs"), t);
}
const run = js.map((p) => p.replace(/\.js$/, ".mjs")).filter((p) => p.endsWith(".test.mjs"));
const r = spawnSync(process.execPath, ["--test", ...run], { stdio: "inherit" });
process.exit(r.status ?? 1);
