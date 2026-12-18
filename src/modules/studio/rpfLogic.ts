import type { RpfEntry } from "../../lib/api";

/** Pure helpers for browsing an archive's folder tree. No UI, no I/O. */
export interface Crumb { index: number; name: string }

export function breadcrumbs(entries: RpfEntry[], dir: number): Crumb[] {
  const out: Crumb[] = [];
  let cur: number | null = dir;
  let guard = 0;
  while (cur !== null && guard++ < 64) {
    const e: RpfEntry | undefined = entries[cur];
    if (!e) break;
    out.push({ index: cur, name: cur === 0 ? "Archive root" : e.name });
    cur = e.parent;
  }
  return out.reverse();
}

/** Folders first, then files, each alphabetical. */
export function listDir(entries: RpfEntry[], dir: number): RpfEntry[] {
  const kids = (entries[dir]?.children ?? []).map((i) => entries[i]).filter((e): e is RpfEntry => !!e);
  return kids.sort((a, b) => (a.kind === "directory" ? 0 : 1) - (b.kind === "directory" ? 0 : 1) || a.name.toLowerCase().localeCompare(b.name.toLowerCase()));
}

export type Support = { label: "Extractable" | "Listed only" | "Folder"; tone: "ok" | "warn" | "plain" };
export function supportOf(e: RpfEntry): Support {
  if (e.kind === "directory") return { label: "Folder", tone: "plain" };
  return e.supported ? { label: "Extractable", tone: "ok" } : { label: "Listed only", tone: "warn" };
}

export function countFiles(entries: RpfEntry[], dir: number): { files: number; bytes: number } {
  let files = 0, total = 0;
  const stack = [dir];
  const seen = new Set<number>();
  while (stack.length) {
    const d = stack.pop() as number;
    if (seen.has(d)) continue;
    seen.add(d);
    for (const c of entries[d]?.children ?? []) {
      const e = entries[c];
      if (!e) continue;
      if (e.kind === "directory") stack.push(c); else { files += 1; total += e.size; }
    }
  }
  return { files, bytes: total };
}

/** Filter by name across the whole archive (case-insensitive), capped. */
export function search(entries: RpfEntry[], q: string, cap = 200): RpfEntry[] {
  const s = q.trim().toLowerCase();
  if (!s) return [];
  const out: RpfEntry[] = [];
  for (const e of entries) { if (e.index !== 0 && e.path.toLowerCase().includes(s)) { out.push(e); if (out.length >= cap) break; } }
  return out;
}
