/** Outline icons for the Runtime Centre, drawn to match the design (24px grid, 1.6 stroke). */
const P: Record<string, string> = {
  chip: "M7.5 7h9a.5.5 0 0 1 .5.5v9a.5.5 0 0 1-.5.5h-9a.5.5 0 0 1-.5-.5v-9a.5.5 0 0 1 .5-.5zM10 10h4v4h-4zM9 3v4M15 3v4M9 17v4M15 17v4M3 9h4M3 15h4M17 9h4M17 15h4",
  link: "M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1",
  checkCircle: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM8 12.5l3 3 5-6",
  minusCircle: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM8 12h8",
  xCircle: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM9 9l6 6M15 9l-6 6",
  flask: "M9 3h6M10 3v6l-5 9a2 2 0 0 0 1.8 3h10.4a2 2 0 0 0 1.8-3l-5-9V3M8 15h8",
  penOff: "M4 20l1-4L16 5l3 3L8 19zM14 7l3 3M3 3l18 18",
  book: "M4 5.5C6 4.5 9 4.5 12 6c3-1.5 6-1.5 8-.5V19c-2-1-5-1-8 .5-3-1.5-6-1.5-8-.5zM12 6v13.5",
  upload: "M12 16V5m0 0L8 9m4-4 4 4M5 19h14",
  download: "M12 4v11m0 0-4-4m4 4 4-4M5 20h14",
  wrench: "M14.5 6.5a4 4 0 0 0 4.9 5.2l-8.7 8.7a2 2 0 0 1-2.8-2.8l8.7-8.7a4 4 0 0 0-2.1-2.4z",
  trash: "M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13M10 11v6M14 11v6",
  refresh: "M20 11a8 8 0 0 0-14.5-4M4 4v4h4M4 13a8 8 0 0 0 14.5 4M20 20v-4h-4",
  warn: "M12 4l9 16H3zM12 10v4.5M12 17.2v.01",
  chevron: "M6 9l6 6 6-6",
  check: "M5 12.5 10 17.5 19 7",
  plus: "M12 5v14M5 12h14",
  gamepad: "M7 8h10a4 4 0 0 1 4 3.5l.8 4.5a2.6 2.6 0 0 1-4.5 2.2L15.5 16h-7l-1.8 2.2a2.6 2.6 0 0 1-4.5-2.2l.8-4.5A4 4 0 0 1 7 8zM7.5 10.5v3M6 12h3M16.3 11.2h.01M18 13h.01",
};
export type RIconName = keyof typeof P | "monitor";

export function RIcon({ name, size = 20, stroke = 1.6 }: { name: RIconName; size?: number; stroke?: number }) {
  if (name === "monitor") {
    return (
      <svg width={size} height={size} viewBox="0 0 24 24" fill="none" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" style={{ flex: "none" }}>
        <path d="M5 4h14a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM8 20h8M12 17v3" stroke="currentColor" strokeWidth={stroke} />
        <path d="M8.2 13V8l3.8 4.2L15.8 8v5" stroke="var(--ember)" strokeWidth={stroke + 0.4} />
      </svg>
    );
  }
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={stroke} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" style={{ flex: "none" }}>
      <path d={P[name]} />
    </svg>
  );
}
