/** Matching for the command palette. Pure, so it is unit tested. */
export interface Command { id: string; label: string; hint: string; icon: string; words?: string }

/** Every typed word must appear somewhere. Names that start with the text come first, then names that contain it, then keywords. */
export function match<T extends Command>(all: T[], query: string, limit = 9): T[] {
  const q = query.trim().toLowerCase();
  if (!q) return all.slice(0, limit);
  const terms = q.split(/\s+/);
  const score = (c: T): number => {
    const label = c.label.toLowerCase();
    if (!terms.every((t) => `${label} ${c.hint} ${c.words ?? ""}`.toLowerCase().includes(t))) return 0;
    if (label.startsWith(q)) return 4;
    if (label.split(/\s+/).some((w) => w.startsWith(q))) return 3;
    return label.includes(q) ? 2 : 1;
  };
  return all.map((c, i) => ({ c, i, s: score(c) })).filter((x) => x.s > 0).sort((a, b) => b.s - a.s || a.i - b.i).slice(0, limit).map((x) => x.c);
}
