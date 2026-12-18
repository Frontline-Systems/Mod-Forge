/** Original vector banner artwork drawn for ModForge (no third-party art). */
import { useId, type CSSProperties } from "react";

function rng(seed: number) { let s = seed; return () => { s = (s * 1664525 + 1013904223) % 4294967296; return s / 4294967296; }; }

function Skyline({ seed, base, minH, maxH, fill, win, count }: { seed: number; base: number; minH: number; maxH: number; fill: string; win?: string; count: number }) {
  const r = rng(seed);
  const w = 1200 / count;
  const items = Array.from({ length: count }, (_, i) => {
    const h = minH + r() * (maxH - minH), bw = w * (0.7 + r() * 0.5), x = i * w;
    return { x, h, bw, lights: Array.from({ length: Math.floor(h / 14) }, (_, j) => ({ j, on: r() > 0.62, col: r() }) ) };
  });
  return (
    <g>
      {items.map((b, i) => <rect key={i} x={b.x} y={base - b.h} width={b.bw} height={b.h + 2} fill={fill} />)}
      {win && items.map((b, i) => b.lights.filter((l) => l.on).slice(0, 14).map((l) => <rect key={i + "-" + l.j} x={b.x + 4 + (l.col * (b.bw - 12))} y={base - b.h + 6 + l.j * 12} width="3" height="4" fill={win} opacity={0.55} />))}
    </g>
  );
}

function Palm({ x, y, s, flip, fill }: { x: number; y: number; s: number; flip?: boolean; fill: string }) {
  return (
    <g transform={`translate(${x} ${y}) scale(${flip ? -s : s} ${s})`} fill={fill}>
      <path d="M0 0c6-40 8-90 2-150l8-2c6 62 4 112-4 152z" />
      {[-70, -40, -10, 20, 50, -100, 80].map((a, i) => <path key={i} transform={`translate(5 -150) rotate(${a})`} d="M0 0c20-24 60-30 96-6-30-6-64 0-96 14z" />)}
    </g>
  );
}

function Heli({ x, y, s, col }: { x: number; y: number; s: number; col: string }) {
  return (
    <g transform={`translate(${x} ${y}) scale(${s})`} fill={col}>
      <ellipse cx="0" cy="0" rx="26" ry="11" /><path d="M20-4 78-8 80-4 22 6z" /><path d="M76-14l6 0 2 14-6 0z" />
      <rect x="-3" y="-17" width="6" height="7" /><rect x="-46" y="-19" width="92" height="2.4" rx="1" /><rect x="-18" y="13" width="40" height="2" rx="1" /><path d="M-10 11v3M12 11v3" stroke={col} strokeWidth="2" />
      <circle cx="-26" cy="2" r="1.8" fill="#ff5a5a" />
    </g>
  );
}

export type SceneKind = "original" | "halloween" | "christmas" | "newyear";

