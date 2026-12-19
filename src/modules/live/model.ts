// ModForge Live: the shared menu model. Pure data and logic, no React, so it can be tested on its own.
// Everything here is a SIMULATION for the Desktop preview. No game function exists yet; the Native Game API is not built.

export type LayoutId = "A" | "B" | "C";
export const LAYOUTS: { id: LayoutId; name: string; blurb: string }[] = [
  { id: "A", name: "Compact", blurb: "Traditional vertical navigation with minimal gameplay obstruction." },
  { id: "B", name: "Control panel", blurb: "Modern sidebar navigation with detailed customisation panels. The default." },
  { id: "C", name: "Controller", blurb: "Large tiled interface designed for controller navigation." },
];

export type IconKey =
  | "person" | "hanger" | "car" | "pin" | "plane" | "save" | "code" | "siren" | "gear" | "plus" | "sliders" | "wrench" | "bookmark" | "garage" | "dot";

export type SectionId = "player" | "wardrobe" | "vehicles" | "world" | "teleport" | "saves" | "scripts" | "emergency" | "settings";

/** `live` items work in the preview because they only change menu preferences. Everything else is a disabled game function. */
export interface MenuItem {
  id: string;
  label: string;
  icon?: IconKey;
  /** What the brief says this item will cover once it is implemented. Shown in the Desktop preview, not in the menu. */
  covers?: string;
  /** Jumps to another section (used so layout C, which has no Teleport tile, still reaches it). */
  goto?: SectionId;
  /** Preference this item changes, for the live settings items. */
  pref?: "layout" | "theme" | "transparency" | "size" | "animations";
  /** Only shown in layout C. */
  onlyC?: boolean;
}

export interface Section {
  id: SectionId;
  /** Layout A row label. */
  label: string;
  /** Layout B panel title. */
  title: string;
  /** Layout C tile label. */
  tile: string;
  icon: IconKey;
  items: MenuItem[];
  /** Optional expansion: only offered while it is installed. */
  optional?: boolean;
}

const it = (id: string, label: string, covers?: string, extra: Partial<MenuItem> = {}): MenuItem => ({ id, label, covers, ...extra });

