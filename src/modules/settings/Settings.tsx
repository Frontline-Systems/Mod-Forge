import type { ReactNode } from "react";
import { useNavigate, useSearchParams } from "react-router-dom";
import { SECTIONS } from "./sections";
import { api, pickFolder } from "../../lib/api";
import { bytes, when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { Appearance } from "./Appearance";
import { ArtworkSettings } from "./ArtworkSettings";
import { Button, PageHead, Panel, Pill, Segmented, Switch } from "../../components/ui";

function Row({ title, hint, children }: { title: string; hint?: ReactNode; children: ReactNode }) {
  return (
    <div className="list-row row-between" style={{ alignItems: "flex-start", gap: 24 }}>
      <div style={{ minWidth: 0 }}>
        <div style={{ fontWeight: 600 }}>{title}</div>
        {hint && <div className="muted small" style={{ marginTop: 2 }}>{hint}</div>}
      </div>
      <div className="row" style={{ flex: "none" }}>{children}</div>
    </div>
  );
}

export function Settings() {
  const { info, settings, setSetting, refreshInfo, notify } = useApp();
  const nav = useNavigate();
  const diag = useLoad(api.diagnostics);
  const d = diag.data;
  const [params] = useSearchParams();
  const sec = params.get("s") ?? "general";
  const fail = (e: unknown) => notify("error", e instanceof Error ? e.message : String(e));

  async function changeBackupRoot() {
    try {
      const p = await pickFolder();
      if (p) { await setSetting("backup_root", p); await refreshInfo(); }
    } catch (e) { fail(e); }
  }
  async function resetBackupRoot() { await setSetting("backup_root", ""); await refreshInfo(); }
  const open = (k: "data" | "logs" | "backups") => void api.openLocation(k).catch(fail);

  const content: Record<string, ReactNode> = {
    general: (
      <Panel title="General">
        <Row title="Open on start" hint="The page ModForge shows when it launches.">
          <Segmented label="Start page" value={settings.start_page as "overview" | "library"} onChange={(v) => setSetting("start_page", v)}
            options={[{ value: "overview", label: "Overview" }, { value: "library", label: "Games Library" }]} />
        </Row>
      </Panel>),
    appearance: <Appearance />,
    games: (
      <div className="stack">
        <ArtworkSettings />
        <Panel title="Application data">
          <div className="list">
            <Row title="Application data" hint="Database, logs and the artwork cache."><Button small variant="quiet" onClick={() => open("data")}>Open</Button></Row>
            <div className="list-row mono">{info.dataDir}</div>
          </div>
        </Panel>
      </div>),
    mods: (
      <Panel title="Mods & Installation">
        <p className="muted" style={{ margin: "0 0 12px", maxWidth: "70ch" }}>The installer always shows a preview and asks you to confirm before it changes anything, and it makes a safety backup before replacing a file. These protections are always on and are not optional.</p>
        <Button small onClick={() => nav("/mods/overview")}>Open Mod Centre</Button>
      </Panel>),
    backups: (
      <Panel title="Backups & Recovery">
        <div className="list">
          <Row title="Backup location" hint="New backups are stored here. Existing backups stay where they were created.">
            <Button small onClick={changeBackupRoot}>Change</Button>
            <Button small variant="quiet" disabled={!settings.backup_root} onClick={resetBackupRoot}>Use default</Button>
            <Button small variant="quiet" onClick={() => open("backups")}>Open</Button>
          </Row>
          <div className="list-row mono">{info.backupRoot}</div>
          <Row title="Manage backups" hint="Create, verify and restore backups."><Button small onClick={() => nav("/backups")}>Open Backup Centre</Button></Row>
        </div>
      </Panel>),
    savestudio: (
      <Panel title="Save Studio">
        <div className="list">
          <Row title="Scan automatically" hint="Look for new PC saves when Save Studio opens. Read-only."><Switch checked={settings.ss_autoscan !== "false"} onChange={(v) => setSetting("ss_autoscan", String(v))} label="Scan automatically" /></Row>
          <Row title="Default export folder" hint={settings.ss_export_dir || "Ask every time."}>
            <span className="row" style={{ gap: 6 }}>
              <Button small onClick={async () => { const d = await pickFolder(); if (d) await setSetting("ss_export_dir", d); }}>Choose…</Button>
              {settings.ss_export_dir && <Button small variant="quiet" onClick={() => setSetting("ss_export_dir", "")}>Clear</Button>}
            </span>
          </Row>
          <Row title="Custom save folders" hint="Set per game in Save Studio → Settings."><span /></Row>
          <Row title="Editing" hint="PC saves are read-only until their formats are validated, and imports are always copies."><span /></Row>
        </div>
      </Panel>),
    privacy: (
      <Panel title="Privacy & Security">
        <div className="list">
          <Row title="Telemetry" hint="ModForge does not collect or send usage data."><Pill tone="ok">None</Pill></Row>
          <Row title="Network use" hint="Update checks (GitHub), game artwork (Steam and, if you add a key, SteamGridDB) only. Nothing else."><span /></Row>
          <Row title="Your files" hint="Game and save files are only changed after a preview you confirm, with a safety backup first."><span /></Row>
        </div>
      </Panel>),
    ingame: (
      <Panel title="In-Game Tools">
        <p className="muted" style={{ margin: "0 0 12px", maxWidth: "70ch" }}>These tools from ModForge 0.4 still work for GTA V Legacy story mode. They are experimental, and Phase 8 brings them into the 2.0 design.</p>
        <div className="list">
          <Row title="Runtime Centre" hint="Installs and checks the ModForge loader and runtime in the game folder."><Button small onClick={() => nav("/runtime")}>Open</Button></Row>
          <Row title="ModForge Live" hint="Appearance and controls of the in-game menu."><Button small onClick={() => nav("/live")}>Open</Button></Row>
        </div>
      </Panel>),
    advanced: (
      <Panel title="Diagnostics and logging" aside={<Button small variant="quiet" onClick={() => void diag.reload()}>Refresh</Button>}>
        <div className="list">
          <Row title="Log detail" hint="Applies the next time ModForge starts. Logs have your user folder replaced by %USERPROFILE%.">
            <select className="select" aria-label="Log detail" value={settings.log_level} onChange={(e) => setSetting("log_level", e.target.value)}>
              <option value="error">Errors only</option>
              <option value="warn">Warnings</option>
              <option value="info">Normal</option>
              <option value="debug">Detailed</option>
            </select>
          </Row>
          <Row title="Log files" hint={d ? (d.logFiles.length ? d.logFiles.map((f) => `${f.name} (${bytes(f.bytes)})`).join(", ") : "No log files yet.") : "Loading…"}>
            <Button small variant="quiet" onClick={() => open("logs")}>Open log folder</Button>
          </Row>
          <Row title="Database" hint={d ? `Schema version ${info.schemaVersion}. ${bytes(d.dbBytes)}. ${d.migrations.length} migration${d.migrations.length === 1 ? "" : "s"} applied (latest ${when(d.migrations.at(-1)?.appliedAt)}).` : "Loading…"}>
            {d && (d.dbCheck === "ok" ? <Pill tone="ok">Integrity check passed</Pill> : <Pill tone="bad">{d.dbCheck}</Pill>)}
          </Row>
        </div>
        <div className="faint small" style={{ margin: "14px 0 6px" }}>Latest log lines</div>
        <div className="logbox" tabIndex={0}>{d && d.logTail.length ? d.logTail.join("\n") : "No log lines yet."}</div>
      </Panel>),
    about: (
      <Panel title="About ModForge">
        <div className="list">
          <Row title="Made by"><span>Frontline Systems</span></Row>
          <Row title="Version"><span>{info.version}</span></Row>
          <Row title="System"><span className="muted">{info.os}, {info.arch}</span></Row>
          <Row title="Database file"><span className="mono muted">{info.dbPath}</span></Row>
        </div>
      </Panel>),
  };

  const current = SECTIONS.some((x) => x.id === sec) ? sec : "general";

  return (
    <div className="page">
      {<PageHead title={SECTIONS.find((x) => x.id === current)?.label ?? "Settings"} lede="Preferences are saved on this PC and applied immediately." />}
      <div style={{ maxWidth: current === "appearance" ? undefined : 860 }}>{content[current]}</div>
    </div>
  );
}
