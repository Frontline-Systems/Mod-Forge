import { useEffect, useState } from "react";
import { saves as api, type SaveInspection, type SaveRecord } from "../../lib/api";
import { bytes, when } from "../../lib/format";
import { useApp } from "../../app/AppContext";
import { Button, Dialog, Empty, Panel, Pill } from "../../components/ui";
import { IdentPill, SavePicker, StatusPill, gameLabel, msg, useStudio } from "./shared";

export function MySaves() {
  const { saves, reload, select, go } = useStudio();
  const { notify } = useApp();
  const [removing, setRemoving] = useState<SaveRecord | null>(null);

  async function remove() {
    if (!removing) return;
    try { await api.remove(removing.id); notify("ok", "Removed from Save Studio."); setRemoving(null); await reload(); }
    catch (e) { notify("error", msg(e)); }
  }
  if (saves.length === 0) return <Empty title="No saves yet">Use the PC or PS5 Save Manager to scan or import saves.</Empty>;
  return (
    <>
      <Panel>
        <table className="fx">
          <thead><tr><th>Name</th><th>Game</th><th>Platform</th><th>Size</th><th>Modified</th><th>Check</th><th></th></tr></thead>
          <tbody>
            {saves.map((s) => (
              <tr key={s.id}>
                <td><span className="mono">{s.name}</span>{s.missing && <> <Pill tone="warn">Not on disk</Pill></>}{s.origin === "import" && <> <Pill>Imported copy</Pill></>}</td>
                <td>{gameLabel[s.gameId] ?? s.gameId}</td><td>{s.platform.toUpperCase()}</td><td>{bytes(s.size)}</td>
                <td>{s.modified ? when(new Date(s.modified * 1000).toISOString()) : "—"}</td>
                <td><IdentPill i={s.identified} /></td>
                <td style={{ whiteSpace: "nowrap" }}>
                  <Button small onClick={() => { select(s.id); go("explorer"); }}>Inspect</Button>{" "}
                  <Button small variant="quiet" onClick={() => setRemoving(s)}>Remove</Button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </Panel>
      {removing && (
        <Dialog title="Remove from Save Studio?" onClose={() => setRemoving(null)}
          actions={<><Button onClick={() => setRemoving(null)}>Cancel</Button><Button variant="danger" onClick={remove}>Remove</Button></>}>
          {removing.origin === "scan"
            ? <p>This only forgets the record. The save file in your game folder is not touched.</p>
            : <p>This deletes ModForge’s own imported copy. Your original file, wherever it came from, is not touched. Backups are kept.</p>}
        </Dialog>
      )}
    </>
  );
}

export function Explorer() {
  const { selected, select } = useStudio();
  const [data, setData] = useState<{ record: SaveRecord; inspection: SaveInspection } | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    setData(null); setError(null);
    if (!selected) return;
    api.inspect(selected).then(setData).catch((e) => setError(msg(e)));
  }, [selected]);
  const groups: ["file" | "header" | "payload", string][] = [["file", "File"], ["header", "Header"], ["payload", "Payload"]];
  return (
    <div className="stack">
      <Panel><SavePicker value={selected} onChange={select} label="Inspect" /></Panel>
      {error && <div className="banner" role="alert">{error}</div>}
      {data && (
        <>
          <Panel title={data.inspection.gameName} aside={<IdentPill i={data.inspection.identified} />}>
            <p className="muted small">{data.inspection.reason}</p>
            <p className="faint small mono">{data.record.path}</p>
          </Panel>
          {groups.map(([g, title]) => {
            const rows = data.inspection.sections.filter((x) => x.group === g);
            if (!rows.length) return null;
            return (
              <Panel key={g} title={title}>
                <table className="fx">
                  <thead><tr><th>Field</th><th>Value</th><th>Status</th><th>Note</th></tr></thead>
                  <tbody>{rows.map((r) => (
                    <tr key={r.label}><td>{r.label}</td><td className="mono">{r.value ?? "—"}</td><td><StatusPill s={r.status} /></td><td className="muted small">{r.note}</td></tr>
                  ))}</tbody>
                </table>
              </Panel>
            );
          })}
        </>
      )}
    </div>
  );
}
