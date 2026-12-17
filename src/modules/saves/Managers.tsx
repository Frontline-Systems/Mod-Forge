import { useState } from "react";
import { pickFile, pickFolder, saves as api, type ScanReport } from "../../lib/api";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { Button, ErrorBanner, Panel, Segmented } from "../../components/ui";
import { SupportPill, gameLabel, msg, useStudio } from "./shared";

export function PcManager() {
  const { saves, reload, select, go } = useStudio();
  const { notify } = useApp();
  const [report, setReport] = useState<ScanReport | null>(null);
  const [busy, setBusy] = useState(false);
  const [edition, setEdition] = useState<"gta5-legacy" | "gta5-enhanced" | "rdr2">("gta5-legacy");
  const pc = saves.filter((s) => s.platform === "pc");
  const [reportPath, setReportPath] = useState<string | null>(null);
  async function makeReport() {
    try { const d = await pickFolder(); if (d) setReportPath(await api.report(d)); } catch (e) { notify("error", msg(e)); }
  }

  async function scan(extra?: { gameId: string; path: string }) {
    setBusy(true);
    try { setReport(await api.scan(extra)); await reload(); } catch (e) { notify("error", msg(e)); } finally { setBusy(false); }
  }
  async function manual() {
    try { const p = await pickFolder(); if (p) await scan({ gameId: edition, path: p }); } catch (e) { notify("error", msg(e)); }
  }
  async function importFile() {
    try {
      const p = await pickFile();
      if (!p) return;
      const r = await api.import(p, "pc", edition);
      notify("ok", `Imported ${r.name}. Your original was not changed.`); await reload();
    } catch (e) { notify("error", msg(e)); }
  }
  return (
    <div className="stack">
      <Panel title="PC saves">
        <p className="muted">Reads <span className="mono">Documents\Rockstar Games</span> for GTA V (Legacy and Enhanced) and Red Dead Redemption 2. Scanning is read-only. PC saves are inspected, backed up, restored and compared. <strong>Editing is not available</strong> until each game’s format has been validated.</p>
        <div className="row" style={{ marginTop: 12 }}><Button variant="primary" disabled={busy} onClick={() => scan()}>{busy ? "Scanning…" : "Scan this PC"}</Button></div>
        {report && (
          <div className="stack" style={{ marginTop: 14 }}>
            <p>{report.newSaves} new, {report.updated} already known, {report.nowMissing} no longer on disk.</p>
            <table className="fx"><thead><tr><th>Game</th><th>Folder</th><th>Found</th></tr></thead>
              <tbody>{report.folders.map((f) => <tr key={f.path}><td>{f.gameName}</td><td className="mono small">{f.path}</td><td>{f.exists ? f.found : "Folder not found"}</td></tr>)}</tbody></table>
          </div>
        )}
      </Panel>
      <Panel title="Add manually">
        <p className="muted small">Use this for saves in a non-standard place, or a save file copied from another PC. Choose the game it belongs to first.</p>
        <div className="row" style={{ margin: "10px 0" }}>
          <Segmented label="Game" value={edition} onChange={setEdition} options={[
            { value: "gta5-legacy", label: "GTA V Legacy" }, { value: "gta5-enhanced", label: "GTA V Enhanced" }, { value: "rdr2", label: "RDR2" }]} />
        </div>
        <div className="row"><Button onClick={manual}>Scan a folder…</Button><Button onClick={importFile}>Import a file…</Button></div>
      </Panel>
      <Panel title="Detection report">
        <p className="muted small">Creates a text file describing what ModForge found: names, sizes, hashes, header fields and how each file was identified. It contains no save contents, and your Windows user name is removed from paths. Share it to help correct format assumptions.</p>
        <div className="row" style={{ marginTop: 10 }}><Button onClick={makeReport} disabled={saves.length === 0}>Create report…</Button></div>
        {reportPath && <p className="small" style={{ marginTop: 8 }}>Saved to <span className="mono">{reportPath}</span></p>}
      </Panel>
      <Panel title={`Tracked PC saves (${pc.length})`}>
        {pc.length === 0 ? <p className="muted">None yet.</p> : (
          <ul className="list">{pc.map((s) => (
            <li key={s.id} className="list-row"><span><span className="mono">{s.name}</span> <span className="faint small">{gameLabel[s.gameId] ?? s.gameId}</span></span>
              <Button small onClick={() => { select(s.id); go("explorer"); }}>Inspect</Button></li>
          ))}</ul>
        )}
      </Panel>
    </div>
  );
}

export function Ps5Manager() {
  const { data, error } = useLoad(api.support);
  const { saves, reload, select, go } = useStudio();
  const { notify } = useApp();
  const ps5 = saves.filter((s) => s.platform === "ps5");
  async function importFile() {
    try {
      const p = await pickFile();
      if (!p) return;
      const r = await api.import(p, "ps5", null);
      notify("ok", `Imported ${r.name} as a file copy. This is not PS5 processing.`); await reload();
    } catch (e) { notify("error", msg(e)); }
  }
  if (error) return <ErrorBanner message={error} />;
  if (!data) return <p className="muted">Loading…</p>;
  const m = data.ps5;
  const col = (title: string, tone: string, items: { label: string; detail: string }[]) => (
    <Panel title={title}>
      <p className="faint small" style={{ marginBottom: 8 }}>{tone}</p>
      <ul className="list">{items.map((i) => <li key={i.label} className="list-row" style={{ display: "block" }}><strong>{i.label}</strong><div className="muted small">{i.detail}</div></li>)}</ul>
    </Panel>
  );
  return (
    <div className="stack">
      <div className="banner warn">
        <strong>PS5 save processing is not available in ModForge.</strong> PlayStation saves are encrypted per console and account. ModForge does not extract keys, bypass console security or fake results. Priority game: GTA VI. Nothing here has been tested on a real console.
      </div>
      <div className="split">
        {col("Works without any external service", "Available in this build", m.independent)}
        {col("Needs an authorised external dependency", "Not built in; would only be added with proper rights", m.external)}
      </div>
      {col("Unavailable", "Not possible within ModForge’s rules", m.unavailable)}
      <Panel title="Third-party observations (not verified by ModForge)">
        <ul className="list">{m.thirdPartyNotes.map((n) => <li key={n} className="list-row muted small">{n}</li>)}</ul>
        <p className="faint small" style={{ marginTop: 8 }}>{m.source}</p>
      </Panel>
      <Panel title="Import a PS5 save file you already have" aside={<Button onClick={importFile}>Import file…</Button>}>
        <p className="muted small">Keeps a verified copy and lets you back it up, export it and compare it by file size and hash. Decrypted contents are not readable here.</p>
        {ps5.length > 0 && <ul className="list" style={{ marginTop: 8 }}>{ps5.map((s) => (
          <li key={s.id} className="list-row"><span className="mono">{s.name}</span><Button small onClick={() => { select(s.id); go("explorer"); }}>Inspect</Button></li>
        ))}</ul>}
      </Panel>
      <Panel title="Capabilities by game">
        {data.games.filter((g) => g.platform === "ps5").map((g) => (
          <table key={g.gameId} className="fx"><thead><tr><th colSpan={2}>{g.name}</th></tr></thead>
            <tbody>{g.features.map((f) => <tr key={f.label}><td>{f.label}</td><td><SupportPill s={f.support} /> <span className="muted small">{f.note}</span></td></tr>)}</tbody></table>
        ))}
      </Panel>
    </div>
  );
}
