import { useNavigate } from "react-router-dom";
import { type StudioContext } from "../../lib/api";
import { bytes, plural } from "../../lib/format";
import { Button, Panel, Pill } from "../../components/ui";
import { ModsFolder } from "./ModsFolder";

/** The mods folder for one game. Creating it is not the same as the game loading from it: that needs game-specific redirection, which is separate work. */
export function Workspace({ ctx, refresh }: { ctx: StudioContext; refresh: () => Promise<void> }) {
  const nav = useNavigate();
  const ws = ctx.modsFolder;
  const cap = ctx.capabilities.find((c) => c.id === "mods_folder");
  const supported = cap?.support === "experimental";
  const tools: { name: string; state: string; note: string }[] = [
    { name: "Restore original files", state: "Per file or per mod", note: "Restore a single file from Game File Studio, or restore a mod's replaced originals by uninstalling it or using Repair Centre." },
    { name: "Back up the workspace", state: "Use Backups", note: "The workspace copies are duplicates of your original files. Backups handles the files ModForge changes." },
    { name: "Reset or remove the workspace", state: "Not available", note: "ModForge does not delete a mods folder on its own. Removing one needs a deletion workflow with its own approval step, which has not been built, so the folder is left for you to remove yourself." },
  ];
  return (
    <div className="stack">
      <Panel title={`Mod workspace: ${ctx.game.name}`}>
        <dl className="kv">
          <dt>Location</dt><dd className="mono-sm">{ws?.modsDir ?? "Not applicable"}</dd>
          <dt>Status</dt><dd>{!supported ? <Pill>Not supported for this game yet</Pill> : ws?.exists ? <Pill tone="ok">Folder exists</Pill> : <Pill>Not created yet</Pill>}{ws && ws.managedFiles > 0 && <span className="muted"> {plural(ws.managedFiles, "file")} copied by ModForge ({bytes(ws.managedBytes)})</span>}</dd>
        </dl>
        <div className="banner" style={{ marginTop: 12 }}><strong>A folder is not a loader.</strong> Creating the mods folder does not mean the game reads from it. Game-specific redirection is separate work that must be built and tested in-game, and has not been.</div>
        <div className="row" style={{ marginTop: 12, flexWrap: "wrap" }}>
          <Button disabled={!ws?.exists} onClick={() => nav("/studio", { state: { inst: ctx.installation.id, startRel: "mods" } })} title={ws?.exists ? undefined : "Create the folder first"}>Browse workspace files</Button>
          <Button variant="quiet" onClick={() => nav("/backups")}>Open Backups</Button>
          <Button variant="quiet" onClick={() => nav("/repair")}>Open Repair Centre</Button>
        </div>
      </Panel>
      <ModsFolder ctx={ctx} refresh={refresh} />
      <Panel title="Other workspace tools">
        <div className="list">{tools.map((t) => <div className="list-row" key={t.name}><div className="row"><strong>{t.name}</strong><Pill>{t.state}</Pill></div><div className="muted small">{t.note}</div></div>)}</div>
      </Panel>
    </div>
  );
}
