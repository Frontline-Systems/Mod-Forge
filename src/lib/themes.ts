/** Theme engine: semantic tokens -> CSS variables. Every page reads the variables, nothing is per-theme. */
export type Season = "halloween" | "christmas" | "newyear";
export interface Tokens { bg: string; surface: string; sidebar: string; border: string; text: string; primary: string; secondary: string; glow: number; gradient: number }
export interface ThemeDef { id: string; label: string; blurb: string; kind: "standard" | "seasonal" | "custom"; tokens: Tokens; swatches: string[]; isDefault?: boolean; season?: Season }

const T = (bg: string, surface: string, primary: string, secondary: string, extra: Partial<Tokens> = {}): Tokens => ({
  bg, surface, sidebar: bg, border: mix(surface, "#ffffff", 0.1), text: "#ECEBE8", primary, secondary, glow: 60, gradient: 60, ...extra,
});

export function mix(a: string, b: string, w: number): string {
  const p = (h: string) => { const n = parseInt(h.slice(1), 16); return [(n >> 16) & 255, (n >> 8) & 255, n & 255]; };
  const [x, y] = [p(a), p(b)];
  return "#" + x.map((v, i) => Math.round(v + (y[i] - v) * w).toString(16).padStart(2, "0")).join("");
}
export const rgbOf = (hex: string) => { const n = parseInt(hex.slice(1), 16); return `${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}`; };
export const validHex = (v: unknown): v is string => typeof v === "string" && /^#[0-9a-fA-F]{6}$/.test(v);
const lum = (h: string) => { const n = parseInt(h.slice(1), 16); return [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => { const s = v / 255; return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4; }).reduce((t, c, i) => t + c * [0.2126, 0.7152, 0.0722][i], 0); };
export const contrast = (a: string, b: string) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };

export const STANDARD: ThemeDef[] = [
  { id: "forge", label: "Forge Red", blurb: "The official ModForge theme. Sleek, bold and professional.", kind: "standard", isDefault: true, tokens: T("#101014", "#19191F", "#E51E35", "#FF6875"), swatches: ["#101014", "#19191F", "#E51E35", "#FF6875"] },
  { id: "graphite", label: "Graphite", blurb: "Neutral greys with a cool white accent. Lets game artwork lead.", kind: "standard", tokens: T("#141517", "#1D1F22", "#D7DCE2", "#FFFFFF"), swatches: ["#141517", "#1D1F22", "#D7DCE2", "#FFFFFF"] },
  { id: "midnight", label: "Midnight", blurb: "Deep navy surfaces with the ModForge red.", kind: "standard", tokens: T("#0B0F18", "#141A26", "#F0364B", "#FF8492"), swatches: ["#0B0F18", "#141A26", "#F0364B", "#FF8492"] },
  { id: "ember", label: "Ember", blurb: "Warm charcoal with a molten orange accent.", kind: "standard", tokens: T("#13100E", "#1E1916", "#F2701D", "#FFA25E"), swatches: ["#13100E", "#1E1916", "#F2701D", "#FFA25E"] },
  { id: "blue", label: "Electric Blue", blurb: "A clean, modern blue theme with a dynamic and premium look.", kind: "standard", tokens: T("#081525", "#101D30", "#008FFF", "#65D7FF"), swatches: ["#081525", "#101D30", "#008FFF", "#65D7FF"] },
  { id: "green", label: "Emerald Green", blurb: "A vibrant and professional green theme with a modern style.", kind: "standard", tokens: T("#091B15", "#14251E", "#00BD68", "#73FFAC"), swatches: ["#091B15", "#14251E", "#00BD68", "#73FFAC"] },
  { id: "purple", label: "Royal Purple", blurb: "A rich and stylish purple theme with a premium finish.", kind: "standard", tokens: T("#100D19", "#1C1628", "#A855F7", "#C084FC"), swatches: ["#100D19", "#1C1628", "#A855F7", "#C084FC"] },
  { id: "silver", label: "Titanium Silver", blurb: "A clean and refined theme with a modern metallic look.", kind: "standard", tokens: T("#101216", "#1C2026", "#A5ADB8", "#E2E8F0", { text: "#EEF1F5" }), swatches: ["#101216", "#1C2026", "#A5ADB8", "#E2E8F0"] },
  { id: "gold", label: "Black & Gold", blurb: "A premium dark theme with luxury gold accents.", kind: "standard", tokens: T("#0C0C0C", "#191814", "#D4AF37", "#F5D76E"), swatches: ["#0C0C0C", "#191814", "#D4AF37", "#F5D76E"] },
];