export const SECTIONS: Section[] = [
  { id: "player", label: "Player & Character", title: "Player & Character", tile: "Player", icon: "person", items: [
    it("switch", "Character switching"), it("npc", "Play as supported NPCs"), it("health", "Health & armour"), it("stats", "Character statistics"),
    it("move", "Movement options"), it("abilities", "Character abilities"), it("presets", "Character presets"), it("restore", "Restore original character"),
  ] },
  { id: "wardrobe", label: "Wardrobe", title: "Wardrobe & Appearance", tile: "Wardrobe", icon: "hanger", items: [
    it("clothes", "Tops, trousers & footwear"), it("accessories", "Hats, glasses, gloves & accessories"), it("hair", "Hairstyles & facial hair"),
    it("npcfits", "Supported NPC outfits"), it("unlock", "Unlock supported clothing"), it("outfits", "Save, rename & delete outfits"),
    it("io", "Import & export outfit presets"), it("restore", "Restore original appearance"),
  ] },
  { id: "vehicles", label: "Vehicles", title: "Vehicle Studio", tile: "Vehicles", icon: "car", items: [
    it("spawn", "Spawn vehicle", "Searchable vehicle catalogue and spawning.", { icon: "plus" }),
    it("customise", "Customise vehicle", "Paint colours and liveries, performance upgrades, wheels and tyres, extras, emergency lights and sirens.", { icon: "sliders" }),
    it("repair", "Repair vehicle", "Vehicle repair and cleaning.", { icon: "wrench" }),
    it("saved", "Saved vehicles", "Save customised vehicles; import and export vehicle presets.", { icon: "bookmark" }),
    it("garage", "Garage manager", "Send vehicles to supported garages.", { icon: "garage" }),
  ] },
  { id: "world", label: "World", title: "World & Environment", tile: "World", icon: "pin", items: [
    it("weather", "Weather management"), it("time", "Time & date"), it("traffic", "Traffic density"), it("peds", "Pedestrian density"),
    it("events", "World events"), it("env", "Environmental presets"),
    it("tp-link", "Teleportation", "Opens Teleportation. Layout C has no Teleport tile, so it is reached from here.", { goto: "teleport", onlyC: true }),
  ] },
  { id: "teleport", label: "Teleport", title: "Teleportation", tile: "Teleport", icon: "plane", items: [
    it("locations", "Supported locations"), it("waypoint", "Waypoint teleportation"), it("search", "Search locations"),
    it("custom", "Save custom locations"), it("recent", "Recently visited"), it("back", "Return to previous location"),
  ] },
  { id: "saves", label: "Save Studio", title: "Live Save Studio", tile: "Live Saves", icon: "save", items: [
    it("link", "ModForge Desktop link", "Real-time communication with ModForge Desktop."), it("stats", "Character statistics"), it("money", "Character money"),
    it("select", "Save selection & management"), it("backups", "Backup management"), it("presets", "Character & vehicle presets"),
    it("persist", "Persist changes to the save", "Persist supported changes through the game's save system, with a clear line between temporary and permanent changes."),
  ] },
  { id: "scripts", label: "Scripts & Mods", title: "Scripts & Mods", tile: "Scripts", icon: "code", items: [
    it("installed", "Installed scripts"), it("settings", "Script settings"), it("toggle", "Enable / disable scripts"), it("reload", "Reload scripts"),
    it("perms", "Script permissions"), it("errors", "Error reporting"), it("perf", "Performance monitoring"), it("safe", "Safe Mode"),
  ] },
  { id: "emergency", label: "Emergency Response", title: "Emergency Response", tile: "Emergency", icon: "siren", optional: true, items: [
    it("duty", "On duty / off duty", "Police, fire and rescue, ambulance, recovery services."), it("dispatch", "Dispatch & callouts"), it("backup", "Backup requests"),
    it("stops", "Traffic stops"), it("arrests", "Arrest & prisoner management"), it("incidents", "Incident management"), it("recovery", "Vehicle recovery"),
    it("equipment", "Emergency equipment"), it("mdt", "MDT integration"),
  ] },
  { id: "settings", label: "Settings", title: "Settings", tile: "Settings", icon: "gear", items: [
    it("layout", "Menu layout", "Switches layout without restarting the game.", { pref: "layout", icon: "sliders" }),
    it("theme", "Colour theme", "Independent of the layout.", { pref: "theme", icon: "sliders" }),
    it("transparency", "Transparency", undefined, { pref: "transparency", icon: "sliders" }),
    it("size", "Menu size", undefined, { pref: "size", icon: "sliders" }),
    it("animations", "Animations", undefined, { pref: "animations", icon: "sliders" }),
  ] },
];

export function visibleSections(prefs: Pick<Prefs, "emergencyInstalled">): Section[] {
  return SECTIONS.filter((s) => !s.optional || prefs.emergencyInstalled);
}
/** The top-level entries each layout shows. Layout C has no Teleport tile; Teleportation is reached from World. */
export function rootSections(layout: LayoutId, prefs: Pick<Prefs, "emergencyInstalled">): Section[] {
  const v = visibleSections(prefs);
  return layout === "C" ? v.filter((s) => s.id !== "teleport") : v;
}
export function itemsOf(section: Section, layout: LayoutId): MenuItem[] {
  return section.items.filter((i) => !i.onlyC || layout === "C");
}
export function sectionById(id: SectionId): Section {
  return SECTIONS.find((s) => s.id === id) ?? SECTIONS[0];
}

/** Sample rows from the supplied design. Clearly simulated: they are not read from any game. */
export const SIMULATED_SAVED_VEHICLES = ["Coastline GT", "Ridgeback SUV", "Valley Pickup", "Metro Sport", "Utility Van"];

