import type { LoadedVerdict, LoaderKind, LoaderLastRun, RuntimeStatus } from "../../lib/api";

export const KIND_LABEL: Record<LoaderKind, string> = {
  missing: "Not installed",
  modforge: "ModForge Loader (experimental), up to date",
  modforgeOlder: "ModForge Loader (experimental), older build",
  foreign: "A loader ModForge did not install",
};

export type Health = "ok" | "warn" | "bad" | "none";
/** One-line verdict on the loader's last game launch (from last-run.json). */
export function lastRunSummary(r: LoaderLastRun | null): { health: Health; text: string } {
  if (!r) return { health: "none", text: "The ModForge Loader has not run yet. Start GTA V once after installing it." };
  if (r.battleye) return { health: "warn", text: "BattlEye was present, so the loader loaded nothing (by design)." };
  if (!r.forwarded) return { health: "bad", text: `The loader could not reach the system DirectInput library. ${r.forwardError}`.trim() };
  const rt = r.plugins.find((p) => p.file.toLowerCase() === "modforge_runtime.asi");
  if (r.mode === "pass-through") return { health: "warn", text: `Safe mode (pass-through): nothing was loaded. ${r.modeReason}.` };
  if (!rt) return { health: "warn", text: "modforge_runtime.asi was not found next to GTA5.exe. Install the runtime first." };
  if (rt.outcome === "initialised") return { health: "ok", text: `Runtime loaded and started in ${rt.millis} ms (${r.mode} mode).` };
  return { health: "bad", text: `Runtime ${rt.outcome}${rt.detail ? ": " + rt.detail : ""}.` };
}

export const SAFE_MODES = [
  { id: null, label: "Normal", desc: "Load the ModForge Runtime." },
  { id: "modforge-only", label: "ModForge only", desc: "Load only ModForge's own runtime (same as normal in this version)." },
  { id: "pass-through", label: "Pass-through", desc: "Load nothing. DirectInput still works; use this to rule the loader out." },
] as const;

// ---------------------------------------------------------------------------------------------------- Runtime Centre tabs
export const TABS = [
  { id: "overview", label: "Overview" },
  { id: "components", label: "Components" },
  { id: "updates", label: "Updates" },
  { id: "recovery", label: "Recovery" },
  { id: "advanced", label: "Advanced" },
] as const;
export type TabId = (typeof TABS)[number]["id"];

export type Tone = "ok" | "warn" | "bad" | "plain";

/** The headline for the Overview tab: one sentence and one tone, in priority order. */
export function overviewHeadline(s: RuntimeStatus): { tone: Tone; text: string } {
  if (s.bundleError) return { tone: "bad", text: "This build of ModForge is missing its runtime files. Reinstall ModForge." };
  if (!s.gameFolder) return { tone: "warn", text: "GTA V Legacy was not found. Add it under Games first." };
  const ins = s.inspection;
  if (!ins || ins.edition !== "legacy") return { tone: "warn", text: "The game folder is not GTA V Legacy." };
  if (s.loaded && s.loaded.kind === "loadedCurrent") return { tone: "ok", text: s.loadedText };
  if (s.loaded && (s.loaded.kind === "loadedOlder" || s.loaded.kind === "loadedUnreported" || s.loaded.kind === "loadedButFileChanged")) return { tone: "bad", text: s.loadedText };
  if (!s.autoUpToDate) return { tone: "warn", text: `${s.autoLabel}. Close GTA V, then use the button below.` };
  if (s.loaded && s.loaded.kind === "notLoaded") return { tone: "warn", text: s.loadedText };
  return { tone: s.loaded?.kind === "lastSession" && s.loaded.current ? "ok" : "plain", text: s.loadedText || "Installed and verified. Start GTA V Legacy in Story Mode to confirm the connection." };
}

/** Whether the Install or update button should be offered, and what it should say. */
export function mainAction(s: RuntimeStatus, busy: boolean): { label: string; disabled: boolean; why?: string } {
  const label = s.autoUpToDate ? "Everything is up to date" : s.autoLabel || "Install or update";
  if (busy) return { label, disabled: true };
  if (s.bundleError || !s.gameFolder || !s.bundle) return { label, disabled: true, why: s.bundleError ?? "GTA V Legacy was not found." };
  if (s.gameRunning) return { label, disabled: true, why: "Close GTA V first. Nothing is changed while the game runs." };
  if (s.autoUpToDate) return { label, disabled: true };
  return { label, disabled: false };
}

