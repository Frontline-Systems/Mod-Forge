import type { LoaderInfo, LoaderKind, LoaderLastRun } from "../../lib/api";

export const KIND_LABEL: Record<LoaderKind, string> = { missing: "No loader installed", ultimate: "Ultimate ASI Loader (default)", modforge: "ModForge Loader (experimental)", other: "A loader ModForge did not install" };

/** Can the person ask to switch to the ModForge Loader from here, and if not, why. */
export function canOfferOwnLoader(i: LoaderInfo): { ok: boolean; why?: string } {
  if (!i.status) return { ok: false, why: i.bundleError ?? "GTA V Legacy was not found. Add it under Games first." };
  if (!i.status.modforgeLoaderAvailable) return { ok: false, why: "This build of ModForge does not include the ModForge Loader." };
  if (i.gameRunning) return { ok: false, why: "Close GTA V first." };
  if (i.status.current === "modforge") return { ok: false, why: "Already in use." };
  return { ok: true };
}

export type Health = "ok" | "warn" | "bad" | "none";
/** One-line verdict on the loader's last game launch (from last-run.json). */
export function lastRunSummary(r: LoaderLastRun | null): { health: Health; text: string } {
  if (!r) return { health: "none", text: "The ModForge Loader has not run yet. Start GTA V once after switching to it." };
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