// ------------------------------------------------------------------ games and adapters
export type GameSupport = "preview" | "planned";
export interface GameAdapterInfo { id: string; name: string; support: GameSupport; note: string }
/** Each game gets its own adapter that decides which features exist. None has native functions yet. */
export const GAME_ADAPTERS: GameAdapterInfo[] = [
  { id: "gta5-legacy", name: "GTA V Legacy", support: "preview", note: "Initial target. Story Mode only. The menu is a simulation until the ModForge ASI Loader and Native Game API exist." },
  { id: "gta5-enhanced", name: "GTA V Enhanced", support: "planned", note: "Planned. Its mod layout has not been verified, so no feature list is claimed." },
  { id: "rdr2", name: "Red Dead Redemption 2", support: "planned", note: "Planned. No feature list is claimed until an adapter is written and verified." },
];

// ------------------------------------------------------------------ themes
export interface MenuTheme { id: string; name: string; accent: string; hot: string; bg: string; seasonal?: boolean }
export const MENU_THEMES: MenuTheme[] = [
  { id: "red", name: "ModForge Red", accent: "#d92b30", hot: "#ee3a3f", bg: "#17181b" },
  { id: "midnight", name: "Midnight Blue", accent: "#2f6fe0", hot: "#4b86f0", bg: "#11161f" },
  { id: "emerald", name: "Emerald Green", accent: "#1fa66a", hot: "#2fc582", bg: "#101a16" },
  { id: "purple", name: "Royal Purple", accent: "#7c4ddb", hot: "#9366ee", bg: "#161320" },
  { id: "mono", name: "Monochrome", accent: "#d6d6d6", hot: "#ffffff", bg: "#161616" },
  { id: "amber", name: "Amber", accent: "#f0a020", hot: "#ffb73d", bg: "#1b1710" },
  { id: "halloween", name: "Halloween", accent: "#f2711c", hot: "#ff8a3d", bg: "#171110", seasonal: true },
  { id: "christmas", name: "Christmas", accent: "#c8102e", hot: "#e2283f", bg: "#0f1a14", seasonal: true },
];
export function themeById(id: string): MenuTheme { return MENU_THEMES.find((t) => t.id === id) ?? MENU_THEMES[0]; }

const HEX = /^#[0-9a-f]{6}$/i;
export const isHex = (s: unknown): s is string => typeof s === "string" && HEX.test(s);
/** Readable text colour for a background: dark on light accents (Monochrome, Amber), white otherwise. */
export function onColor(hex: string): "#ffffff" | "#111111" {
  if (!isHex(hex)) return "#ffffff";
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  return lum > 0.4 ? "#111111" : "#ffffff";
}

