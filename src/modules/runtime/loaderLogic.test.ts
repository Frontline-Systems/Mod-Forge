import test from "node:test";
import assert from "node:assert/strict";
import { KIND_LABEL, TABS, componentRows, lastRunSummary, mainAction, overviewHeadline, recoveryTitle, versionRows } from "./loaderLogic";
import type { LoaderLastRun, RuntimeStatus } from "../../lib/api";

const run = (o: Partial<LoaderLastRun> = {}): LoaderLastRun => ({ schema: 1, loaderVersion: "1", mode: "normal", modeReason: "", battleye: false, forwarded: true, forwardError: "", plugins: [{ folder: "", file: "modforge_runtime.asi", outcome: "initialised", detail: "", sha256: "", size: 1, millis: 4 }], ...o });
const ins = (o: object = {}) => ({ folder: "C:/g", edition: "legacy", runtime: "current", loader: "modforge", runtimeOutdated: false, otherProxies: [], existingMods: [], otherAsiFiles: [], installedVersion: "0.4.27", writable: true, writeProblem: null, writeDenied: false, staleTempFiles: [], ...o });
const st = (o: Partial<RuntimeStatus> = {}): RuntimeStatus => ({
  gameFolder: "C:/g", gameRunning: null, elevated: false, asiLoaderPresent: true, runtimeInstalled: true, installedHash: "x", appRuntimeVersion: "0.4.27", connection: "gameNotRunning", connectionDetail: "",
  status: null, diagnostics: [], logTail: [], logPath: "", bundle: { version: "0.4.27", asiSha256: "a", loaderVersion: "0.4.27", loaderSha256: "b", nativeAccess: false, editions: ["legacy"], knownBuilds: 0, commit: null },
  bundleError: null, inspection: ins() as RuntimeStatus["inspection"], updateAvailable: false,
  loaded: null, loadedText: "", loadedNeedsAttention: false, loadedIdentity: null, lastSession: null,
  loader: { current: "modforge", currentSha256: "b", bundledVersion: "0.4.27", bundledSha256: "b", lastSwitch: null, ownOutdated: false }, autoLabel: "Everything is up to date", autoUpToDate: true, ...o,
});

test("there are exactly five tabs, in order", () => { assert.deepEqual(TABS.map((t) => t.label), ["Overview", "Components", "Updates", "Recovery", "Advanced"]); });

test("last run verdicts", () => {
  assert.equal(lastRunSummary(null).health, "none");
  assert.equal(lastRunSummary(run()).health, "ok");
  assert.equal(lastRunSummary(run({ battleye: true })).health, "warn");
  assert.equal(lastRunSummary(run({ forwarded: false, forwardError: "no" })).health, "bad");
  assert.equal(lastRunSummary(run({ mode: "pass-through", modeReason: "safe.flag requests pass-through" })).health, "warn");
  assert.equal(lastRunSummary(run({ plugins: [] })).health, "warn");
  assert.equal(lastRunSummary(run({ plugins: [{ folder: "", file: "modforge_runtime.asi", outcome: "rejected", detail: "not a PE", sha256: "", size: 1, millis: 0 }] })).health, "bad");
});

test("no loader label mentions Ultimate: ModForge uses only its own loader", () => {
  for (const v of Object.values(KIND_LABEL)) assert.ok(!/ultimate/i.test(v), v);
  for (const r of componentRows(st())) assert.ok(!/ultimate/i.test(r.name + r.detail), r.name);
});

test("headline priorities: missing files, no game, outdated loaded runtime, update needed, verified", () => {
  assert.equal(overviewHeadline(st({ bundleError: "x" })).tone, "bad");
  assert.equal(overviewHeadline(st({ gameFolder: null })).tone, "warn");
  const old = overviewHeadline(st({ loaded: { kind: "loadedUnreported" }, loadedText: "outdated runtime loaded" }));
  assert.deepEqual([old.tone, old.text], ["bad", "outdated runtime loaded"]);
  assert.equal(overviewHeadline(st({ loaded: { kind: "loadedButFileChanged", loadedVersion: "0.4.26" }, loadedText: "restart" })).tone, "bad");
  const upd = overviewHeadline(st({ autoUpToDate: false, autoLabel: "Update ModForge Loader and runtime" }));
  assert.equal(upd.tone, "warn"); assert.ok(/Update ModForge Loader and runtime/.test(upd.text));
  assert.equal(overviewHeadline(st({ loaded: { kind: "loadedCurrent", version: "0.4.27" }, loadedText: "Verified: ..." })).tone, "ok");
  // nothing is claimed as verified when the game has not reported
  assert.notEqual(overviewHeadline(st()).tone, "ok");
});

test("the one main action: disabled while the game runs, when current, and while busy", () => {
  assert.equal(mainAction(st({ autoUpToDate: false, autoLabel: "Install ModForge Loader and runtime" }), false).disabled, false);
  assert.ok(/Close GTA V/.test(mainAction(st({ autoUpToDate: false, gameRunning: "GTA5.exe" }), false).why ?? ""));
  assert.equal(mainAction(st(), false).disabled, true);
  assert.equal(mainAction(st({ autoUpToDate: false }), true).disabled, true);
  assert.equal(mainAction(st({ autoUpToDate: false, bundle: null }), false).disabled, true);
});

test("components and versions tell the truth about older, foreign and unreported", () => {
  const rows = (o: Partial<RuntimeStatus>) => componentRows(st(o));
  assert.equal(rows({})[0].tone, "ok");
  assert.equal(rows({ loader: { ...st().loader!, current: "modforgeOlder", ownOutdated: true } })[0].status, "Update available");
  assert.equal(rows({ loader: { ...st().loader!, current: "foreign" } })[0].status, "Migration available");
  assert.equal(rows({ loader: { ...st().loader!, current: "missing" } })[0].status, "Not installed");
  assert.equal(rows({ inspection: ins({ runtime: "olderOurs" }) as RuntimeStatus["inspection"] })[1].status, "Update available");
  const planned = rows({}).filter((r) => r.status === "Planned").map((r) => r.name);
  assert.deepEqual(planned, ["Native Game API", "Script Framework"]);
  const v = versionRows(st({ gameRunning: "GTA5.exe", loaded: { kind: "loadedUnreported" } }));
  assert.ok(/older runtime/.test(v.find((r) => r.what.startsWith("Running"))!.value));
});

test("recovery titles", () => { assert.equal(recoveryTitle("screenWentBlack"), "The screen went black"); assert.equal(recoveryTitle("zzz"), "The overlay switched itself off"); });
