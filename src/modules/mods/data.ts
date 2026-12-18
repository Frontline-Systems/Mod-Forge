import { useCallback, useEffect, useState } from "react";
import { installer, studio, type DepStatus, type ModRecord, type StudioContext } from "../../lib/api";
export * from "./logic";

export interface DepRow { name: string; minVersion: string | null; optional: boolean; state: DepStatus["state"]; found: DepStatus["found"]; notes: string[]; requiredBy: { id: string; name: string; installed: boolean }[] }
export interface DepScan { rows: DepRow[]; mods: ModRecord[]; failed: number }

/**
 * Reads each mod's requirements through the same command the mod details dialog uses (mod_details) and groups them by dependency.
 * Nothing is cached or invented: if a mod's details cannot be read it is counted in `failed` and shown as such.
 */
export function useDepScan(ctx: StudioContext) {
  const [scan, setScan] = useState<DepScan | null>(null);
  const [busy, setBusy] = useState(true);
  const id = ctx.installation.id, game = ctx.game.id;
  const reload = useCallback(async () => {
    setBusy(true);
    try {
      const mods = (await studio.modList()).filter((m) => m.gameId === game);
      const byName = new Map<string, DepRow>();
      let failed = 0;
      for (const m of mods) {
        let d;
        try { d = await installer.details(m.id, id); } catch { failed += 1; continue; }
        for (const s of d.depStatus) {
          const key = s.name.toLowerCase();
          const row = byName.get(key) ?? { name: s.name, minVersion: s.minVersion, optional: true, state: s.state, found: s.found, notes: [], requiredBy: [] };
          // A dependency is only optional if every mod that lists it says so; the worst state wins.
          row.optional = row.optional && s.optional;
          const rank = { satisfied: 0, "not-installed": 1, "too-old": 2, missing: 3 } as const;
          if (rank[s.state] > rank[row.state]) { row.state = s.state; row.found = s.found; }
          if (s.minVersion && (!row.minVersion || s.minVersion > row.minVersion)) row.minVersion = s.minVersion;
          if (s.note && !row.notes.includes(s.note)) row.notes.push(s.note);
          row.requiredBy.push({ id: m.id, name: m.name, installed: m.installed });
          byName.set(key, row);
        }
      }
      setScan({ rows: [...byName.values()].sort((a, b) => a.name.localeCompare(b.name)), mods, failed });
    } finally { setBusy(false); }
  }, [id, game]);
  useEffect(() => { void reload(); }, [reload]);
  return { scan, busy, reload };
}

/** Problems that block a requirement: not optional and not satisfied. */
export const isProblem = (r: DepRow) => !r.optional && r.state !== "satisfied";

