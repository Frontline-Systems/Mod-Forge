import { useEffect, useState, type ReactElement } from "react";
import { api } from "../../lib/api";
import { activeSeason } from "../../lib/themes";
import { useApp } from "../../app/AppContext";
import { Scene, type SceneKind } from "./Scenes";

const cache = new Map<string, string>();

/** The Overview banner. It ignores the interface theme: it only follows the banner settings. */
export function Banner({ heroes }: { heroes: string[] }) {
  const { settings, season } = useApp();
  const mode = settings.banner_mode;
  const calm = settings.reduce_motion === "true";
  const [i, setI] = useState(0);
  const [custom, setCustom] = useState<string | null>(null);
  const [bad, setBad] = useState(false);
  const px = Number(settings.banner_pos_x), py = Number(settings.banner_pos_y);

  useEffect(() => {
    if (mode !== "rotating" || calm || heroes.length < 2 || document.hidden) return;
    const t = setInterval(() => { if (!document.hidden) setI((n) => n + 1); }, 10000);
    return () => clearInterval(t);
  }, [mode, calm, heroes.length]);

  useEffect(() => {
    setBad(false);
    const p = settings.banner_image;
    if (mode !== "custom" || !p) { setCustom(null); return; }
    const hit = cache.get(p);
    if (hit) { setCustom(hit); return; }
    let live = true;
    api.bannerLoad(p).then((u) => { if (!live) return; if (u) { cache.set(p, u); setCustom(u); } else setBad(true); }).catch(() => live && setBad(true));
    return () => { live = false; };
  }, [mode, settings.banner_image]);

  if (mode === "off") return null;
  const filter = `brightness(${settings.banner_brightness}%)`;
  const o = Number(settings.banner_overlay) / 100;
  const img = (src: string, k?: string | number, active = true) => (
    <img key={k} className="ov2-banner-img" src={src} alt="" decoding="async" draggable={false}
      style={{ objectPosition: `${px}% ${py}%`, filter, opacity: active ? 1 : 0 }} />
  );

  let art: ReactElement;
  const seasonScene: SceneKind | null = season ?? activeSeason(new Date())?.season ?? null;
  if (mode === "installed" && heroes[0]) art = img(heroes[0]);
  else if (mode === "rotating" && heroes.length) art = <>{heroes.map((h, k) => img(h, k, k === i % heroes.length))}</>;
  else if (mode === "custom" && custom && !bad) art = img(custom);
  else if (mode === "seasonal" && seasonScene) art = <Scene kind={seasonScene} posX={px} posY={py} style={{ filter }} />;
  else art = <Scene kind="original" posX={px} posY={py} style={{ filter }} />;

  return (
    <div className="ov2-banner" aria-hidden="true">
      {art}
      <div className="ov2-banner-scrim" style={{ background: `linear-gradient(90deg, rgba(0,0,0,${Math.min(0.85, o + 0.3)}) 0%, rgba(0,0,0,${o}) 55%, rgba(0,0,0,${o * 0.5}) 100%)` }} />
    </div>
  );
}