export interface ComponentRow { name: string; detail: string; status: string; tone: Tone }
/** The Components tab: every component and where it stands. Nothing here is invented: planned items say so. */
export function componentRows(s: RuntimeStatus): ComponentRow[] {
  const ins = s.inspection, b = s.bundle, l = s.loader;
  const loader: ComponentRow = !l ? { name: "ModForge ASI Loader", detail: "First-party · experimental", status: "Unknown", tone: "plain" }
    : l.current === "modforge" ? { name: "ModForge ASI Loader", detail: `First-party · experimental · v${l.bundledVersion ?? "?"}`, status: "Installed", tone: "ok" }
    : l.current === "modforgeOlder" ? { name: "ModForge ASI Loader", detail: `First-party · experimental · an older build is installed, v${l.bundledVersion ?? "?"} is bundled`, status: "Update available", tone: "warn" }
    : l.current === "foreign" ? { name: "ModForge ASI Loader", detail: "First-party · experimental · another loader (not ModForge's) is in the game folder and is left untouched until you approve a migration", status: "Migration available", tone: "warn" }
    : { name: "ModForge ASI Loader", detail: `First-party · experimental · v${l.bundledVersion ?? "?"} bundled`, status: "Not installed", tone: "warn" };
  const runtime: ComponentRow = !ins || ins.runtime === "missing" ? { name: "ModForge Core Runtime", detail: `First-party · v${b?.version ?? "?"} bundled`, status: "Not installed", tone: "warn" }
    : ins.runtime === "current" ? { name: "ModForge Core Runtime", detail: `First-party · v${b?.version ?? "?"}`, status: "Installed", tone: "ok" }
    : { name: "ModForge Core Runtime", detail: `First-party · installed file differs from the bundled v${b?.version ?? "?"}`, status: "Update available", tone: "warn" };
  return [loader, runtime,
    { name: "ModForge Live (in-game menu)", detail: "First-party · part of the runtime · Story Mode, display only; game functions stay disabled", status: s.loaded?.kind === "loadedCurrent" ? "Loaded" : "Ships with the runtime", tone: s.loaded?.kind === "loadedCurrent" ? "ok" : "plain" },
    { name: "Native Game API", detail: "First-party · planned, not available", status: "Planned", tone: "plain" },
    { name: "Script Framework", detail: "First-party · planned, not available", status: "Planned", tone: "plain" }];
}

export interface VersionRow { what: string; value: string; tone: Tone }
/** The Updates tab: bundled vs installed vs actually running, side by side. */
export function versionRows(s: RuntimeStatus): VersionRow[] {
  const b = s.bundle, ins = s.inspection;
  const running = s.loadedIdentity ? `v${s.loadedIdentity.version}` : s.loaded?.kind === "loadedUnreported" ? "an older runtime that does not report its version (0.4.26 or earlier)" : s.gameRunning ? "not reporting" : "game not running";
  const last = s.lastSession ? `v${s.lastSession.version}` : "none recorded";
  return [
    { what: "Bundled with this app", value: `v${b?.version ?? "?"}`, tone: "plain" },
    { what: "Runtime in the game folder", value: !ins || ins.runtime === "missing" ? "not installed" : ins.runtime === "current" ? `v${b?.version ?? "?"} (matches)` : "differs from the bundled one", tone: !ins || ins.runtime === "missing" ? "warn" : ins.runtime === "current" ? "ok" : "warn" },
    { what: "Loader in the game folder", value: s.loader ? KIND_LABEL[s.loader.current] : "unknown", tone: s.loader?.current === "modforge" ? "ok" : "warn" },
    { what: "Running inside GTA V now", value: running, tone: s.loaded?.kind === "loadedCurrent" ? "ok" : s.loaded && s.loaded.kind !== "lastSession" && s.loaded.kind !== "neverLoaded" ? "warn" : "plain" },
    { what: "Loaded in the last session", value: last, tone: "plain" },
  ];
}

/** Plain wording for the overlay recovery codes, for the Recovery tab. */
export function recoveryTitle(reason: string): string {
  return ({ gameMinimised: "The game was minimised", gameNotResponding: "The game stopped responding", gameWindowChanged: "The game window changed", screenWentBlack: "The screen went black", drawFailures: "The overlay could not draw", internalErrors: "The overlay had internal errors" } as Record<string, string>)[reason] ?? "The overlay switched itself off";
}

export function verdictNeedsRestart(v: LoadedVerdict | null): boolean { return !!v && (v.kind === "loadedButFileChanged"); }
