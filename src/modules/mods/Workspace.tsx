import { useNavigate } from "react-router-dom";
import { type StudioContext } from "../../lib/api";
import { bytes, plural } from "../../lib/format";
import { Button, Panel, Pill } from "../../components/ui";
import { ModsFolder } from "./ModsFolder";
import { WorkspaceManage } from "./WorkspaceManage";

/** The mods folder for one game. Creating it is not the same as the game loading from it: that needs game-specific redirection, which is separate work. */
export function Workspace({ ctx, refresh }: { ctx: StudioContext; refresh: () => Promise<void> }) {
  const nav = useNavigate();
  const ws = ctx.modsFolder;
  const cap = ctx.capabilities.find((c) => c.id === "mods_folder");
  const supported = cap?.support === "experimental";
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
      <WorkspaceManage ctx={ctx} refresh={refresh} />
    </div>
  );
}