/** The seasonal palettes follow the brief's colour direction; exact values are a design choice and easy to tune. */
export const SEASONAL: ThemeDef[] = [
  { id: "halloween", label: "Halloween", blurb: "Orange and purple on deep night backgrounds, with drifting fog and pumpkins.", kind: "seasonal", season: "halloween", tokens: T("#0E0A14", "#1A1322", "#FF7A1A", "#B66DFF", { sidebar: "#0B0810" }), swatches: ["#0E0A14", "#1A1322", "#FF7A1A", "#B66DFF"] },
  { id: "christmas", label: "Christmas", blurb: "Red, green and gold with gentle snowfall and twinkling lights.", kind: "seasonal", season: "christmas", tokens: T("#0A1510", "#14231A", "#D42A3A", "#F2C94C", { sidebar: "#08110D", border: "#2A4A36" }), swatches: ["#0A1510", "#14231A", "#D42A3A", "#F2C94C"] },
  { id: "newyear", label: "New Year", blurb: "Black, gold and silver with subtle fireworks and sparkle.", kind: "seasonal", season: "newyear", tokens: T("#0A0A0C", "#161618", "#E0B84F", "#CBD2DC", { sidebar: "#070708" }), swatches: ["#0A0A0C", "#161618", "#E0B84F", "#CBD2DC"] },
];
export const BUILTIN = [...STANDARD, ...SEASONAL];

// ---- Season calendar (used only when the user turns on automatic switching) ----
const WINDOWS: { season: Season; from: [number, number]; to: [number, number] }[] = [
  { season: "halloween", from: [10, 20], to: [11, 1] },
  { season: "christmas", from: [12, 15], to: [12, 26] },
  { season: "newyear", from: [12, 27], to: [1, 3] },
];
export function activeSeason(now: Date): { season: Season; key: string } | null {
  const m = now.getMonth() + 1, d = now.getDate(), v = m * 100 + d;
  for (const w of WINDOWS) {
    const a = w.from[0] * 100 + w.from[1], b = w.to[0] * 100 + w.to[1];
    const inside = a <= b ? v >= a && v <= b : v >= a || v <= b;
    if (inside) return { season: w.season, key: `${w.season}-${w.from[0] > w.to[0] && m <= w.to[0] ? now.getFullYear() - 1 : now.getFullYear()}` };
  }
  return null;
}

