const paths = {
  overview: "M4 4h6v7H4zM14 4h6v4h-6zM14 12h6v8h-6zM4 15h6v5H4z",
  library: "M5 4v16M10 4v16M15 6l4 .8-2.6 13.6-4-.8z",
  downloads: "M12 4v11m0 0-4-4m4 4 4-4M5 20h14",
  profiles: "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4.5 20c.8-3.6 3.8-5.5 7.5-5.5s6.7 1.9 7.5 5.5",
  backups: "M4 8h16v11H4zM6 4h12l2 4H4zM10 13h4",
  settings: "M4 7h9M17 7h3M4 17h3M11 17h9M15 4v6M9 14v6",
  folder: "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
  file: "M7 3h7l5 5v13H7zM14 3v5h5",
  plus: "M12 5v14M5 12h14",
  x: "M6 6l12 12M18 6 6 18",
  check: "M5 12.5 10 17.5 19 7",
  refresh: "M20 11a8 8 0 0 0-14.5-4M4 4v4h4M4 13a8 8 0 0 0 14.5 4M20 20v-4h-4",
  studio: "M4 6h16M4 12h10M4 18h16M18 9l3 3-3 3",
  search: "M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM20 20l-4-4",
  up: "M12 19V5M6 11l6-6 6 6",
  saves: "M5 4h10l4 4v12H5zM8 12h8M8 16h5M14 4v4h4",
  external: "M14 4h6v6M20 4l-9 9M18 14v5H5V6h5",
} as const;

/** Solid sidebar icons, drawn filled rather than as outlines. */
const solid = {
  home: "M12 2.6 1.8 11.4h3V21h5.4v-6h3.6v6h5.4v-9.6h3z",
  gamepad: "M7.2 6.5h9.6a5.2 5.2 0 0 1 5.1 4.3l.8 4.8a3.2 3.2 0 0 1-5.5 2.7L15.6 16H8.4l-1.6 2.3a3.2 3.2 0 0 1-5.5-2.7l.8-4.8a5.2 5.2 0 0 1 5.1-4.3zM6.6 9.4v1.6H5v1.6h1.6v1.6h1.6v-1.6h1.6V11H8.2V9.4zM16 10.2a1 1 0 1 0 0 2 1 1 0 0 0 0-2zM18.4 12.4a1 1 0 1 0 0 2 1 1 0 0 0 0-2z",
  grid: "M3 3h8v8H3zM13 3h8v8h-8zM3 13h8v8H3zM13 13h4v4h-4zM19 13h2v2h-2zM17 17h4v4h-4z",
  pad: "M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zM8 8.6h8a2.4 2.4 0 0 1 2.3 3l-.6 2.4a1.6 1.6 0 0 1-2.8.6L14 13.4h-4l-.9 1.2a1.6 1.6 0 0 1-2.8-.6l-.6-2.4a2.4 2.4 0 0 1 2.3-3z",
  tray: "M10.5 3h3v8.2l2.6-2.6 2.1 2.1L12 17 5.8 10.7l2.1-2.1 2.6 2.6zM3 18h18v3H3z",
  store: "M3 9h18l-1.7 11.2a1 1 0 0 1-1 .8H5.7a1 1 0 0 1-1-.8zM8.5 9 10 3.5h4L15.5 9h-2L12.6 5.5h-1.2L10.5 9z",
  gear: "M12 8.4a3.6 3.6 0 1 0 0 7.2 3.6 3.6 0 0 0 0-7.2zM10.5 2h3l.5 2.6 1.6.7 2.2-1.5 2.1 2.1-1.5 2.2.7 1.6 2.6.5v3l-2.6.5-.7 1.6 1.5 2.2-2.1 2.1-2.2-1.5-1.6.7-.5 2.6h-3l-.5-2.6-1.6-.7-2.2 1.5-2.1-2.1 1.5-2.2-.7-1.6L2 13.5v-3l2.6-.5.7-1.6-1.5-2.2 2.1-2.1 2.2 1.5 1.6-.7z",
} as const;

export type IconName = keyof typeof paths | keyof typeof solid;

export function Icon({ name, size = 18 }: { name: IconName; size?: number }) {
  if (name in solid) {
    return (
      <svg width={size} height={size} viewBox="0 0 24 24" fill="currentColor" fillRule="evenodd" aria-hidden="true" style={{ flex: "none" }}>
        <path d={solid[name as keyof typeof solid]} />
      </svg>
    );
  }
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.6"
      strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" style={{ flex: "none" }}>
      <path d={paths[name as keyof typeof paths]} />
    </svg>
  );
}
