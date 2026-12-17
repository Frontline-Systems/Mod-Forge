import type { CheckStatus } from "../../lib/api";
import { Pill } from "../../components/ui";
import { pick, useArtwork } from "../../lib/artwork";

export const statusTone: Record<CheckStatus, "ok" | "warn" | "bad" | "plain"> = { passed: "ok", warning: "warn", failed: "bad", unknown: "plain", "not-checked": "plain" };
export const statusText: Record<CheckStatus, string> = { passed: "Passed", warning: "Warning", failed: "Failed", unknown: "Unknown", "not-checked": "Not checked" };
export const StatusPill = ({ s }: { s: CheckStatus }) => <Pill tone={statusTone[s]}>{statusText[s]}</Pill>;

/** ModForge-branded fallback, shown only while a game has no artwork. */
export const artHue: Record<string, number> = { "gta5-legacy": 18, "gta5-enhanced": 350, rdr2: 28, fivem: 205 };

/**
 * A game's picture from the shared artwork service. Cards prefer the banner, dashboards the hero.
 * With a logo available the dashboard shows it over the hero in place of the title text.
 */
export function Art({ gameId, name, tall }: { gameId: string; name: string; tall?: boolean }) {
  const { art } = useArtwork();
  const src = pick(art, gameId, tall ? ["hero", "banner", "cover"] : ["banner", "hero", "cover"]);
  const logo = tall ? art[gameId]?.logo : undefined;
  const h = artHue[gameId] ?? 0;
  const height = tall ? 220 : 150;
  const radius = tall ? 10 : "8px 8px 0 0";
  if (src) {
    return (
      <div role="img" aria-label={`${name} artwork`} style={{ height, borderRadius: radius, overflow: "hidden", background: "#111", position: "relative" }}>
        <img src={src} alt="" loading="lazy" decoding="async" style={{ width: "100%", height: "100%", objectFit: "cover", display: "block" }} />
        {tall && <div style={{ position: "absolute", inset: 0, background: "linear-gradient(0deg, rgba(10,10,12,.85), transparent 55%)" }} />}
        {logo && <img src={logo} alt={name} style={{ position: "absolute", left: 22, bottom: 16, maxHeight: 84, maxWidth: "45%", objectFit: "contain", filter: "drop-shadow(0 2px 10px rgba(0,0,0,.7))" }} />}
      </div>
    );
  }
  return (
    <div aria-hidden="true" style={{
      height, borderRadius: radius, position: "relative", overflow: "hidden",
      background: `radial-gradient(120% 140% at 85% -10%, hsl(${h} 70% 38% / .85), transparent 55%), linear-gradient(135deg, #1a1a1d 0%, hsl(${h} 35% 14%) 100%)`,
    }}>
      <svg viewBox="0 0 48 36" style={{ position: "absolute", right: 16, top: 12, width: 34, opacity: 0.5 }}><path fill="#ef5a4c" d="M2 34 13 2l11 17L35 2l11 32h-8.5L33 17l-9 15-9-15-4.5 17z" /></svg>
      <div style={{ position: "absolute", left: 18, bottom: 12, fontSize: tall ? 30 : 20, fontWeight: 800, letterSpacing: ".04em", color: "rgba(255,255,255,.92)", textShadow: "0 2px 12px rgba(0,0,0,.6)" }}>{name}</div>
    </div>
  );
}
