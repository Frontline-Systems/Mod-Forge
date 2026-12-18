// Pure logic for Mods Centre (no React, no Tauri) so it can be unit tested.
// ----- profile manifests (frontend-only: built from the existing profile commands) -----
export interface Manifest { format: "modforge-profile"; version: 1; name: string; note: string; gameId: string; mods: { id: string; name: string; version: string | null }[] }

export function buildManifest(name: string, note: string, gameId: string, mods: { modId: string; name: string; version: string | null }[]): Manifest {
  return { format: "modforge-profile", version: 1, name, note, gameId, mods: mods.map((m) => ({ id: m.modId, name: m.name, version: m.version })) };
}

/** Validates pasted manifest text. Returns the manifest or a plain-language reason it was rejected. */
export function parseManifest(text: string): { ok: true; m: Manifest } | { ok: false; reason: string } {
  let j: unknown;
  try { j = JSON.parse(text); } catch { return { ok: false, reason: "That is not valid JSON." }; }
  if (!j || typeof j !== "object") return { ok: false, reason: "That is not a profile manifest." };
  const o = j as Record<string, unknown>;
  if (o.format !== "modforge-profile" || o.version !== 1) return { ok: false, reason: "This is not a ModForge profile manifest (version 1)." };
  if (typeof o.name !== "string" || !o.name.trim() || o.name.length > 60) return { ok: false, reason: "The profile needs a name of up to 60 characters." };
  if (typeof o.gameId !== "string") return { ok: false, reason: "The manifest does not say which game it is for." };
  if (!Array.isArray(o.mods) || o.mods.length > 500) return { ok: false, reason: "The manifest's mod list is missing or too long." };
  const mods: Manifest["mods"] = [];
  for (const x of o.mods) {
    const m = x as Record<string, unknown>;
    if (!m || typeof m.id !== "string" || typeof m.name !== "string") return { ok: false, reason: "A mod entry in the manifest is malformed." };
    mods.push({ id: m.id, name: m.name.slice(0, 120), version: typeof m.version === "string" ? m.version : null });
  }
  return { ok: true, m: { format: "modforge-profile", version: 1, name: o.name.trim(), note: typeof o.note === "string" ? o.note.slice(0, 300) : "", gameId: o.gameId, mods } };
}

/** Which of a manifest's mods this library has (by id) and which it lacks. Only library copies can be added to a profile. */
export function matchManifest(m: Manifest, library: { id: string }[]) {
  const have = new Set(library.map((x) => x.id));
  return { present: m.mods.filter((x) => have.has(x.id)), absent: m.mods.filter((x) => !have.has(x.id)) };
}

export function compareSets(a: string[], b: string[]) {
  const A = new Set(a), B = new Set(b);
  return { onlyA: a.filter((x) => !B.has(x)), onlyB: b.filter((x) => !A.has(x)), both: a.filter((x) => B.has(x)) };
}

// ----- history categories -----
export type HistoryCat = "install" | "uninstall" | "update" | "repair" | "workspace" | "profile" | "recovery";
export const CAT_LABEL: Record<HistoryCat, string> = { install: "Installations", uninstall: "Uninstallations", update: "Updates", repair: "Repairs", workspace: "Workspace changes", profile: "Profile changes", recovery: "Recovery" };
export function opCategory(kind: string): HistoryCat | null {
  if (kind === "mod_import" || kind === "mod_install") return "install";
  if (kind === "mod_uninstall") return "uninstall";
  if (kind === "mod_repair") return "repair";
  if (kind === "mods_folder_prepare") return "workspace";
  if (kind.includes("update") || kind.includes("swap")) return "update";
  if (kind.includes("profile")) return "profile";
  if (kind.includes("recover")) return "recovery";
  return null;
}