// ---- Custom themes: validated, versioned, configuration only ----
export interface CustomTheme { id: string; name: string; tokens: Tokens }
const COLOR_KEYS = ["primary", "secondary", "background", "card", "sidebar", "border", "text"] as const;
export const NAME_RE = /^[\p{L}\p{N} _.&'-]{1,40}$/u;

export function themeToJson(c: { name: string; tokens: Tokens }) {
  const t = c.tokens;
  return { format: "modforge-theme", version: 1, name: c.name, colors: { primary: t.primary, secondary: t.secondary, background: t.bg, card: t.surface, sidebar: t.sidebar, border: t.border, text: t.text }, glow: t.glow, gradient: t.gradient };
}
/** Accepts only the exact schema. Unknown keys, wrong types or out-of-range numbers are rejected. */
export function parseThemeJson(input: unknown): { ok: true; name: string; tokens: Tokens } | { ok: false; error: string } {
  const bad = (error: string) => ({ ok: false as const, error });
  if (typeof input !== "object" || input === null || Array.isArray(input)) return bad("This is not a ModForge theme file.");
  const o = input as Record<string, unknown>;
  const allowed = ["format", "version", "name", "colors", "glow", "gradient"];
  if (Object.keys(o).some((k) => !allowed.includes(k))) return bad("The theme file has unexpected content, so it was not imported.");
  if (o.format !== "modforge-theme") return bad("This is not a ModForge theme file.");
  if (o.version !== 1) return bad("This theme file is from a newer version of ModForge.");
  if (typeof o.name !== "string" || !NAME_RE.test(o.name.trim())) return bad("The theme name is missing or has unsupported characters.");
  const c = o.colors as Record<string, unknown> | null;
  if (typeof c !== "object" || c === null || Object.keys(c).length !== COLOR_KEYS.length) return bad("The theme colours are incomplete.");
  for (const k of COLOR_KEYS) if (!validHex(c[k])) return bad(`The colour '${k}' is not a valid #RRGGBB value.`);
  const num = (v: unknown) => typeof v === "number" && Number.isInteger(v) && v >= 0 && v <= 100;
  if (!num(o.glow) || !num(o.gradient)) return bad("Glow and gradient must be whole numbers from 0 to 100.");
  return { ok: true, name: o.name.trim(), tokens: { primary: c.primary as string, secondary: c.secondary as string, bg: c.background as string, surface: c.card as string, sidebar: c.sidebar as string, border: c.border as string, text: c.text as string, glow: o.glow as number, gradient: o.gradient as number } };
}
export function readCustomList(raw: string | undefined): CustomTheme[] {
  try {
    const arr = JSON.parse(raw || "[]");
    if (!Array.isArray(arr)) return [];
    return arr.flatMap((x) => {
      const p = parseThemeJson(x?.theme);
      return p.ok && typeof x.id === "string" && /^[a-z0-9-]{1,40}$/.test(x.id) ? [{ id: x.id, name: p.name, tokens: p.tokens }] : [];
    }).slice(0, 24);
  } catch { return []; }
}
export const writeCustomList = (l: CustomTheme[]) => JSON.stringify(l.map((c) => ({ id: c.id, theme: themeToJson(c) })));
export const newId = (name: string) => (name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "").slice(0, 28) || "theme") + "-" + Math.random().toString(36).slice(2, 6);

/** Accent colours offered beside the themes. Any #RRGGBB value works. */
export const ACCENTS: { hex: string; label: string }[] = [
  { hex: "#E51E35", label: "Forge red" }, { hex: "#F2701D", label: "Orange" }, { hex: "#E8B931", label: "Amber" }, { hex: "#27B36A", label: "Green" },
  { hex: "#16A6B6", label: "Teal" }, { hex: "#2F8CFF", label: "Blue" }, { hex: "#8B6CFF", label: "Violet" }, { hex: "#E84C9A", label: "Pink" },
];
/** A theme's surfaces with a different accent. An empty or invalid accent leaves the theme as designed. */
export function withAccent(t: Tokens, accent: string | undefined): Tokens {
  return validHex(accent) ? { ...t, primary: accent, secondary: mix(accent, "#ffffff", 0.38) } : t;
}

export function resolveTheme(id: string, custom: CustomTheme[]): ThemeDef {
  const legacy = id === "charcoal" || id === "black" ? "forge" : id;
  const b = BUILTIN.find((t) => t.id === legacy);
  if (b) return b;
  const c = custom.find((x) => `custom:${x.id}` === id);
  if (c) return { id, label: c.name, blurb: "Your custom theme.", kind: "custom", tokens: c.tokens, swatches: [c.tokens.bg, c.tokens.surface, c.tokens.primary, c.tokens.secondary] };
  return STANDARD[0]; // safe fallback to Forge Red
}

export interface Options { blackBg: boolean; glow: boolean; gradient: boolean }
export function themeVars(t: Tokens, o: Options): Record<string, string> {
  const bg = o.blackBg ? "#000000" : t.bg;
  const surface = o.blackBg ? mix(t.surface, "#000000", 0.55) : t.surface;
  return {
    "--bg": bg, "--surface": surface, "--sidebar-bg": o.blackBg ? "#000000" : t.sidebar,
    "--raised": mix(surface, "#ffffff", 0.06), "--line": t.border, "--line-strong": mix(t.border, "#ffffff", 0.1),
    "--text": t.text, "--muted": mix(t.text, bg, 0.35), "--faint": mix(t.text, bg, 0.58),
    "--ember": t.primary, "--on-ember": contrast(t.primary, "#ffffff") >= contrast(t.primary, "#101014") ? "#ffffff" : "#101014", "--ember-hot": t.secondary, "--accent-rgb": rgbOf(t.primary),
    "--gk": o.glow ? String(t.glow / 60) : "0", "--gr": o.gradient ? String(t.gradient / 60) : "0",
  };
}
