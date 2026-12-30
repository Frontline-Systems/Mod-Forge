#!/usr/bin/env node
// Drives the real, installed ModForge on Windows: installs it, clicks through it, updates it and uninstalls it.
// It attaches to WebView2's own debugging port, so the app under test contains no test code.
//   node scripts/windows/e2e.mjs app    <installer.exe> [folder with a 0.4 installer]
//   node scripts/windows/e2e.mjs update <kit folder>
// It installs and removes ModForge and creates stand-in game folders. Run it on a throwaway machine, not your own PC.
import { chromium } from "playwright-core";
import { execFileSync, spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { appendFileSync, copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";

if (process.platform !== "win32" || !process.env.CI) { console.error("This runs in CI on Windows only. It would replace the ModForge on this PC."); process.exit(2); }
const [mode, target, oldDir] = process.argv.slice(2);
const DATA = join(process.env.APPDATA, "ModForge"), DB = join(DATA, "modforge.db"), PORT = 9333;
const OUT = resolve("e2e-results"); mkdirSync(OUT, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const eq = (a, b, what) => { if (JSON.stringify(a) !== JSON.stringify(b)) throw new Error(`${what}: expected ${JSON.stringify(b)}, got ${JSON.stringify(a)}`); };
const ok = (v, what) => { if (!v) throw new Error(what); };
async function until(fn, ms, what) {
  const end = Date.now() + ms; let last;
  while (Date.now() < end) { try { const v = await fn(); if (v) return v; } catch (e) { last = e; } await sleep(250); }
  throw new Error(`timed out waiting for ${what}${last ? ` (${last.message.split("\n")[0]})` : ""}`);
}
const ps = (cmd) => execFileSync("powershell", ["-NoProfile", "-Command", cmd], { encoding: "utf8" }).trim();
const psj = (cmd) => { const t = ps(`${cmd} | ConvertTo-Json -Depth 4 -Compress`); return t ? JSON.parse(t) : null; };

// ---- results
const results = [];
let page = null;
async function check(name, fn) {
  const t = Date.now();
  try { const note = await fn(); results.push({ name, state: "pass", note: typeof note === "string" ? note : "" }); console.log(`PASS  ${name}${typeof note === "string" ? "  (" + note + ")" : ""}  ${Date.now() - t}ms`); return true; }
  catch (e) {
    results.push({ name, state: "FAIL", note: e.message.split("\n")[0] }); console.log(`FAIL  ${name}\n      ${e.message}`);
    try { await page?.screenshot({ path: join(OUT, `FAIL-${results.length}.png`) }); } catch { /* window gone */ }
    return false;
  }
}
const skip = (name, note) => { results.push({ name, state: "skip", note }); console.log(`SKIP  ${name}  (${note})`); };
function finish(title) {
  const bad = results.filter((r) => r.state === "FAIL").length;
  const os = ps("(Get-CimInstance Win32_OperatingSystem).Caption + ' build ' + [Environment]::OSVersion.Version.Build");
  const md = [`## ${title}`, "", `Automated run on a GitHub virtual machine (${os}). This is not a test on a real PC.`, "", "| Check | Result | Note |", "|---|---|---|",
    ...results.map((r) => `| ${r.name} | ${r.state} | ${r.note.replaceAll("|", "/")} |`), ""].join("\n");
  writeFileSync(join(OUT, `${mode}-results.md`), md); writeFileSync(join(OUT, `${mode}-results.json`), JSON.stringify({ os, results }, null, 2));
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, md + "\n");
  console.log(`\n${results.length - bad} of ${results.length} without failure`);
  process.exit(bad ? 1 : 0);
}

// ---- installing and running
const UNINST = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*";
const entries = () => { const v = psj(`@(Get-ItemProperty '${UNINST}' -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName -like 'ModForge*' } | Select-Object DisplayName,DisplayVersion,Publisher,InstallLocation,UninstallString,DisplayIcon)`); return v ? [v].flat() : []; };
const clean = (s) => (s ?? "").replace(/^"|"$/g, "").replace(/,0$/, "").replace(/"$/, "");
const exe = () => { const e = entries()[0]; ok(e, "ModForge is not in the list of installed apps"); const d = clean(e.InstallLocation); const f = readdirSync(d).find((n) => /^modforge\.exe$/i.test(n)); ok(f, `no ModForge.exe in ${d}`); return join(d, f); };
const running = () => { const v = psj("@(Get-Process modforge -ErrorAction SilentlyContinue | Select-Object Id,Path)"); return v ? [v].flat() : []; };
const install = (file) => execFileSync(file, ["/S"], { stdio: "ignore", timeout: 240_000 });
const kill = () => { try { execFileSync("taskkill", ["/F", "/T", "/IM", "modforge.exe"], { stdio: "ignore" }); } catch { /* not running */ } };

let browser = null; const problems = [];
// WebView2 can ignore the environment variable for programs run as administrator, as they are on GitHub's machines, so the
// same option is also set through its machine policy. This is a setting of the test machine, not of ModForge.
ps(`$k='HKLM:\\Software\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments'; New-Item -Path $k -Force | Out-Null; Set-ItemProperty -Path $k -Name 'modforge.exe' -Value '--remote-debugging-port=${PORT}'`);
const webview = ps("(Get-ItemProperty 'HKLM:\\SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}' -ErrorAction SilentlyContinue).pv");
console.log("WebView2 runtime " + (webview || "not found"));
function why() {
  try {
    console.log("--- processes\n" + ps("Get-Process modforge,msedgewebview2 -ErrorAction SilentlyContinue | Select-Object Id,ProcessName,Responding,MainWindowTitle | Format-Table -AutoSize | Out-String -Width 160"));
    console.log("--- webview command line\n" + ps("(Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" | Select-Object -First 1).CommandLine"));
    const d = join(DATA, "logs"); if (existsSync(d)) for (const f of readdirSync(d)) console.log(`--- ${f}\n` + readFileSync(join(d, f), "utf8").split("\n").slice(-12).join("\n"));
    console.log("--- crashes\n" + ps("Get-WinEvent -FilterHashtable @{LogName='Application';Id=1000,1001} -MaxEvents 3 -ErrorAction SilentlyContinue | ForEach-Object { $_.Message } | Out-String -Width 200"));
  } catch (e) { console.log("no diagnostics: " + e.message); }
}
async function start() {
  problems.length = 0;
  spawn(exe(), [], { detached: true, stdio: "ignore", env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}` } }).unref();
  await attach();
}
async function attach(ms = 60_000) {
  try { browser = await until(() => chromium.connectOverCDP(`http://127.0.0.1:${PORT}`, { timeout: 3000 }), ms, "the ModForge window (WebView2)"); } catch (e) { why(); throw e; }
  page = await until(() => browser.contexts()[0]?.pages().find((p) => /tauri/.test(p.url())), 20_000, "the ModForge page");
  page.on("pageerror", (e) => problems.push(e.message)); page.on("console", (m) => { if (m.type() === "error" && !/favicon/.test(m.text())) problems.push(m.text()); });
}
async function stop() {
  try { await page.click('button[aria-label="Close"]', { timeout: 3000, noWaitAfter: true }); } catch { /* already closing */ }
  try { await browser?.close(); } catch { /* gone */ } browser = page = null;
  try { await until(() => running().length === 0, 12_000, "ModForge to close"); return true; } catch { kill(); await sleep(1500); return false; }
}
const call = (cmd, args) => page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [cmd, args ?? {}]);
const go = async (label) => { await page.click(`.nav-item:has(.nav-label:text-is("${label}"))`); await until(async () => (await page.innerText(".crumbline strong")) === label, 8000, `the ${label} page`); await sleep(500); };
const shot = (n) => page.screenshot({ path: join(OUT, n + ".png") });
const query = (sql) => { const d = new DatabaseSync(DB, { readOnly: true }); try { return d.prepare(sql).all().map((r) => ({ ...r })); } finally { d.close(); } };
const wipe = () => { kill(); rmSync(DATA, { recursive: true, force: true, maxRetries: 8, retryDelay: 500 }); };
const PAGES = ["Overview", "Games Library", "Discover", "Save Studio", "Graphics Studio", "Mod Centre", "Game File Studio", "Performance Centre", "Hardware Centre", "Repair Centre", "Backup Centre", "Downloads", "Updates", "Settings", "Help and Support"];
const THEMES = { forge: "Forge Red", graphite: "Graphite", midnight: "Midnight", ember: "Ember", blue: "Electric Blue", green: "Emerald Green", purple: "Royal Purple", silver: "Titanium Silver", gold: "Black & Gold", halloween: "Halloween", christmas: "Christmas", newyear: "New Year" };

/** Empty stand-in files. No game content is used. */
function standInGames() {
  const make = (dir, files) => { mkdirSync(dir, { recursive: true }); for (const f of files) writeFileSync(join(dir, f), ""); };
  make("C:\\SteamLibrary\\steamapps\\common\\Grand Theft Auto V", ["GTA5.exe", "PlayGTAV.exe", "x64a.rpf"]);
  make("C:\\Elsewhere\\GTA V Enhanced", ["GTA5_Enhanced.exe", "PlayGTAV.exe"]);
  const man = join(process.env.ProgramData, "Epic\\EpicGamesLauncher\\Data\\Manifests"); mkdirSync(man, { recursive: true });
  writeFileSync(join(man, "modforge-test.item"), JSON.stringify({ InstallLocation: "C:\\Elsewhere\\GTA V Enhanced" }));
  make("C:\\Rockstar Games\\Red Dead Redemption 2", ["RDR2.exe", "PlayRDR2.exe"]);
  make(join(process.env.LOCALAPPDATA, "FiveM"), ["FiveM.exe"]);
  make("C:\\Games\\Not A Game", ["readme.txt"]);
}

// ================================================================ app
async function app() {
  const want = JSON.parse(readFileSync("package.json", "utf8")).version;
  wipe();
  await check("Installer branding", () => { const v = psj(`(Get-Item '${resolve(target)}').VersionInfo | Select-Object ProductName,FileDescription,CompanyName,ProductVersion`); eq(v.ProductName, "ModForge", "product name"); return `${v.ProductName}, ${v.FileDescription}`; });
  await check("Fresh install, silent, no old data", () => { install(target); ok(existsSync(exe()), "program file"); return exe(); });
  await check("Listed in Installed apps with the right name, version and publisher", () => { const e = entries(); eq(e.length, 1, "entries"); eq([e[0].DisplayName, e[0].DisplayVersion, e[0].Publisher], ["ModForge", want, "Frontline Systems"], "entry"); });
  await check("Program file branding", () => { const v = psj(`(Get-Item '${exe()}').VersionInfo | Select-Object ProductName,CompanyName,LegalCopyright,ProductVersion`); eq([v.ProductName, v.CompanyName], ["ModForge", "Frontline Systems"], "file details"); return `${v.ProductVersion}, ${v.LegalCopyright}`; });
  await check("Program icon is the ModForge mark", () => {
    const f = join(OUT, "program-icon.png");
    const red = Number(ps(`Add-Type -AssemblyName System.Drawing; $b=[Drawing.Icon]::ExtractAssociatedIcon('${exe()}').ToBitmap(); $b.Save('${f}'); $n=0; for($x=0;$x -lt $b.Width;$x++){for($y=0;$y -lt $b.Height;$y++){$p=$b.GetPixel($x,$y); if($p.R -gt 170 -and $p.G -lt 80 -and $p.B -lt 100){$n++}}}; $n`));
    ok(red > 60, `only ${red} red pixels`); return `${red} accent pixels at 32x32`;
  });
  await check("Start menu shortcut", () => { const m = join(process.env.APPDATA, "Microsoft\\Windows\\Start Menu\\Programs"); ok(readdirSync(m, { recursive: true }).some((f) => /ModForge\.lnk$/i.test(f)), "no shortcut"); });
  const up = await check("Application starts in WebView2", async () => { await start(); await page.waitForSelector(".spot h1", { timeout: 20_000 }); return (await page.evaluate(() => navigator.userAgent)).match(/Edg\/[\d.]+/)?.[0]; });
  if (!up) return;
  await check("Correct version running", async () => eq((await call("app_info")).version, want, "version"));
  await check("Typeface and content policy load cleanly", async () => {
    problems.length = 0; await page.reload(); await page.waitForSelector(".spot h1"); // reload so nothing is missed
    const faces = () => page.evaluate(() => [...document.fonts].filter((f) => /Archivo/.test(f.family)).map((f) => `${f.status} ${f.unicodeRange.slice(0, 14)}`));
    try { await until(async () => (await faces()).some((f) => f.startsWith("loaded")), 10_000, "the typeface"); } catch (e) { throw new Error(`${e.message}; faces: ${(await faces()).join(" | ") || "none"}; errors: ${problems.join(" | ") || "none"}`); }
    // The title is drawn in the bundled typeface: its width must differ from the fallback's.
    const [a, b] = await page.evaluate(() => { const h = document.querySelector(".spot h1"); const w = (f) => { const c = h.cloneNode(true); c.style.cssText = `position:absolute;width:max-content;font-family:${f}`; h.parentNode.append(c); const v = c.getBoundingClientRect().width; c.remove(); return v; }; return [w('"Archivo Variable"'), w('"Segoe UI"')]; });
    ok(Math.abs(a - b) > 10, "the title is drawn in a fallback typeface"); eq(problems, [], "page errors"); return `title ${Math.round(a)}px, fallback ${Math.round(b)}px`;
  });
  await check("Database created and up to date", async () => { ok(existsSync(DB), "no database"); const d = await call("diagnostics"); eq(d.dbCheck, "ok", "integrity"); eq(d.migrations.map((m) => m.version), [1, 2, 3, 4, 5, 6, 7, 8, 9, 10], "migrations"); });
  await shot("app-empty");

  for (const p of PAGES) await check(`Page: ${p}`, async () => {
    problems.length = 0; await go(p);
    ok(!(await page.locator("text=This page stopped working").count()), "the page crashed");
    ok((await page.innerText(".main")).trim().length > 40, "the page is empty");
    eq(await page.evaluate(() => { const m = document.querySelector(".main"); return Math.max(0, m.scrollWidth - m.clientWidth); }), 0, "sideways scroll");
    eq(problems, [], "page errors"); await shot("page-" + p.toLowerCase().replaceAll(" ", "-"));
    if (p === "Settings") await page.click("text=Back to ModForge");
  });

  await check("Open Appearance settings", async () => { await go("Settings"); await page.click('.nav-item:has-text("Appearance")'); await page.waitForSelector(".ap-card"); });
  const seen = new Set();
  for (const [id, label] of Object.entries(THEMES)) await check(`Theme: ${label}`, async () => {
    const card = page.locator(`.ap-card[aria-label="${label}"]`); await card.scrollIntoViewIfNeeded();
    if (await card.locator("button.applied").count() === 0) await card.locator('button:text-is("Apply")').click();
    await until(async () => (await page.evaluate(() => document.documentElement.dataset.theme)) === id, 5000, "the theme to apply");
    eq((await call("get_settings")).theme, id, "saved theme");
    seen.add(await page.evaluate(() => { const s = getComputedStyle(document.documentElement); return s.getPropertyValue("--bg") + s.getPropertyValue("--ember"); }));
    await shot("theme-" + id);
  });
  await check("Every theme looks different", () => eq(seen.size, 12, "distinct themes"));
  await check("Settings survive a restart", async () => { await call("set_setting", { key: "accent", value: "#2F8CFF" }); ok(await stop(), "ModForge had to be forced to close"); await start(); await page.waitForSelector(".spot h1"); const s = await call("get_settings"); eq([s.theme, s.accent], ["newyear", "#2F8CFF"], "settings"); });

  standInGames();
  await check("Game detection (stand-in folders: Steam, Epic, Rockstar, FiveM)", async () => {
    await go("Overview"); await page.click('button:text-is("Scan for games")');
    await until(async () => (await call("games_overview")).filter((g) => g.installations.length).length === 4, 20_000, "four games");
    const g = Object.fromEntries((await call("games_overview")).map((x) => [x.id, x.installations.map((i) => [i.origin, i.valid])]));
    eq(g, { "gta5-legacy": [["steam", true]], "gta5-enhanced": [["epic", true]], rdr2: [["rockstar", true]], fivem: [["fivem", true]] }, "detected");
    await page.waitForSelector(".spot-strip"); await sleep(400); await shot("app-games");
  });
  await check("Missing game folder is reported", async () => { rmSync("C:\\Rockstar Games", { recursive: true, force: true }); await go("Games Library"); await go("Overview"); await page.waitForSelector("text=was not found where it was recorded"); });

  const src = "C:\\e2e files\\my mods"; mkdirSync(join(src, "sub"), { recursive: true });
  const files = { "one.txt": "first", "sub\\two.bin": "second ✓" }; for (const [f, t] of Object.entries(files)) writeFileSync(join(src, f), t);
  let backup;
  await check("Backup is created and verified", async () => { const p = await call("backup_plan", { sources: [src], label: "e2e", destRoot: null }); eq(p.fileCount, 2, "files"); backup = await call("backup_execute", { planId: p.id }); ok(backup.verified, "not verified"); eq((await call("backup_verify", { id: backup.id })).problems, [], "problems"); });
  await check("Damaged and deleted files are restored, with a safety copy", async () => {
    writeFileSync(join(src, "one.txt"), "DAMAGED"); rmSync(join(src, "sub\\two.bin"));
    const p = await call("restore_plan", { backupId: backup.id, targetRoot: null }); eq([p.createCount, p.overwriteCount], [1, 1], "plan");
    const r = await call("restore_execute", { planId: p.id, confirmed: true }); eq(r.restored, 2, "restored"); ok(r.safetyBackup, "no safety copy");
    for (const [f, t] of Object.entries(files)) eq(readFileSync(join(src, f), "utf8"), t, f);
  });
  await check("A damaged backup is detected", async () => {
    const rec = (await call("backup_list")).find((b) => b.id === backup.id);
    const f = readdirSync(rec.destPath, { recursive: true }).map((x) => join(rec.destPath, x)).find((x) => /one\.txt$/.test(x)); ok(f, "backup file"); writeFileSync(f, "bitrot");
    ok((await call("backup_verify", { id: backup.id })).problems.length > 0, "damage was not noticed");
  });
  await check("Backup Centre lists the backup", async () => { await go("Backup Centre"); await page.waitForSelector("text=e2e"); await shot("app-backups"); });
  await check("Check for updates gives an honest answer with nothing published", async () => { await go("Updates"); await page.click('button:text-is("Check for updates")'); await page.waitForSelector('h2:text-is("No releases on this channel yet")', { timeout: 30_000 }); });
  await check("Closes cleanly", async () => ok(await stop(), "ModForge had to be forced to close"));
  await check("Log is written without the user folder", () => { const d = join(DATA, "logs"); const t = readdirSync(d).map((f) => readFileSync(join(d, f), "utf8")).join(""); ok(t.includes("application startup"), "no startup line"); ok(!t.includes(homedir()) && !t.includes(homedir().replaceAll("\\", "\\\\")), "the user folder is in the log"); });
  await uninstall(true);

  // ---- upgrade from the real 0.4.29 build
  const old = oldDir && existsSync(oldDir) && readdirSync(oldDir, { recursive: true }).map((f) => join(oldDir, f)).find((f) => /setup\.exe$/i.test(f));
  const names = ["ModForge 0.4 starts, with settings, games and a backup", "Upgrade over 0.4", "0.4 settings, games and backup are kept", "Old database was copied before the upgrade"];
  if (!old) { for (const n of names) skip(n, "the 0.4.29 test build is no longer available"); return; }
  wipe(); standInGames();
  let before;
  if (!await check(names[0], async () => {
    install(old); await start(); const i = await until(() => call("app_info"), 20_000, "0.4 to answer"); eq(i.schemaVersion, 9, "0.4 schema");
    await call("set_settings_many", { items: [["theme", "gold"], ["sidebar_layout", "compact"], ["density", "compact"], ["banner_mode", "original"]] });
    await call("scan_games"); const p = await call("backup_plan", { sources: [src], label: "from 0.4", destRoot: null }); await call("backup_execute", { planId: p.id });
    before = (await call("list_games")).flatMap((g) => g.installations.map((x) => x.path)).sort(); ok(before.length === 4, `${before.length} games`);
    await stop(); return `ModForge ${i.version}`;
  })) return;
  await check(names[1], async () => { install(target); const e = entries(); eq([e.length, e[0].DisplayVersion], [1, want], "installed apps"); await start(); await page.waitForSelector(".spot h1"); eq((await call("app_info")).schemaVersion, 10, "schema"); });
  await check(names[2], async () => {
    const s = await call("get_settings"); eq([s.theme, s.sidebar_layout, s.density, s.banner_mode], ["gold", "compact", "compact", "original"], "settings");
    eq((await call("list_games")).flatMap((g) => g.installations.map((x) => x.path)).sort(), before, "games");
    const b = (await call("backup_list")).find((x) => x.label === "from 0.4"); ok(b, "backup is missing"); eq((await call("backup_verify", { id: b.id })).problems, [], "backup check"); await shot("app-upgraded");
  });
  await check(names[3], () => { const f = readdirSync(join(DATA, "db-snapshots")).find((x) => x.includes("schema9")); ok(f, "no copy"); const d = new DatabaseSync(join(DATA, "db-snapshots", f), { readOnly: true }); eq(d.prepare("SELECT value FROM settings WHERE key='theme'").get().value, "gold", "copied theme"); d.close(); return f; });
  await stop();
  await uninstall(false);
}

async function uninstall(first) {
  const tag = first ? "" : " after an upgrade";
  await check(`Uninstall${tag}`, async () => {
    const e = entries()[0], dir = clean(e.InstallLocation), un = clean(e.UninstallString);
    execFileSync(un, ["/S"], { stdio: "ignore" });
    await until(() => entries().length === 0 && !existsSync(join(dir, "modforge.exe")) && !existsSync(un), 40_000, "the program to be removed");
    ok(!readdirSync(join(process.env.APPDATA, "Microsoft\\Windows\\Start Menu\\Programs"), { recursive: true }).some((f) => /ModForge\.lnk$/i.test(f)), "the shortcut is still there");
  });
  await check(`Uninstall keeps your settings and backups${tag}`, () => { ok(existsSync(DB), "database"); ok(readdirSync(join(DATA, "backups")).length > 0, "backups"); });
}

// ================================================================ update
async function update() {
  const { from, to } = JSON.parse(readFileSync(join(target, "versions.json"), "utf8"));
  const control = join(tmpdir(), "mf-scenario.txt"); const scenario = (s) => writeFileSync(control, s);
  let feed = null;
  const feedOn = async () => { feed = spawn("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", join(target, "feed", "feed.ps1"), "-ControlFile", control], { stdio: "ignore" }); await until(() => fetch("http://127.0.0.1:47820/").then(() => true), 20_000, "the feed"); };
  const head = () => page.innerText(".up-text h2"), body = () => page.innerText(".up-text p");
  const press = (t) => page.click(`.up-state button:text-is("${t}")`);
  const heading = (t, ms = 30_000) => until(async () => (await head()) === t, ms, `"${t}"`);
  const checkNow = async () => { await page.locator(".up-state button", { hasText: /^Check (for updates|again)$/ }).click({ timeout: 8000 }); await until(async () => !/^Checking/.test(await head()), 30_000, "the check"); };
  const history = () => query("SELECT from_version f, to_version t, state s, detail d FROM app_updates ORDER BY id");
  const hashOf = () => createHash("sha256").update(readFileSync(exe())).digest("hex");

  wipe(); standInGames(); scenario("none"); await feedOn();
  const first = join(target, readdirSync(target).find((f) => f.startsWith("1 ")));
  if (!await check(`Install the first test version`, async () => { install(first); await start(); eq((await call("app_info")).version, from, "version"); return from; })) return;
  const original = hashOf();
  await check("Your data: theme, accent, games and a backup", async () => {
    await call("set_settings_many", { items: [["theme", "purple"], ["accent", "#27B36A"], ["sidebar_layout", "expandable"]] }); await call("scan_games");
    mkdirSync("C:\\e2e files\\keep", { recursive: true }); writeFileSync("C:\\e2e files\\keep\\a.txt", "keep me");
    const p = await call("backup_plan", { sources: ["C:\\e2e files\\keep"], label: "before update", destRoot: null }); await call("backup_execute", { planId: p.id });
  });
  await check("Manual check, nothing published", async () => { await go("Updates"); await checkNow(); eq(await head(), "No releases on this channel yet", "message"); });

  scenario("genuine");
  await check("Channel separation: Stable is not offered a test build", async () => { await page.click('.seg button:text-is("Stable")'); await heading("No releases on this channel yet"); });
  await check("Channel separation: a test build placed on Stable is refused", async () => { scenario("dev-on-stable"); await checkNow(); eq(await head(), "Could not check for updates", "message"); ok(/development build, and you are on the stable channel/.test(await body()), await body()); await shot("update-channel-refused"); });
  await check("Channel separation: Development is offered it", async () => { scenario("genuine"); await page.click('.seg button:text-is("Development")'); await heading(`ModForge ${to} is ready`); ok((await page.innerText(".notes")).includes("release notes work"), "release notes"); await shot("update-available"); });

  for (const [s, name, msg] of [["tampered", "Changed package is rejected", /not signed by Frontline Systems, or was changed/], ["wrong-key", "Package signed with another key is rejected", /not signed by Frontline Systems, or was changed/],
    ["wrong-version", "Package that lies about its version is rejected", /does not match the version it claims/], ["interrupted", "Interrupted download is handled", /download was interrupted/]]) {
    await check(name, async () => {
      scenario(s); await checkNow(); ok(/is ready$/.test(await head()), await head()); await press("Download and install"); await heading("The update was not installed", 60_000);
      ok(msg.test(await body()), await body()); eq(hashOf(), original, "program file"); const h = history().at(-1); eq(h.s, "failed", "recorded as"); await shot("update-" + s);
    });
  }
  await check("Update server offline is handled", async () => { feed.kill(); await until(() => fetch("http://127.0.0.1:47820/").then(() => false, () => true), 8000, "the feed to stop"); await checkNow(); eq(await head(), "Could not check for updates", "message"); ok(/could not reach the update server/.test(await body()), await body()); });

  await feedOn(); scenario("genuine");
  await check("Automatic check at startup finds the update", async () => { await stop(); await start(); await page.waitForSelector(".upbtn", { timeout: 25_000 }); eq(await page.innerText(".upbtn"), `Update to ${to}`, "title bar"); eq(history().filter((h) => h.s !== "failed").length, 0, "nothing was downloaded by itself"); });
  const steps = new Set(), pct = new Set();
  await check("Download progress is shown", async () => {
    await page.click(".upbtn"); await heading(`ModForge ${to} is ready`); await press("Download and install");
    const end = Date.now() + 90_000;
    while (Date.now() < end) { try { steps.add((await page.innerText(".up-text h2", { timeout: 1500 })).split(" ")[0]); const v = await page.getAttribute(".up-text .progress", "aria-valuenow", { timeout: 300 }).catch(() => null); if (v) pct.add(Number(v)); } catch { break; } await sleep(60); }
    ok(pct.size >= 4, `saw only ${[...pct]}`); return `${pct.size} different values, up to ${Math.max(...pct)}%; steps: ${[...steps].join(", ")}`;
  });
  await check("ModForge closes, installs and reopens by itself", async () => {
    try { await browser?.close(); } catch { /* it closed */ } browser = page = null;
    await until(() => entries()[0]?.DisplayVersion === to, 120_000, "the new version to be installed");
    await until(() => running().length > 0 && history().at(-1).s === "installed", 60_000, "the new version to open and confirm itself");
    ok(hashOf() !== original, "the program file did not change"); eq(entries().length, 1, "installed apps");
  });
  await check("Update is recorded only after the new version ran", () => { const h = history().at(-1); eq([h.f, h.t, h.s], [from, to, "installed"], "history"); return h.d; });
  kill(); await sleep(1500);
  await check("Settings are preserved", async () => { await start(); await page.waitForSelector(".spot h1"); eq((await call("app_info")).version, to, "version"); const s = await call("get_settings"); eq([s.theme, s.accent, s.sidebar_layout], ["purple", "#27B36A", "expandable"], "settings"); });
  await check("Database, games and backups are preserved", async () => {
    eq((await call("diagnostics")).dbCheck, "ok", "integrity"); eq((await call("list_games")).filter((g) => g.installations.length).length, 4, "games");
    const b = (await call("backup_list")).find((x) => x.label === "before update"); ok(b, "backup"); eq((await call("backup_verify", { id: b.id })).problems, [], "backup check");
    ok(readdirSync(join(DATA, "db-snapshots")).some((f) => f.includes("before-" + to)), "no database copy from before the update");
  });
  await check("Updates page says it is current and shows the history", async () => { await go("Updates"); await checkNow(); eq(await head(), "ModForge is up to date", "message"); await page.waitForSelector('.pill.ok:text-is("Installed")'); await shot("update-done"); });
  await stop(); feed?.kill();
}

const title = mode === "app" ? "Windows installer and application" : "Windows update from one signed version to the next";
try { await (mode === "app" ? app() : update()); }
catch (e) { results.push({ name: "Test run", state: "FAIL", note: e.message.split("\n")[0] }); console.error(e); }
try { if (existsSync(join(DATA, "logs"))) for (const f of readdirSync(join(DATA, "logs"))) copyFileSync(join(DATA, "logs", f), join(OUT, f + ".txt")); } catch { /* locked */ }
kill();
finish(title);