export function Scene({ kind, posX = 50, posY = 50, style }: { kind: SceneKind; posX?: number; posY?: number; style?: CSSProperties }) {
  const id = useId().replace(/:/g, "");
  const px = posX < 34 ? "xMin" : posX < 67 ? "xMid" : "xMax", py = posY < 34 ? "YMin" : posY < 67 ? "YMid" : "YMax";
  const sky: Record<SceneKind, string[]> = {
    original: ["#141a5c", "#4a2a8c", "#b2418a", "#ff8f5e"],
    halloween: ["#0b0716", "#2a1448", "#5a2a6e", "#a24a3a"],
    christmas: ["#08131f", "#10304a", "#1f5a5a", "#3b7f6e"],
    newyear: ["#05050a", "#0e0e1a", "#1a1a2c", "#2c2a3a"],
  };
  const c = sky[kind];
  const r = rng(7);
  return (
    <svg viewBox="0 0 1200 300" preserveAspectRatio={`${px}${py} slice`} style={{ width: "100%", height: "100%", display: "block", ...style }} aria-hidden="true" focusable="false">
      <defs>
        <linearGradient id={`sky${id}`} x1="0" y1="0" x2="0" y2="1">{c.map((col, i) => <stop key={i} offset={i / 3} stopColor={col} />)}</linearGradient>
        <radialGradient id={`sun${id}`}><stop offset="0" stopColor="#ffd9a0" /><stop offset=".35" stopColor="#ff9a6a" stopOpacity=".85" /><stop offset="1" stopColor="#ff6a8a" stopOpacity="0" /></radialGradient>
        <radialGradient id={`moon${id}`}><stop offset="0" stopColor="#ffb347" /><stop offset=".7" stopColor="#ff7a1a" /><stop offset="1" stopColor="#ff7a1a" stopOpacity="0" /></radialGradient>
      </defs>
      <rect width="1200" height="300" fill={`url(#sky${id})`} />
      {kind === "original" && <>
        <circle cx="820" cy="215" r="150" fill={`url(#sun${id})`} />
        <ellipse cx="300" cy="120" rx="230" ry="14" fill="#c86aa8" opacity=".25" /><ellipse cx="980" cy="95" rx="200" ry="11" fill="#e08ab0" opacity=".25" />
        <Skyline seed={3} base={262} minH={50} maxH={140} fill="#34206a" win="#ffd9a0" count={36} />
        <Skyline seed={9} base={290} minH={40} maxH={110} fill="#1b1040" win="#ffc27a" count={30} />
        <Heli x={1010} y={70} s={1.05} col="#0c0a24" />
        <Palm x={70} y={300} s={1} fill="#0a0820" /><Palm x={150} y={300} s={.72} flip fill="#0a0820" /><Palm x={1130} y={300} s={.95} flip fill="#0a0820" /><Palm x={1060} y={300} s={.68} fill="#0a0820" />
        <rect y="288" width="1200" height="12" fill="#0a0820" />
      </>}
      {kind === "halloween" && <>
        <circle cx="900" cy="95" r="120" fill={`url(#moon${id})`} opacity=".9" /><circle cx="900" cy="95" r="56" fill="#ffc46b" />
        {[[700, 60], [760, 90], [640, 110], [1040, 50]].map(([x, y], i) => <path key={i} transform={`translate(${x} ${y})`} d="M0 0c8-8 16-6 20 2 4-8 12-10 20-2-6 0-10 4-12 10-3-4-6-4-8 0-2-4-5-4-8 0-2-6-6-10-12-10z" fill="#0a0612" />)}
        <Skyline seed={5} base={270} minH={40} maxH={120} fill="#1a0d2c" win="#ff9a3c" count={32} />
        {[160, 330, 1010, 1100].map((x, i) => <g key={i} transform={`translate(${x} ${268 - (i % 2) * 6})`}><ellipse cx="0" cy="0" rx="26" ry="22" fill="#ff7a1a" /><path d="M-9-6l6 8-12 0zM9-6l6 8-12 0zM-12 8q12 10 24 0l-4 6-4-4-4 4-4-4z" fill="#2a0f00" /><rect x="-2" y="-28" width="4" height="8" fill="#2f5a2a" /></g>)}
        <rect y="268" width="1200" height="32" fill="#0b0716" />
        <ellipse cx="300" cy="280" rx="420" ry="22" fill="#b66dff" opacity=".12" /><ellipse cx="900" cy="288" rx="380" ry="18" fill="#b66dff" opacity=".1" />
      </>}
      {kind === "christmas" && <>
        {Array.from({ length: 70 }, (_, i) => <circle key={i} cx={r() * 1200} cy={r() * 260} r={0.8 + r() * 1.6} fill="#fff" opacity={0.35 + r() * 0.5} />)}
        <path d="M0 250c180-40 330-20 520 0s420 20 680-30v80H0z" fill="#dfe9f3" opacity=".92" /><path d="M0 275c220-26 420-6 640 4s380-6 560-20v41H0z" fill="#f4f8fc" />
        {[[130, 250, 1.2], [230, 262, .85], [980, 252, 1.15], [1090, 264, .8], [620, 262, .6]].map(([x, y, s], i) => <g key={i} transform={`translate(${x} ${y}) scale(${s})`}><path d="M0-120l34 46-18 0 28 40-22 0 30 44H-52l30-44-22 0 28-40-18 0z" fill="#0f3d2a" /><rect x="-6" y="0" width="12" height="14" fill="#3a2414" />{[[-12, -76, "#ff4a5a"], [10, -50, "#ffd060"], [-20, -26, "#ffd060"], [18, -10, "#ff4a5a"], [-4, -100, "#ffd060"]].map(([lx, ly, col], j) => <circle key={j} cx={lx as number} cy={ly as number} r="3.4" fill={col as string} />)}</g>)}
      </>}
      {kind === "newyear" && <>
        <Skyline seed={11} base={290} minH={60} maxH={170} fill="#0b0b12" win="#e0b84f" count={34} />
        {[[260, 90, "#e0b84f"], [560, 60, "#cbd2dc"], [900, 100, "#e0b84f"], [1090, 55, "#cbd2dc"]].map(([x, y, col], i) => <g key={i} transform={`translate(${x} ${y})`} stroke={col as string} strokeLinecap="round" strokeWidth="2">{Array.from({ length: 16 }, (_, k) => { const a = (k / 16) * Math.PI * 2; return <line key={k} x1={Math.cos(a) * 14} y1={Math.sin(a) * 14} x2={Math.cos(a) * (46 + (k % 2) * 12)} y2={Math.sin(a) * (46 + (k % 2) * 12)} opacity=".85" />; })}<circle r="4" fill={col as string} stroke="none" /></g>)}
        {Array.from({ length: 50 }, (_, i) => <circle key={i} cx={r() * 1200} cy={r() * 200} r={0.8 + r() * 1.4} fill="#e8d8a0" opacity={0.3 + r() * 0.5} />)}
      </>}
    </svg>
  );
}
