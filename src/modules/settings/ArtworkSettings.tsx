import { useState } from "react";
import { artwork } from "../../lib/api";
import { bytes } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { Button, Panel, Pill } from "../../components/ui";
import { msg } from "../studio/shared";

export function ArtworkSettings() {
  const { notify } = useApp();
  const { data, reload } = useLoad(artwork.status);
  const [key, setKey] = useState("");

  async function run(fn: () => Promise<unknown>, ok: string) {
    try { await fn(); notify("ok", ok); await reload(); } catch (e) { notify("error", msg(e)); }
  }

  return (
    <Panel title="Game artwork">
      <p className="muted" style={{ margin: "0 0 12px", maxWidth: "70ch" }}>
        ModForge finds artwork for your games automatically and keeps a copy on this PC, so it is not downloaded again each time. Artwork comes from the Steam store
        servers and, optionally, SteamGridDB. It is shown only in your own library and is never included in the ModForge installer. Artwork belongs to its owners.
      </p>
      <div className="row" style={{ flexWrap: "wrap", gap: 10, marginBottom: 14 }}>
        <Pill tone={data && data.entries ? "ok" : "plain"}>{data ? `${data.entries} images · ${bytes(data.cacheBytes)}` : "…"}</Pill>
        {data?.busy && <Pill>Checking for artwork…</Pill>}
        <Button small onClick={() => void run(() => artwork.refresh(null, true), "Checking for newer artwork in the background.")}>Refresh all artwork</Button>
        <Button small variant="quiet" onClick={() => void run(artwork.clearCache, "Artwork cache cleared. Images will be fetched again when needed.")}>Clear artwork cache</Button>
      </div>
      <div className="faint small">SteamGridDB (optional)</div>
      <div className="muted small" style={{ margin: "2px 0 8px", maxWidth: "70ch" }}>
        Without a key, games sold on Steam still get their Steam artwork. A free SteamGridDB API key adds more artwork, logos and alternatives to choose from, and covers games
        that are not on Steam. Create one in your SteamGridDB account preferences. The key is stored only on this PC and is sent only to SteamGridDB.
      </div>
      <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
        <input className="input" type="password" autoComplete="off" placeholder={data?.hasKey ? "A key is saved (hidden)" : "Paste your SteamGridDB API key"} aria-label="SteamGridDB API key"
          value={key} onChange={(e) => setKey(e.target.value)} style={{ maxWidth: 340 }} />
        <Button small variant="primary" disabled={!key.trim()} onClick={() => void run(async () => { await artwork.setKey(key.trim()); setKey(""); await artwork.refresh(null, false); }, "API key saved.")}>Save key</Button>
        {data?.hasKey && <Button small variant="quiet" onClick={() => void run(() => artwork.setKey(""), "API key removed.")}>Remove key</Button>}
      </div>
    </Panel>
  );
}
