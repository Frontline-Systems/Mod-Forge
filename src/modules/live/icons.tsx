import type { IconKey } from "./model";

import { ICON_PATHS as P } from "./iconPaths";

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