// ------------------------------------------------------------------ controls
export type ActionId = "open" | "up" | "down" | "left" | "right" | "select" | "back" | "layout" | "tabPrev" | "tabNext";
export const ACTIONS: { id: ActionId; label: string }[] = [
  { id: "open", label: "Open / close menu" }, { id: "up", label: "Move up" }, { id: "down", label: "Move down" }, { id: "left", label: "Move left" },
  { id: "right", label: "Move right" }, { id: "select", label: "Select" }, { id: "back", label: "Back" }, { id: "layout", label: "Next layout" },
  { id: "tabPrev", label: "Previous section" }, { id: "tabNext", label: "Next section" },
];
export type Device = "keyboard" | "controller";
export type Binds = Record<ActionId, { keyboard: string; controller: string }>;
export const DEFAULT_BINDS: Binds = {
  open: { keyboard: "F5", controller: "LB+RB" }, up: { keyboard: "ArrowUp", controller: "DPadUp" }, down: { keyboard: "ArrowDown", controller: "DPadDown" },
  left: { keyboard: "ArrowLeft", controller: "DPadLeft" }, right: { keyboard: "ArrowRight", controller: "DPadRight" }, select: { keyboard: "Enter", controller: "A" },
  back: { keyboard: "Backspace", controller: "B" }, layout: { keyboard: "F7", controller: "Y" }, tabPrev: { keyboard: "KeyQ", controller: "LB" }, tabNext: { keyboard: "KeyE", controller: "RB" },
};
export const PAD_BUTTONS = ["A", "B", "X", "Y", "LB", "RB", "LT", "RT", "View", "Menu", "L3", "R3", "DPadUp", "DPadDown", "DPadLeft", "DPadRight"] as const;
export function keyLabel(code: string): string {
  if (!code) return "Unbound";
  if (code.startsWith("Key")) return code.slice(3);
  if (code.startsWith("Digit")) return code.slice(5);
  const map: Record<string, string> = { ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→", Escape: "Esc", Space: "Space", Backquote: "`" };
  return map[code] ?? code;
}
/** Two actions on the same input on the same device. Chords such as "LB+RB" only conflict when identical. */
export interface BindConflict { device: Device; input: string; actions: ActionId[] }
export function findConflicts(b: Binds): BindConflict[] {
  const out: BindConflict[] = [];
  for (const device of ["keyboard", "controller"] as Device[]) {
    const by = new Map<string, ActionId[]>();
    for (const a of ACTIONS) {
      const v = b[a.id][device];
      if (!v) continue;
      by.set(v, [...(by.get(v) ?? []), a.id]);
    }
    for (const [input, actions] of by) if (actions.length > 1) out.push({ device, input, actions });
  }
  return out;
}

// ------------------------------------------------------------------ preferences
export type Corner = "top-left" | "top-right" | "bottom-left" | "bottom-right";
export interface Prefs {
  v: 1;
  gameId: string;
  layout: LayoutId;
  theme: string;
  /** Overrides on top of the theme. null = use the theme's colour. */
  accent: string | null;
  background: string | null;
  transparency: number; // 40..100 (% opaque)
  size: number; // 70..130 (%)
  posX: "left" | "center" | "right";
  posY: "top" | "middle" | "bottom";
  /** Fine position, in pixels at 1080p, added to the corner/edge chosen above. Scales with the menu. */
  offsetX: number; // -600..600
  offsetY: number; // -400..400
  fontScale: number; // 85..140
  animations: boolean;
  sounds: boolean;
  notifyPos: Corner;
  openMode: "toggle" | "hold";
  /** Show the menu inside the game at all. */
  ingameEnabled: boolean;
  /** poll (default): the menu never takes focus, so the game keeps rendering; the game still sees the keys. focus: the menu takes keyboard focus while open (can pause or blank a borderless game). */
  inputMode: "focus" | "poll";
  /** Focus mode only counts when the person chose it themselves (v0.4.27+). Older builds saved "focus" as a silent default, which can blank a borderless game, so a saved "focus" without this flag is treated as poll. */
  focusChosen: boolean;
  navSpeed: number; // 1..5
  highContrast: boolean;
  reduceMotion: boolean;
  /** Simulates the optional Emergency Response expansion being installed. */
  emergencyInstalled: boolean;
  lastSection: SectionId;
  binds: Binds;
}
export const DEFAULT_PREFS: Prefs = {
  v: 1, gameId: "gta5-legacy", layout: "B", theme: "red", accent: null, background: null, transparency: 92, size: 100, posX: "left", posY: "top", offsetX: 0, offsetY: 0,
  fontScale: 100, animations: true, sounds: false, notifyPos: "top-right", openMode: "toggle", ingameEnabled: true, inputMode: "poll", focusChosen: false, navSpeed: 3, highContrast: false, reduceMotion: false,
  emergencyInstalled: true, lastSection: "vehicles", binds: DEFAULT_BINDS,
};

const clamp = (n: unknown, lo: number, hi: number, d: number) => (typeof n === "number" && Number.isFinite(n) ? Math.min(hi, Math.max(lo, Math.round(n))) : d);
const oneOf = <T extends string>(v: unknown, allowed: readonly T[], d: T): T => (allowed.includes(v as T) ? (v as T) : d);
const bool = (v: unknown, d: boolean) => (typeof v === "boolean" ? v : d);
const bindStr = (v: unknown, d: string) => (typeof v === "string" && v.length <= 24 && !/[\u0000-\u001f]/.test(v) ? v : d);

/** Turn whatever was stored into valid preferences. Unknown or invalid fields fall back to defaults, so a bad value can never break the menu. */
export function sanitise(raw: unknown): Prefs {
  const r = (raw && typeof raw === "object" ? raw : {}) as Record<string, unknown>;
  const D = DEFAULT_PREFS;
  const bin = (r.binds && typeof r.binds === "object" ? r.binds : {}) as Record<string, Record<string, unknown>>;
  const binds = {} as Binds;
  for (const a of ACTIONS) binds[a.id] = { keyboard: bindStr(bin[a.id]?.keyboard, D.binds[a.id].keyboard), controller: bindStr(bin[a.id]?.controller, D.binds[a.id].controller) };
  const knownGames = GAME_ADAPTERS.map((g) => g.id);
  return {
    v: 1,
    gameId: oneOf(r.gameId, knownGames, D.gameId),
    layout: oneOf(r.layout, ["A", "B", "C"] as const, D.layout),
    theme: MENU_THEMES.some((t) => t.id === r.theme) ? (r.theme as string) : D.theme,
    accent: isHex(r.accent) ? r.accent : null,
    background: isHex(r.background) ? r.background : null,
    transparency: clamp(r.transparency, 40, 100, D.transparency),
    size: clamp(r.size, 70, 130, D.size),
    posX: oneOf(r.posX, ["left", "center", "right"] as const, D.posX),
    posY: oneOf(r.posY, ["top", "middle", "bottom"] as const, D.posY),
    fontScale: clamp(r.fontScale, 85, 140, D.fontScale),
    animations: bool(r.animations, D.animations),
    sounds: bool(r.sounds, D.sounds),
    notifyPos: oneOf(r.notifyPos, ["top-left", "top-right", "bottom-left", "bottom-right"] as const, D.notifyPos),
    openMode: oneOf(r.openMode, ["toggle", "hold"] as const, D.openMode),
    ingameEnabled: bool(r.ingameEnabled, D.ingameEnabled),
    inputMode: bool(r.focusChosen, false) ? oneOf(r.inputMode, ["focus", "poll"] as const, D.inputMode) : "poll",
    focusChosen: bool(r.focusChosen, false) && r.inputMode === "focus",
    offsetX: clamp(r.offsetX, -600, 600, 0),
    offsetY: clamp(r.offsetY, -400, 400, 0),
    navSpeed: clamp(r.navSpeed, 1, 5, D.navSpeed),
    highContrast: bool(r.highContrast, D.highContrast),
    reduceMotion: bool(r.reduceMotion, D.reduceMotion),
    emergencyInstalled: bool(r.emergencyInstalled, D.emergencyInstalled),
    lastSection: SECTIONS.some((s) => s.id === r.lastSection) ? (r.lastSection as SectionId) : D.lastSection,
    binds,
  };
}
export function parsePrefs(text: string): Prefs {
  try { return sanitise(JSON.parse(text)); } catch { return DEFAULT_PREFS; }
}
export const serialisePrefs = (p: Prefs): string => JSON.stringify(p);

/** Cycle helpers for the live settings items. */
export function cyclePref(p: Prefs, which: NonNullable<MenuItem["pref"]>): Prefs {
  switch (which) {
    case "layout": return { ...p, layout: p.layout === "A" ? "B" : p.layout === "B" ? "C" : "A" };
    case "theme": { const i = MENU_THEMES.findIndex((t) => t.id === p.theme); return { ...p, theme: MENU_THEMES[(i + 1) % MENU_THEMES.length].id, accent: null }; }
    case "transparency": return { ...p, transparency: p.transparency <= 50 ? 100 : p.transparency - 10 };
    case "size": return { ...p, size: p.size >= 130 ? 70 : p.size + 10 };
    case "animations": return { ...p, animations: !p.animations };
  }
}
export function prefValue(p: Prefs, which: NonNullable<MenuItem["pref"]>): string {
  switch (which) {
    case "layout": return `${p.layout} · ${LAYOUTS.find((l) => l.id === p.layout)!.name}`;
    case "theme": return themeById(p.theme).name;
    case "transparency": return `${p.transparency}%`;
    case "size": return `${p.size}%`;
    case "animations": return p.animations && !p.reduceMotion ? "On" : "Off";
  }
}
