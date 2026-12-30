#!/usr/bin/env node
// Builds the browser preview as one self-contained file: "dist-preview/ModForge preview.html".
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
const root = resolve(dirname(fileURLToPath(import.meta.url)), ".."), out = join(root, "dist-preview");
execFileSync(process.execPath, [join(root, "node_modules/vite/bin/vite.js"), "build", "-c", "vite.preview.config.ts", "--logLevel", "warn"], { cwd: root, stdio: "inherit" });
let html = readFileSync(join(out, "index.html"), "utf8"), js = "";
html = html.replace(/<link rel="stylesheet"[^>]*href="\.\/([^"]+)"[^>]*>/g, (_, f) => `<style>${readFileSync(join(out, f), "utf8")}</style>`)
  .replace(/<script type="module"[^>]*src="\.\/([^"]+)"[^>]*><\/script>/g, (_, f) => { js += readFileSync(join(out, f), "utf8"); return ""; });
if (!js || /(src|href)="\.\//.test(html)) { console.error("build-preview: something was not inlined"); process.exit(1); }
html = html.replace("</body>", () => `<script type="module">${js.replaceAll("</script", "<\\/script")}</script></body>`);
writeFileSync(join(out, "ModForge preview.html"), html);
console.log(`ModForge preview.html ${(html.length / 1024).toFixed(0)} KB`);
