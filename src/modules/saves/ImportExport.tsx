import { useState } from "react";
import { pickFile, pickFolder, saves as api } from "../../lib/api";
import { bytes } from "../../lib/format";
import { useApp } from "../../app/AppContext";
import { Button, Panel, Segmented } from "../../components/ui";
import { CloudProcessing } from "./CloudProcessing";
import { SavePicker, msg, useStudio } from "./shared";

export function ImportExport() {
  const { selected, select, reload } = useStudio();
  const { notify } = useApp();
  const [platform, setPlatform] = useState<"pc" | "ps5">("pc");
  const [game, setGame] = useState("gta5-legacy");
  const [last, setLast] = useState<string | null>(null);

  async function doImport() {
    try {
      const p = await pickFile(); if (!p) return;
      const r = await api.import(p, platform, platform === "pc" ? game : null);
      notify("ok", `Imported ${r.name} (hash verified). Your original was not changed.`); await reload();
    } catch (e) { notify("error", msg(e)); }
  }
  async function doExport() {
    if (!selected) return;
    try {
      const d = await pickFolder(); if (!d) return;
      const x = await api.export(selected, d);
      setLast(`${x.dest} (${bytes(x.size)}, hash verified)`); notify("ok", "Exported a copy.");
    } catch (e) { notify("error", msg(e)); }
  }
  return (
    <div className="stack">
      <Panel title="Import">
        <p className="muted small">Copies the file into ModForge’s own folder and checks the copy matches. The original is never modified.</p>
        <div className="row" style={{ margin: "10px 0" }}>
          <Segmented label="Platform" value={platform} onChange={setPlatform} options={[{ value: "pc", label: "PC" }, { value: "ps5", label: "PS5 file" }]} />
          {platform === "pc" && <Segmented label="Game" value={game} onChange={setGame} options={[
            { value: "gta5-legacy", label: "GTA V Legacy" }, { value: "gta5-enhanced", label: "GTA V Enhanced" }, { value: "rdr2", label: "RDR2" }]} />}
        </div>
        <Button variant="primary" onClick={doImport}>Choose file…</Button>
      </Panel>
      <Panel title="Export">
        <p className="muted small">Writes a copy to a folder you choose. It never overwrites an existing file and never writes into a game’s save folder.</p>
        <SavePicker value={selected} onChange={select} />
        <div className="row" style={{ marginTop: 12 }}><Button variant="primary" disabled={!selected} onClick={doExport}>Choose folder and export…</Button></div>
        {last && <p className="small" style={{ marginTop: 10 }}>Exported to <span className="mono">{last}</span></p>}
      </Panel>
      <CloudProcessing />
    </div>
  );
}
