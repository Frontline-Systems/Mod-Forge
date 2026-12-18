import { useMemo, useState } from "react";
import { pickFolder, saves as api, type SaveRecord } from "../../lib/api";
import { bytes, when } from "../../lib/format";
import { useApp } from "../../app/AppContext";
import { Button, Dialog, Empty, Pill, Segmented } from "../../components/ui";
import { BackupDialog } from "./Backups";
import { PC_GAMES, backupsFor, gameTitle, integrity, msg, slotOf, useStudio } from "./ctx";

type Sort = "modified" | "name" | "game" | "size";

export function MySaves() {
  const { saves, backups, reload, select, go } = useStudio();
  const { notify, settings } = useApp();
  const [view, setView] = useState<"grid" | "list">("list");
  const [q, setQ] = useState("");
  const [game, setGame] = useState("all");
  const [status, setStatus] = useState<"all" | "backed" | "unbacked" | "warn">("all");
  const [sort, setSort] = useState<Sort>("modified");
  const [removing, setRemoving] = useState<SaveRecord | null>(null);
  const [backing, setBacking] = useState<SaveRecord | null>(null);
  const [where, setWhere] = useState<SaveRecord | null>(null);

  const shown = useMemo(() => {
    const t = q.trim().toLowerCase();
    return saves
      .filter((s) => (game === "all" || s.gameId === game) && (!t || `${s.name} ${gameTitle(s.gameId)} ${s.path}`.toLowerCase().includes(t)))
      .filter((s) => status === "all" || (status === "backed" ? backupsFor(backups, s.id).length > 0 : status === "unbacked" ? backupsFor(backups, s.id).length === 0 : integrity(s).tone !== "ok"))
      .sort((a, b) => sort === "name" ? a.name.localeCompare(b.name) : sort === "game" ? gameTitle(a.gameId).localeCompare(gameTitle(b.gameId)) || a.name.localeCompare(b.name) : sort === "size" ? b.size - a.size : (b.modified ?? 0) - (a.modified ?? 0));
  }, [saves, backups, q, game, status, sort]);

  async function remove() {
    if (!removing) return;
    try { await api.remove(removing.id); notify("ok", "Removed from Save Studio."); setRemoving(null); await reload(); } catch (e) { notify("error", msg(e)); }
  }
  async function duplicate(s: SaveRecord) {
    try { const c = await api.duplicate(s.id); notify("ok", `Duplicated ${c.name} into ModForge's own folder. The game's folder was not touched.`); await reload(); } catch (e) { notify("error", msg(e)); }
  }
  async function exportOne(s: SaveRecord) {
    try {
      const d = settings.ss_export_dir || (await pickFolder()); if (!d) return;
      const x = await api.export(s.id, d); notify("ok", `Exported to ${x.dest} (hash verified).`); await reload();
    } catch (e) { notify("error", msg(e)); }
  }
  const actions = (s: SaveRecord) => (
    <div className="ss-acts">
      <Button small disabled title="Editing is not available: no game's save format has been validated yet.">Open in Editor</Button>
      <Button small onClick={() => setBacking(s)} disabled={s.missing}>Back up</Button>
      <Button small onClick={() => duplicate(s)} disabled={s.missing}>Duplicate</Button>
      <Button small onClick={() => { select(s.id); go("compare"); }} disabled={s.missing}>Compare</Button>
      <Button small onClick={() => exportOne(s)} disabled={s.missing}>Export</Button>
      <Button small onClick={() => setWhere(s)}>Locate file</Button>
      <Button small onClick={() => { select(s.id); go("restore"); }}>Restore previous</Button>
      <Button small variant="quiet" onClick={() => setRemoving(s)}>{s.origin === "import" ? "Delete copy" : "Remove"}</Button>
    </div>
  );
  const meta = (s: SaveRecord) => {
    const b = backupsFor(backups, s.id), i = integrity(s);
    return { b, i, slot: slotOf(s.name), when: s.modified ? when(new Date(s.modified * 1000).toISOString()) : "—" };
  };

  return (
    <div className="ss-page">
      <div className="ss-head"><h2>My Saves</h2>
        <Segmented label="View" value={view} onChange={setView} options={[{ value: "list", label: "List" }, { value: "grid", label: "Grid" }]} /></div>
      <div className="ss-filters">
        <input className="input" aria-label="Search saves" placeholder="Search saves…" value={q} onChange={(e) => setQ(e.target.value)} />
        <select className="select" aria-label="Game" value={game} onChange={(e) => setGame(e.target.value)}>
          <option value="all">All games</option>{PC_GAMES.map((g) => <option key={g.id} value={g.id}>{gameTitle(g.id)}</option>)}</select>
        <select className="select" aria-label="Status" value={status} onChange={(e) => setStatus(e.target.value as typeof status)}>
          <option value="all">Any status</option><option value="backed">Backed up</option><option value="unbacked">No backup</option><option value="warn">Needs attention</option></select>
        <select className="select" aria-label="Sort" value={sort} onChange={(e) => setSort(e.target.value as Sort)}>
          <option value="modified">Newest first</option><option value="name">Name</option><option value="game">Game</option><option value="size">Largest</option></select>
      </div>
      <p className="faint small">Only details ModForge can actually read are shown. Character, mission, completion and playtime are inside encrypted data, so they are not listed.</p>
      {shown.length === 0 ? <Empty title={saves.length ? "No saves match" : "No saves yet"}>{saves.length ? "Try a different search or filter." : "Use Scan for Saves in the Overview, or import a save file."}</Empty>
        : view === "list" ? (
          <div className="ss-table">{shown.map((s) => { const m = meta(s); return (
            <div key={s.id} className="ss-row">
              <div className="ss-row-main">
                <b className="mono">{s.name}</b>
                <small>{gameTitle(s.gameId)}{m.slot ? ` · slot ${m.slot}` : ""}{m.slot === 16 ? " (autosave)" : ""} · {bytes(s.size)} · {m.when}</small>
              </div>
              <div className="ss-row-pills">
                {s.origin === "import" && <Pill>Imported copy</Pill>}
                <Pill tone={m.b.length ? "ok" : "plain"}>{m.b.length ? `${m.b.length} backup${m.b.length > 1 ? "s" : ""}` : "No backup"}</Pill>
                <Pill tone={m.i.tone}>{m.i.label}</Pill>
              </div>
              {actions(s)}
            </div>); })}</div>
        ) : (
          <div className="ss-tiles">{shown.map((s) => { const m = meta(s); return (
            <div key={s.id} className="ss-tile">
              <b className="mono">{s.name}</b><small>{gameTitle(s.gameId)}</small>
              <dl className="ss-kv"><dt>Slot</dt><dd>{m.slot ?? "—"}</dd><dt>Size</dt><dd>{bytes(s.size)}</dd><dt>Modified</dt><dd>{m.when}</dd></dl>
              <div className="row" style={{ gap: 6, flexWrap: "wrap" }}><Pill tone={m.b.length ? "ok" : "plain"}>{m.b.length ? "Backed up" : "No backup"}</Pill><Pill tone={m.i.tone}>{m.i.label}</Pill></div>
              {actions(s)}
            </div>); })}</div>
        )}
      {backing && <BackupDialog save={backing} onClose={() => setBacking(null)} />}
      {where && (
        <Dialog title="Save file location" onClose={() => setWhere(null)} actions={<><Button onClick={() => { void navigator.clipboard?.writeText(where.path); notify("ok", "Path copied."); }}>Copy path</Button><Button variant="primary" onClick={() => setWhere(null)}>Close</Button></>}>
          <p className="mono small" style={{ wordBreak: "break-all" }}>{where.path}</p>
          {where.importedFrom && <p className="muted small">Imported from <span className="mono">{where.importedFrom}</span></p>}
        </Dialog>
      )}
      {removing && (
        <Dialog title={removing.origin === "import" ? "Delete this copy?" : "Remove from Save Studio?"} onClose={() => setRemoving(null)}
          actions={<><Button onClick={() => setRemoving(null)}>Cancel</Button><Button variant="danger" onClick={remove}>{removing.origin === "import" ? "Delete copy" : "Remove"}</Button></>}>
          {removing.origin === "scan"
            ? <p>This only forgets the record. The save file in your game folder is <strong>not</strong> touched or deleted. Backups are kept.</p>
            : <p>This deletes ModForge's own imported copy. Your original file, wherever it came from, is not touched. Backups are kept.</p>}
        </Dialog>
      )}
    </div>
  );
}
