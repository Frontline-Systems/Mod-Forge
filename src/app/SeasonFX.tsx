import { useMemo } from "react";
import { useApp } from "./AppContext";

function rng(seed: number) { let s = seed; return () => { s = (s * 1664525 + 1013904223) % 4294967296; return s / 4294967296; }; }

/** Light, decorative seasonal effects. Never intercepts the mouse, sits under dialogs, pauses when the window is hidden,
 *  and the motion parts are removed entirely under Reduce Motion (CSS + here). */
export function SeasonFX() {
  const { settings, season } = useApp();
  const motion = settings.reduce_motion !== "true";
  const flakes = useMemo(() => { const r = rng(3); return Array.from({ length: 34 }, () => ({ l: r() * 100, d: 9 + r() * 10, dl: -r() * 18, s: 2 + r() * 3, o: .35 + r() * .5 })); }, []);
  const sparks = useMemo(() => { const r = rng(5); return Array.from({ length: 26 }, () => ({ l: r() * 100, t: r() * 100, d: 2 + r() * 4, dl: -r() * 5, s: 1.5 + r() * 2.5 })); }, []);
  if (!season || settings.seasonal_fx !== "true") return null;
  return (
    <div className={`sfx sfx-${season}`} aria-hidden="true">
      {season === "halloween" && <>
        {motion && <><div className="fog fog1" /><div className="fog fog2" /></>}
        {[0, 1, 2].map((i) => <svg key={i} className={`pumpkin p${i}`} viewBox="-30 -34 60 56"><ellipse rx="26" ry="21" fill="var(--ember)" /><path d="M-9-6l6 8-12 0zM9-6l6 8-12 0zM-12 8q12 10 24 0l-4 6-4-4-4 4-4-4z" fill="#2a0f00" /><rect x="-2" y="-30" width="4" height="9" fill="#3d7a35" /></svg>)}
      </>}
      {season === "christmas" && <>
        <div className="lights">{Array.from({ length: 30 }, (_, i) => <i key={i} style={{ animationDelay: `${(i % 6) * -0.5}s`, background: ["#ff4a5a", "#ffd060", "#4ad07a", "#ffd060"][i % 4], color: ["#ff4a5a", "#ffd060", "#4ad07a", "#ffd060"][i % 4] }} />)}</div>
        {motion && flakes.map((f, i) => <i key={i} className="flake" style={{ left: `${f.l}%`, width: f.s, height: f.s, opacity: f.o, animationDuration: `${f.d}s`, animationDelay: `${f.dl}s` }} />)}
      </>}
      {season === "newyear" && motion && sparks.map((f, i) => <i key={i} className="spark" style={{ left: `${f.l}%`, top: `${f.t}%`, width: f.s, height: f.s, animationDuration: `${f.d}s`, animationDelay: `${f.dl}s` }} />)}
    </div>
  );
}
