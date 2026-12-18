import test from "node:test";
import assert from "node:assert/strict";
import { canOfferOwnLoader, lastRunSummary } from "./loaderLogic";
import type { LoaderInfo, LoaderLastRun } from "../../lib/api";

const info = (o: Partial<LoaderInfo["status"] & object> = {}, top: Partial<LoaderInfo> = {}): LoaderInfo => ({
  status: { current: "ultimate", currentSha256: "x", modforgeLoaderAvailable: true, modforgeLoaderVersion: "1", ultimateAvailable: true, lastSwitch: null, ...o },
  folder: "C:/g", gameRunning: false, safeFlag: null, lastRun: null, logTail: [], loaderDir: "", bundleError: null, ...top,
});
const run = (o: Partial<LoaderLastRun> = {}): LoaderLastRun => ({ schema: 1, loaderVersion: "1", mode: "normal", modeReason: "", battleye: false, forwarded: true, forwardError: "", plugins: [{ folder: "", file: "modforge_runtime.asi", outcome: "initialised", detail: "", sha256: "", size: 1, millis: 3 }], ...o });

test("offer is blocked while the game runs, when already in use, and when not bundled", () => {
  assert.equal(canOfferOwnLoader(info()).ok, true);
  assert.equal(canOfferOwnLoader(info({}, { gameRunning: true })).ok, false);
  assert.equal(canOfferOwnLoader(info({ current: "modforge" })).ok, false);
  assert.equal(canOfferOwnLoader(info({ modforgeLoaderAvailable: false })).ok, false);
  assert.equal(canOfferOwnLoader({ ...info(), status: null }).ok, false);
});
test("last run verdicts", () => {
  assert.equal(lastRunSummary(null).health, "none");
  assert.equal(lastRunSummary(run()).health, "ok");
  assert.equal(lastRunSummary(run({ battleye: true })).health, "warn");
  assert.equal(lastRunSummary(run({ forwarded: false, forwardError: "no" })).health, "bad");
  assert.equal(lastRunSummary(run({ mode: "pass-through", modeReason: "safe.flag requests pass-through" })).health, "warn");
  assert.equal(lastRunSummary(run({ plugins: [] })).health, "warn");
  assert.equal(lastRunSummary(run({ plugins: [{ folder: "", file: "modforge_runtime.asi", outcome: "rejected", detail: "not a PE", sha256: "", size: 1, millis: 0 }] })).health, "bad");
});
