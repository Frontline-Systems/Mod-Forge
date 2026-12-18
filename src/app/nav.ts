/** Icon names are plain strings here so this file stays free of React; the sidebar checks them against the icon set. */
export type IconName = string;

/** Navigation model for the sidebar. Pure data and logic: no React, so it is unit tested. */
export interface NavItem { id: string; label: string; to?: string; icon: IconName; soon?: boolean; match: (path: string, search: string) => boolean }
export interface NavGroup { id: string; title: string; icon: IconName | null; items: NavItem[]; /** Shown under its own heading in B, but ungrouped. */ plain?: boolean; soon?: boolean; bottom?: boolean }
const at = (p: string) => (path: string) => path.startsWith(p);

export const GROUPS: NavGroup[] = [
  { id: "library", title: "Library", icon: null, plain: true, items: [
    { id: "overview", label: "Overview", to: "/overview", icon: "home", match: at("/overview") },
    { id: "games", label: "Games", to: "/library", icon: "gamepad", match: at("/library") },
    { id: "downloads", label: "Downloads", to: "/downloads", icon: "tray", match: at("/downloads") },
  ] },
  { id: "modding", title: "Modding", icon: "layers", items: [
    { id: "mods", label: "Mods Centre", to: "/mods/overview", icon: "layers", match: at("/mods") },
    { id: "studio", label: "Game File Studio", to: "/studio", icon: "studio", match: at("/studio") },
    { id: "repair", label: "Repair Centre", to: "/repair", icon: "wrench", match: at("/repair") },
    { id: "backups", label: "Backups", to: "/backups", icon: "backups", match: at("/backups") },
  ] },
  { id: "ingame", title: "In-Game", icon: "gamepad", items: [
    { id: "runtime", label: "Runtime Centre", to: "/runtime", icon: "terminal", match: at("/runtime") },
    { id: "live", label: "ModForge Live", to: "/live", icon: "gamepad", match: at("/live") },
    { id: "saves", label: "Save Studio", to: "/saves", icon: "grid", match: at("/saves") },
  ] },
  { id: "soon", title: "Coming Soon", icon: null, soon: true, items: [
    { id: "fivem", label: "FiveM Centre", icon: "terminal", soon: true, match: () => false },
    { id: "audio", label: "Audio Studio", icon: "sliders", soon: true, match: () => false },
    { id: "store", label: "ModForge Store", icon: "tray", soon: true, match: () => false },
  ] },
  { id: "bottom", title: "", icon: null, bottom: true, items: [
    { id: "settings", label: "Settings", to: "/settings", icon: "gear", match: (p, s) => p.startsWith("/settings") && !/[?&]s=(advanced|about)\b/.test(s) },
    { id: "logs", label: "Logs & Diagnostics", to: "/settings?s=advanced", icon: "saves", match: (p, s) => p.startsWith("/settings") && /[?&]s=advanced\b/.test(s) },
    { id: "about", label: "About ModForge", to: "/settings?s=about", icon: "info", match: (p, s) => p.startsWith("/settings") && /[?&]s=about\b/.test(s) },
  ] },
];

export type Layout = "grouped" | "expandable" | "compact";
export type Spacing = "tight" | "normal" | "roomy";
export interface SidebarPrefs {
  layout: Layout; width: number; spacing: Spacing; icons: boolean; headings: boolean; soon: boolean; anim: boolean; collapsed: boolean; labels: boolean; closed: string[];
}
export const WIDTH_MIN = 200, WIDTH_MAX = 320;

/** Read the stored string settings defensively: anything unrecognised falls back to the default. */
export function readPrefs(s: Record<string, string | undefined>): SidebarPrefs {
  const pick = <T extends string>(v: string | undefined, ok: readonly T[], d: T): T => (ok as readonly string[]).includes(v ?? "") ? (v as T) : d;
  const w = Number(s.sidebar_width);
  const ids = new Set(GROUPS.map((g) => g.id));
  return {
    layout: pick(s.sidebar_layout, ["grouped", "expandable", "compact"] as const, "grouped"),
    width: Number.isFinite(w) && w >= WIDTH_MIN && w <= WIDTH_MAX ? Math.round(w) : 236,
    spacing: pick(s.sidebar_spacing, ["tight", "normal", "roomy"] as const, "normal"),
    icons: s.sidebar_icons !== "false", headings: s.sidebar_headings !== "false", soon: s.sidebar_soon !== "false", anim: s.sidebar_anim !== "false",
    collapsed: s.sidebar_collapsed === "true", labels: s.sidebar_labels === "true",
    closed: (s.sidebar_groups ?? "").split(",").map((x) => x.trim()).filter((x) => ids.has(x)),
  };
}

/** Groups to draw. Coming Soon can be hidden; the bottom block is always kept. */
export function visibleGroups(p: Pick<SidebarPrefs, "soon">): NavGroup[] {
  return GROUPS.filter((g) => !g.soon || p.soon);
}

export function activeItem(path: string, search: string): NavItem | undefined {
  return GROUPS.flatMap((g) => g.items).find((i) => i.match(path, search));
}
export function activeGroupId(path: string, search: string): string | null {
  return GROUPS.find((g) => g.items.some((i) => i.match(path, search)))?.id ?? null;
}

/** Collapsed-group list after toggling `id`. */
export function toggleClosed(closed: string[], id: string): string[] {
  return closed.includes(id) ? closed.filter((x) => x !== id) : [...closed, id];
}
/** Open the group that holds the active page, leaving others as the user left them. */
export function revealActive(closed: string[], path: string, search: string): string[] {
  const g = activeGroupId(path, search);
  return g && closed.includes(g) ? closed.filter((x) => x !== g) : closed;
}
