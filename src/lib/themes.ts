export interface ThemeDef { id: string; label: string; blurb: string; bg: string; surface: string; accent: string; hot: string; swatches: string[]; isDefault?: boolean }

/** Forge Red, Electric Blue and Emerald Green use the exact palettes supplied. The other three are
 *  approximated from the design image's swatches (background tones derived) and can be tuned later. */
export const THEMES: ThemeDef[] = [
  { id: "forge", label: "Forge Red", blurb: "The official ModForge theme. Sleek, bold and professional.", bg: "#101014", surface: "#19191F", accent: "#E51E35", hot: "#FF6875", swatches: ["#101014", "#7A0F1C", "#E51E35", "#FF6875"], isDefault: true },
  { id: "blue", label: "Electric Blue", blurb: "A clean, modern blue theme with a dynamic and premium look.", bg: "#081525", surface: "#101D30", accent: "#008FFF", hot: "#65D7FF", swatches: ["#081525", "#043D87", "#008FFF", "#65D7FF"] },
  { id: "green", label: "Emerald Green", blurb: "A vibrant and professional green theme with a modern style.", bg: "#091B15", surface: "#14251E", accent: "#00BD68", hot: "#73FFAC", swatches: ["#091B15", "#00692C", "#00BD68", "#73FFAC"] },
  { id: "purple", label: "Royal Purple", blurb: "A rich and stylish purple theme with a premium finish.", bg: "#0F0A1F", surface: "#191330", accent: "#9726ED", hot: "#E076F9", swatches: ["#0F0A1F", "#560CBC", "#9726ED", "#E076F9"] },
  { id: "silver", label: "Titanium Silver", blurb: "A clean and refined theme with a modern metallic look.", bg: "#0D0F12", surface: "#171A1F", accent: "#868D9A", hot: "#C0C5D0", swatches: ["#0D0F12", "#424750", "#868D9A", "#C0C5D0"] },
  { id: "gold", label: "Black & Gold", blurb: "A premium dark theme with luxury gold accents.", bg: "#120E07", surface: "#1D1710", accent: "#F09B04", hot: "#FCCA36", swatches: ["#120E07", "#7C4E01", "#F09B04", "#FCCA36"] },
];

const mix = (hex: string, w: number) => {
  const n = parseInt(hex.slice(1), 16);
  const c = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => Math.round(v + (255 - v) * w));
  return "#" + c.map((v) => v.toString(16).padStart(2, "0")).join("");
};
export const rgbOf = (hex: string) => { const n = parseInt(hex.slice(1), 16); return `${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}`; };
export const validHex = (v: string) => /^#[0-9a-fA-F]{6}$/.test(v);

/** Colours for the custom theme, derived from the user's accent and background. */
export function customTheme(accent: string, bg: string) {
  return { bg, surface: mix(bg, 0.07), accent, hot: mix(accent, 0.4) };
}

export const themeById = (id: string): ThemeDef => THEMES.find((t) => t.id === id) ?? THEMES[0];
