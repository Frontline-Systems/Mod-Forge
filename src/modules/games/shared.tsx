import type { CheckStatus } from "../../lib/api";
import { Pill } from "../../components/ui";

export const statusTone: Record<CheckStatus, "ok" | "warn" | "bad" | "plain"> = { passed: "ok", warning: "warn", failed: "bad", unknown: "plain", "not-checked": "plain" };
export const statusText: Record<CheckStatus, string> = { passed: "Passed", warning: "Warning", failed: "Failed", unknown: "Unknown", "not-checked": "Not checked" };
export const StatusPill = ({ s }: { s: CheckStatus }) => <Pill tone={statusTone[s]}>{statusText[s]}</Pill>;

/** Placeholder art: a branded gradient. Official artwork is not bundled and is not invented. */
export const artHue: Record<string, number> = { "gta5-legacy": 18, "gta5-enhanced": 350, rdr2: 28, fivem: 205 };
export function Art({ gameId, name, tall, src }: { gameId: string; name: string; tall?: boolean; src?: string }) {
  const h = artHue[gameId] ?? 0;
  if (src) {
    return (
      <div role="img" aria-label={`${name} cover image`} style={{ height: tall ? 190 : 150, borderRadius: tall ? 10 : "8px 8px 0 0", overflow: "hidden", background: "#111" }}>
        <img src={src} alt="" style={{ width: "100%", height: "100%", objectFit: "cover", display: "block" }} />
      </div>
    );
  }
  return (
    <div aria-hidden="true" style={{
      height: tall ? 190 : 120, borderRadius: tall ? 10 : "8px 8px 0 0", position: "relative", overflow: "hidden",
      background: `radial-gradient(120% 140% at 85% -10%, hsl(${h} 70% 38% / .85), transparent 55%), linear-gradient(135deg, #1a1a1d 0%, hsl(${h} 35% 14%) 100%)`,
    }}>
      <div style={{ position: "absolute", left: 18, bottom: 12, fontSize: tall ? 30 : 20, fontWeight: 800, letterSpacing: ".04em", color: "rgba(255,255,255,.92)", textShadow: "0 2px 12px rgba(0,0,0,.6)" }}>{name}</div>
      <div style={{ position: "absolute", right: 14, top: 10, fontSize: 11, letterSpacing: ".18em", color: "rgba(255,255,255,.45)" }}>MODFORGE</div>
    </div>
  );
}
