import { useCallback, useEffect, useState } from "react";
import { api, manage, studio, type GameSummary, type StudioContext } from "../../lib/api";
import { bytes, plural, when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { Icon } from "../../components/Icon";
import { Button, Empty, ErrorBanner, Panel, Pill } from "../../components/ui";
import { Explorer } from "../studio/Explorer";
import { useNavigate } from "react-router-dom";
import { RepairBody } from "../installer/RepairCentre";
import { Backups } from "../backups/Backups";
import { msg, supportText } from "../studio/shared";
import { Art } from "./shared";
import { ArtworkControls } from "./ArtworkControls";
import { Graphics, type Draft } from "./Graphics";
import { LaunchDialog, LaunchSettings, PreLaunch } from "./Launch";

const sections = [
  ["overview", "Overview"], ["files", "Game Files"], ["graphics", "Graphics Settings"], ["mods", "Mods"],
  ["backups", "Backups"], ["repair", "Repair Centre"], ["launch", "Launch Settings"], ["prelaunch", "Pre-Launch Check"],
] as const;
type Section = (typeof sections)[number][0];

export function Dashboard({ installationId, onBack }: { installationId: number; onBack: () => void }) {
  const { notify } = useApp();
  const [section, setSection] = useState<Section>("overview");
  const [sum, setSum] = useState<GameSummary | null>(null);
  const [ctx, setCtx] = useState<StudioContext | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [draft, setDraft] = useState<Draft>({});
  const [launching, setLaunching] = useState(false);

  const refresh = useCallback(async () => {
    try { setSum(await manage.summary(installationId)); setCtx(await studio.context(installationId)); setError(null); } catch (e) { setError(msg(e)); }
  }, [installationId]);
  useEffect(() => { void refresh(); }, [refresh]);

  const pending = Object.keys(draft).length;
  async function applyPending(): Promise<boolean> {
    try {
      const plan = await manage.graphicsPlan(installationId, Object.entries(draft));
      notify("ok", await manage.graphicsApply(plan.planId)); setDraft({}); return true;
    } catch (e) { notify("error", msg(e)); return false; }
  }
  const go = (s: string) => setSection((sections.find((x) => x[0] === s)?.[0] ?? "overview") as Section);

  return (
    <div className="page">
      <div className="row" style={{ marginBottom: 12 }}><Button small variant="quiet" onClick={onBack}><Icon name="up" size={14} />All games</Button></div>
      {error && <ErrorBanner message={error} />}
      {sum && (
        <div style={{ position: "relative", marginBottom: 18 }}>
          <Art gameId={sum.installation.gameId} name={sum.name} tall />
          <div style={{ position: "absolute", inset: 0, display: "flex", flexDirection: "column", justifyContent: "flex-end", padding: "0 18px 14px", pointerEvents: "none" }} />
          <div style={{ marginTop: 10 }}><ArtworkControls gameId={sum.installation.gameId} /></div>
          <div className="row" style={{ flexWrap: "wrap", marginTop: 12, justifyContent: "space-between" }}>
            <div className="row" style={{ flexWrap: "wrap", gap: 8 }}>
              <Pill>{sum.installation.gameId === "gta5-legacy" ? "Legacy edition" : sum.installation.gameId === "gta5-enhanced" ? "Enhanced edition" : "PC"}</Pill>
              <Pill tone={sum.folderValid ? "ok" : "bad"}>{sum.folderValid ? "Installed" : "Folder problem"}</Pill>
              <Pill tone={sum.folderValid ? "ok" : "bad"} >{sum.folderValid ? "Folder matches game" : "Verification failed"}</Pill>
              <Pill>{plural(sum.installedMods, "mod")} installed</Pill>
              <Pill>Version: {sum.gameVersion ?? "not available"}</Pill>
              {sum.updatesAvailable > 0 && <Pill tone="warn">{plural(sum.updatesAvailable, "mod update")}</Pill>}
            </div>
            <Button variant="primary" disabled={!sum.folderValid} onClick={() => setLaunching(true)}><Icon name="external" size={15} />Launch Game</Button>
          </div>
          <div className="faint small" style={{ marginTop: 6 }}>{sum.verificationNote} Game version cannot be read yet.</div>
        </div>)}
      <div className="tabs" role="tablist" aria-label="Game sections" style={{ flexWrap: "wrap" }}>
        {sections.map(([id, label]) => <button key={id} role="tab" className="tab" aria-selected={section === id} onClick={() => setSection(id)}>{label}{id === "graphics" && pending ? ` (${pending})` : ""}</button>)}
      </div>
      {sum && ctx && (
        <div role="tabpanel" className="stack">
          {!ctx.validation.valid && section !== "overview" && section !== "launch" && <div className="banner warn">This folder no longer matches {ctx.game.name}. Use Locate Folder in the Games library. File operations are unavailable until it validates.</div>}
          {section === "overview" && <OverviewPane sum={sum} ctx={ctx} go={go} />}
          {section === "files" && ctx.validation.valid && <FilesPane ctx={ctx} />}
          {section === "graphics" && <Graphics installationId={installationId} draft={draft} setDraft={setDraft} />}
          {section === "mods" && ctx.validation.valid && <ModsPane sum={sum} />}
          {section === "backups" && <BackupsPane path={sum.installation.path} />}
          {section === "repair" && ctx.validation.valid && <RepairBody ctx={ctx} />}
          {section === "launch" && <LaunchSettings installationId={installationId} />}
          {section === "prelaunch" && <PreLaunch installationId={installationId} pending={pending} go={go} />}
        </div>)}
      {launching && <LaunchDialog installationId={installationId} pending={pending} applyPending={applyPending} go={go} onClose={() => { setLaunching(false); void refresh(); }} />}
    </div>
  );
}

function OverviewPane({ sum, ctx, go }: { sum: GameSummary; ctx: StudioContext; go: (s: string) => void }) {
  const nav = useNavigate();
  const hist = useLoad(() => manage.launchHistory(sum.installation.id));
  return (
    <>
      <Panel title="Installation">
        <div className="kv"><span>Folder</span><span className="mono-sm">{sum.installation.path}</span><span>Recorded</span><span>{sum.installation.source === "manual" ? "Chosen by you" : "Detected"}, last seen {when(sum.installation.lastSeenAt)}</span>
          <span>Game version</span><span>Not available</span><span>Folder check</span><span>{sum.verificationNote}</span></div>
      </Panel>
      <Panel title="What is supported for this game">
        <div className="caps">{ctx.capabilities.map((c) => (<div className="cap" key={c.id} title={c.note}><span className="name">{c.label}</span><span className={`tag ${c.support === "experimental" ? "exp" : c.support === "not-supported" ? "off" : ""}`}>{supportText[c.support]}</span></div>))}
          <div className="cap"><span className="name">Graphics settings</span><span className={`tag ${sum.graphicsStatus === "research-required" ? "off" : "exp"}`}>{sum.graphicsStatus === "experimental" ? "Experimental" : sum.graphicsStatus === "read-only" ? "Read-only" : "Research required"}</span></div></div>
        <div className="row" style={{ marginTop: 14, flexWrap: "wrap" }}>
          <Button small onClick={() => go("prelaunch")}>Pre-Launch Check</Button><Button small onClick={() => nav("/mods/install")}>Install a mod</Button><Button small onClick={() => go("repair")}>Repair Centre</Button>
        </div>
      </Panel>
      <Panel title="Recent launches">
        {(hist.data ?? []).length === 0 ? <div className="muted">No launches recorded.</div> : <div className="list">{hist.data!.slice(0, 5).map((l) => <div className="list-row" key={l.id}>{l.exe} · {l.outcome === "started" ? "process started" : "failed"} · {when(l.at)}</div>)}</div>}
      </Panel>
    </>
  );
}

function FilesPane({ ctx }: { ctx: StudioContext }) {
  const nav = useNavigate();
  return (
    <>
      <div className="row" style={{ flexWrap: "wrap" }}>
        <span className="faint small">Mods folder and operation history are in Mods Centre:</span>
        <Button small variant="quiet" onClick={() => nav("/mods/workspace")}>Mod Workspace</Button><Button small variant="quiet" onClick={() => nav("/mods/history")}>Installation History</Button>
      </div>
      <Explorer ctx={ctx} />
    </>
  );
}

/** Mod management lives in Mods Centre; this is only a doorway so there is one place that does the work. */
function ModsPane({ sum }: { sum: GameSummary }) {
  const nav = useNavigate();
  return (
    <Panel title="Mods">
      <p className="muted" style={{ margin: "0 0 12px", maxWidth: "70ch" }}>{plural(sum.installedMods, "mod")} installed. {sum.updatesAvailable > 0 ? `${plural(sum.updatesAvailable, "update")} available.` : "No updates available."} Installing, updating, profiles, conflicts and the mods folder are managed in Mods Centre.</p>
      <div className="row" style={{ flexWrap: "wrap" }}>
        <Button variant="primary" onClick={() => nav("/mods/overview")}>Open Mods Centre</Button>
        <Button onClick={() => nav("/mods/my-mods")}>My Mods</Button><Button onClick={() => nav("/mods/install")}>Install Mods</Button>
        <Button onClick={() => nav("/mods/conflicts")}>Conflicts</Button><Button onClick={() => nav("/mods/updates")}>Updates</Button>
      </div>
    </Panel>
  );
}

function BackupsPane({ path }: { path: string }) {
  const { data, error } = useLoad(api.backupList);
  const mine = (data ?? []).filter((b) => b.sources.some((s) => s.toLowerCase().startsWith(path.toLowerCase())) || b.label.startsWith("pre-"));
  return (
    <>
      <Panel title="Backups for this game">
        <p className="muted" style={{ margin: "0 0 10px", maxWidth: "72ch" }}>Safety backups are made automatically before a mod replaces a file, before a repair overwrites one, and before graphics settings change. They are listed here with any backup that covers this game folder.</p>
        {error && <ErrorBanner message={error} />}
        {mine.length === 0 ? <Empty title="No backups yet">Backups made before installs, repairs and settings changes appear here.</Empty> : (
          <div className="list">{mine.map((b) => <div className="list-row row-between" key={b.id}><div><strong>{b.label}</strong> <Pill tone={b.verified ? "ok" : "warn"}>{b.verified ? "Verified" : "Not verified"}</Pill><div className="faint small">{when(b.createdAt)} · {plural(b.fileCount, "file")} · {bytes(b.totalBytes)}</div></div></div>)}</div>)}
      </Panel>
      <div className="faint small">Create, verify and restore any backup below. A full copy of a game folder can be very large, so back up the folders you care about (for example the mods folder).</div>
      <Backups />
    </>
  );
}
