import { useState } from "react";
import { artwork, type ArtAlt, type ArtKind } from "../../lib/api";
import { useApp } from "../../app/AppContext";
import { Button, Dialog } from "../../components/ui";
import { msg } from "../studio/shared";

const kinds: [ArtKind, string][] = [["cover", "Cover"], ["banner", "Banner"], ["hero", "Background"], ["logo", "Logo"]];

/** Per-game artwork actions: refresh, choose another image, restore the automatic default. */
export function ArtworkControls({ gameId }: { gameId: string }) {
  const { notify } = useApp();
  const [dlg, setDlg] = useState<{ kind: ArtKind; alts: ArtAlt[] | null; error: string | null } | null>(null);

  async function load(kind: ArtKind) {
    setDlg({ kind, alts: null, error: null });
    try { setDlg({ kind, alts: await artwork.alternatives(gameId, kind), error: null }); }
    catch (e) { setDlg({ kind, alts: [], error: msg(e) }); }
  }
  async function pickAlt(a: ArtAlt) {
    if (!dlg) return;
    try { await artwork.choose(gameId, dlg.kind, a.url); notify("ok", "Artwork changed."); setDlg(null); }
    catch (e) { notify("error", msg(e)); }
  }

  return (
    <>
      <div className="row" style={{ gap: 6, flexWrap: "wrap" }}>
        <Button small variant="quiet" onClick={() => { void artwork.refresh(gameId, true).then(() => notify("ok", "Checking for newer artwork in the background.")).catch((e) => notify("error", msg(e))); }}>Refresh artwork</Button>
        <Button small variant="quiet" onClick={() => void load("hero")}>Choose artwork</Button>
        <Button small variant="quiet" onClick={() => { void artwork.restore(gameId).then(() => notify("ok", "Back to automatic artwork.")).catch((e) => notify("error", msg(e))); }}>Restore default</Button>
      </div>
      {dlg && (
        <Dialog title="Choose artwork" onClose={() => setDlg(null)} actions={<Button variant="quiet" onClick={() => setDlg(null)}>Close</Button>}>
          <div className="row" style={{ gap: 6, marginBottom: 12, flexWrap: "wrap" }}>
            {kinds.map(([k, l]) => <Button key={k} small variant={dlg.kind === k ? "primary" : "quiet"} onClick={() => void load(k)}>{l}</Button>)}
          </div>
          {dlg.error && <div className="banner warn">{dlg.error}</div>}
          {!dlg.error && dlg.alts === null && <div className="muted">Loading options from SteamGridDB…</div>}
          {dlg.alts && dlg.alts.length === 0 && !dlg.error && <div className="muted">No alternatives found for this game.</div>}
          <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(150px, 1fr))", gap: 10 }}>
            {dlg.alts?.map((a) => (
              <button key={a.url} onClick={() => void pickAlt(a)} title={`${a.width}×${a.height}${a.style ? " · " + a.style : ""}`}
                style={{ border: "1px solid var(--line-strong)", borderRadius: 8, padding: 0, background: "#111", cursor: "pointer", overflow: "hidden" }}>
                <img src={a.thumb} alt={`${dlg.kind} option`} loading="lazy" style={{ width: "100%", height: 100, objectFit: "contain", display: "block" }} />
              </button>
            ))}
          </div>
          <div className="faint small" style={{ marginTop: 12 }}>Artwork is provided by SteamGridDB and belongs to its owners and creators.</div>
        </Dialog>)}
    </>
  );
}
