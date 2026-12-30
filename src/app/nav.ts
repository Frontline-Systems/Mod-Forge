/** Navigation model for ModForge 2.0. Pure data and logic (no React), so it is unit tested. */

/**
 * Where a module stands. The interface shows this next to the page title and in the sidebar.
 * - ready: built for 2.0
 * - carried: the working 0.4 tool, kept until its own 2.0 phase
 * - planned: not built; the page says so and does nothing else
 */
export type Stage = "ready" | "carried" | "planned";
export interface NavItem {
  id: string; label: string; to: string; icon: string; stage: Stage;
  /** The development phase that builds or rebuilds it (docs/ROADMAP.md). */
  phase?: number;
  /** Extra words the command palette finds it by. */
  words?: string;
}
export interface NavGroup { id: string; title: string; icon: string; items: NavItem[] }

export const GROUPS: NavGroup[] = [
  { id: "platform", title: "Platform", icon: "home", items: [
    { id: "overview", label: "Overview", to: "/overview", icon: "home", stage: "ready", words: "home start dashboard" },
    { id: "library", label: "Games Library", to: "/library", icon: "library", stage: "carried", phase: 2, words: "games steam epic rockstar scan installed" },
    { id: "discover", label: "Discover", to: "/discover", icon: "compass", stage: "planned", phase: 9, words: "browse find new" },
  ] },
  { id: "tools", title: "Gaming tools", icon: "wrench", items: [
    { id: "saves", label: "Save Studio", to: "/saves", icon: "saves", stage: "carried", phase: 5, words: "save files compare inspect" },
    { id: "graphics", label: "Graphics Studio", to: "/graphics", icon: "display", stage: "planned", phase: 3, words: "settings resolution dlss fsr presets" },
    { id: "mods", label: "Mod Centre", to: "/mods/overview", icon: "layers", stage: "carried", phase: 4, words: "install mods profiles conflicts dependencies" },
    { id: "files", label: "Game File Studio", to: "/studio", icon: "folder", stage: "carried", phase: 4, words: "rpf archive explorer files" },
    { id: "performance", label: "Performance Centre", to: "/performance", icon: "gauge", stage: "planned", phase: 6, words: "fps benchmark frame time monitor" },
    { id: "hardware", label: "Hardware Centre", to: "/hardware", icon: "chip", stage: "planned", phase: 6, words: "cpu gpu ram drivers system" },
    { id: "repair", label: "Repair Centre", to: "/repair", icon: "wrench", stage: "carried", phase: 7, words: "fix broken verify" },
    { id: "backups", label: "Backup Centre", to: "/backups", icon: "shield", stage: "carried", phase: 7, words: "restore recovery" },
  ] },
  { id: "app", title: "Application", icon: "settings", items: [
    { id: "downloads", label: "Downloads", to: "/downloads", icon: "downloads", stage: "planned", phase: 4, words: "queue" },
    { id: "updates", label: "Updates", to: "/updates", icon: "refresh", stage: "ready", words: "version release channel new" },
    { id: "settings", label: "Settings", to: "/settings", icon: "settings", stage: "ready", words: "preferences options theme" },
    { id: "help", label: "Help and Support", to: "/help", icon: "help", stage: "ready", words: "logs report problem shortcuts about" },
  ] },
];

/** Working 0.4 tools that the 2.0 navigation does not list. Reached from Settings and the command palette. */
export const EXTRA: NavItem[] = [
  { id: "runtime", label: "Runtime Centre", to: "/runtime", icon: "terminal", stage: "carried", phase: 8, words: "loader asi in-game" },
  { id: "live", label: "ModForge Live", to: "/live", icon: "gamepad", stage: "carried", phase: 8, words: "in-game menu overlay" },
];

export const ALL: NavItem[] = [...GROUPS.flatMap((g) => g.items), ...EXTRA];
const root = (to: string) => "/" + to.split("/")[1];

export function stageLabel(i: Pick<NavItem, "stage" | "phase">): string | null {
  if (i.stage === "planned") return `Planned for Phase ${i.phase}`;
  if (i.stage === "carried") return `0.4 tool, 2.0 rebuild in Phase ${i.phase}`;
  return null;
}

export type Layout = "grouped" | "expandable" | "compact";
export type Spacing = "tight" | "normal" | "roomy";
export interface SidebarPrefs {
  layout: Layout; width: number; spacing: Spacing; icons: boolean; headings: boolean; planned: boolean; anim: boolean; collapsed: boolean; closed: string[];
}
export const WIDTH_MIN = 200, WIDTH_MAX = 320;

/** Read the stored string settings defensively: anything unrecognised falls back to the default. */
export function readPrefs(s: Record<string, string | undefined>): SidebarPrefs {
  const pick = <T extends string>(v: string | undefined, ok: readonly T[], d: T): T => (ok as readonly string[]).includes(v ?? "") ? (v as T) : d;
  const w = Number(s.sidebar_width);
  const ids = new Set(GROUPS.map((g) => g.id));
  return {
    layout: pick(s.sidebar_layout, ["grouped", "expandable", "compact"] as const, "grouped"),
    width: Number.isFinite(w) && w >= WIDTH_MIN && w <= WIDTH_MAX ? Math.round(w) : 256,
    spacing: pick(s.sidebar_spacing, ["tight", "normal", "roomy"] as const, "normal"),
    icons: s.sidebar_icons !== "false", headings: s.sidebar_headings !== "false", planned: s.sidebar_soon !== "false", anim: s.sidebar_anim !== "false",
    collapsed: s.sidebar_collapsed === "true",
    closed: (s.sidebar_groups ?? "").split(",").map((x) => x.trim()).filter((x) => ids.has(x)),
  };
}

/** Groups to draw. Planned modules can be hidden. */
export function visibleGroups(p: Pick<SidebarPrefs, "planned">): NavGroup[] {
  return p.planned ? GROUPS : GROUPS.map((g) => ({ ...g, items: g.items.filter((i) => i.stage !== "planned") }));
}

export function activeItem(path: string): NavItem | undefined {
  const r = "/" + (path.split("/")[1] ?? "");
  return ALL.find((i) => root(i.to) === r);
}
export function activeGroupId(path: string): string | null {
  const it = activeItem(path);
  return GROUPS.find((g) => g.items.some((i) => i.id === it?.id))?.id ?? null;
}
/** Collapsed-group list after toggling `id`. */
export function toggleClosed(closed: string[], id: string): string[] {
  return closed.includes(id) ? closed.filter((x) => x !== id) : [...closed, id];
}
/** Open the group that holds the active page, leaving others as the user left them. */
export function revealActive(closed: string[], path: string): string[] {
  const g = activeGroupId(path);
  return g && closed.includes(g) ? closed.filter((x) => x !== g) : closed;
}
