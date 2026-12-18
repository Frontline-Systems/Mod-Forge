import type { IconKey } from "./model";

// Outline icons drawn for the menu, matching the supplied designs (2px-style strokes, rounded joins).
const P: Record<IconKey | "chevron" | "back" | "logo", string> = {
  person: "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4.5 20.5c.8-3.7 3.8-5.5 7.5-5.5s6.7 1.8 7.5 5.5",
  hanger: "M12 8V6.6A2.1 2.1 0 1 0 9.9 4.5M12 8 3.4 14.6a1 1 0 0 0 .6 1.8h16a1 1 0 0 0 .6-1.8z",
  car: "M5 17.5V19M19 17.5V19M3.5 17.5h17V13l-1.9-4.6A2 2 0 0 0 16.7 7.2H7.3a2 2 0 0 0-1.9 1.2L3.5 13zM3.5 13h17M7.5 15h.01M16.5 15h.01",
  pin: "M12 21.5s-6.5-5.9-6.5-11.2a6.5 6.5 0 0 1 13 0c0 5.3-6.5 11.2-6.5 11.2zM12 12.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5z",
  plane: "M21 3 3 10.4l7 2.6 2.6 7zM21 3 10.2 13",
  save: "M5 4h11l3 3v13H5zM8 4v5h7V4M8 20v-6h8v6",
  code: "M8 7l-5 5 5 5M16 7l5 5-5 5M14 5l-4 14",
  siren: "M7 18.5V13a5 5 0 0 1 10 0v5.5M5 18.5h14M12 3v2M4.6 6.4 6 7.8M19.4 6.4 18 7.8M2.8 12H5M19 12h2.2M10 13a2 2 0 0 1 2-2",
  gear: "M12 15.2a3.2 3.2 0 1 0 0-6.4 3.2 3.2 0 0 0 0 6.4zM19.6 13.6l1.6 1.2-1.6 2.8-1.9-.7a7 7 0 0 1-1.6 1l-.3 2h-3.2l-.3-2a7 7 0 0 1-1.6-1l-1.9.7-1.6-2.8 1.6-1.2a7 7 0 0 1 0-2.1L5.2 10.3 6.8 7.5l1.9.7a7 7 0 0 1 1.6-1l.3-2h3.2l.3 2a7 7 0 0 1 1.6 1l1.9-.7 1.6 2.8-1.6 1.2a7 7 0 0 1 0 2.1z",
  plus: "M12 5v14M5 12h14",
  sliders: "M4 8h9M17 8h3M4 16h3M11 16h9M15 5.5v5M9 13.5v5",
  wrench: "M14.5 6.5a4 4 0 0 0 4.9 5.2l-8.7 8.7a2 2 0 0 1-2.8-2.8l8.7-8.7a4 4 0 0 0-2.1-2.4z",
  bookmark: "M7 4h10v16l-5-3.8L7 20z",
  garage: "M3 10l9-6 9 6v10H3zM7 20v-6h10v6M7 17h10",
  dot: "M12 12h.01",
  chevron: "M9 6l6 6-6 6",
  back: "M15 6l-6 6 6 6",
  logo: "M2 34 13 2l11 17L35 2l11 32h-8.5L33 17l-9 15-9-15-4.5 17z",
};

export function LiveIcon({ name, size = 20 }: { name: IconKey | "chevron" | "back"; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d={P[name]} />
    </svg>
  );
}

/** The ModForge "M" mark, drawn in the menu's accent colour. */
export function LiveLogo({ size = 38 }: { size?: number }) {
  return (
    <svg width={size} height={size * 0.75} viewBox="0 0 48 36" aria-hidden="true">
      <path d={P.logo} fill="var(--lv-accent)" />
    </svg>
  );
}
