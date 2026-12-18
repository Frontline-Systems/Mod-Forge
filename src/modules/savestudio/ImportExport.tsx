import { useState } from "react";
import { pickFile, pickFolder, saves as api, type SaveRecord } from "../../lib/api";
import { bytes } from "../../lib/format";
import { useApp } from "../../app/AppContext";
import { Button, Dialog, Segmented } from "../../components/ui";
import { PC_GAMES, gameTitle, msg, useStudio } from "./ctx";

export function ImportExport() {
  const { saves, reload, selected, select } = useStudio();
  const { notify, settings } = useApp();
  const [game, setGame] = useState("gta5-legacy");
  const [last, setLast] = useState<string | null>(null);
  const [dup, setDup] = useState<{ path: string; of: SaveRecord } | null>(null);

  async function doImport(path?: string, force = false) {
    try {
      const p = path ?? (await pickFile()); if (!p) return;
      const r = await api.import(p, "pc", game);
      const same = saves.find((s) => s.id !== r.id && s.blake3 === r.blake3 && !s.missing);
      if (same && !force) { setDup({ path: p, of: same }); }
      notify("ok", `Imported ${r.name} for ${gameTitle(game)} (hash verified). Your original was not changed and nothing was written to the game's folder.`);
      await reload();
    } catch (e) { notify("error", msg(e)); }
  }
  async function doExport() {
    if (!selected) return;
    try {
      const d = settings.ss_export_dir || (await pickFolder()); if (!d) return;
      const x = await api.export(selected, d);
      setLast(`${x.dest} (${bytes(x.size)}, hash verified)`); notify("ok", "Exported a copy.");
    } catch (e) { notify("error", msg(e)); }
  }
  return (
    <div className="ss-page">
      <div className="ss-head"><h2>Import &amp; Export</h2></div>
      <div className="ss-box">
        <h3 className="ss-h">Import a PC save</h3>
        <p className="muted small">Copies the file into ModForge's own folder and checks the copy matches. Imported saves never overwrite a save in the game's folder. Choose the game and edition first: a file that does not look like that game's save is refused, so GTA V Legacy and Enhanced saves can't be mixed up.</p>
        <div className="row" style={{ margin: "12px 0", flexWrap: "wrap" }}>
          <Segmented label="Game" value={game} onChange={setGame} options={PC_GAMES.map((g) => ({ value: g.id, label: `${g.name === "Red Dead Redemption 2" ? "RDR2" : "GTA V"}${g.edition === "PC" ? "" : " " + g.edition}` }))} />
          <Button variant="primary" onClick={() => doImport()}>Choose file…</Button>
        </div>
      </div>
      <div className="ss-box">
        <h3 className="ss-h">Export</h3>
        <p className="muted small">Writes a copy to a folder you choose{settings.ss_export_dir ? " (your default export folder is set)" : ""}. It never overwrites an existing file and never writes into a game's save folder. Export a backup package from a save's backups once exporting backups is added.</p>
        <div className="row" style={{ marginTop: 10, flexWrap: "wrap" }}>
          <select className="select" aria-label="Save to export" value={selected ?? ""} onChange={(e) => select(e.target.value || null)} style={{ minWidth: 300 }}>
            <option value="">Choose a save…</option>{saves.filter((s) => !s.missing).map((s) => <option key={s.id} value={s.id}>{s.name} — {gameTitle(s.gameId)}{s.origin === "import" ? " (copy)" : ""}</option>)}</select>
          <Button variant="primary" disabled={!selected} onClick={doExport}>{settings.ss_export_dir ? "Export" : "Choose folder and export…"}</Button>
        </div>
        {last && <p className="small" style={{ marginTop: 10 }}>Exported to <span className="mono">{last}</span></p>}
      </div>
      {dup && (
        <Dialog title="Duplicate save" onClose={() => setDup(null)} actions={<Button variant="primary" onClick={() => setDup(null)}>OK</Button>}>
          <p>This file is byte-for-byte identical to <b className="mono">{dup.of.name}</b> ({gameTitle(dup.of.gameId)}), which Save Studio already has. The copy was kept; remove it from My Saves if you don't need it.</p>
        </Dialog>
      )}
    </div>
  );
}
