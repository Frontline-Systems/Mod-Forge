import type { ReactNode } from "react";
import { useNavigate, useSearchParams } from "react-router-dom";
import { SECTIONS } from "./sections";
import { api, pickFolder } from "../../lib/api";
import { bytes, when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { Updates } from "./Updates";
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

const Note = ({ title, children }: { title: string; children: ReactNode }) => <Panel title={title}><p className="muted" style={{ margin: 0, maxWidth: "70ch" }}>{children}</p></Panel>;

const THEMES = [
  { id: "forge", label: "Forge Red (default)", bg: "#101014", surface: "#19191F", accent: "#E51E35", hot: "#FF6875" },
  { id: "blue", label: "Electric Blue", bg: "#081525", surface: "#101D30", accent: "#008FFF", hot: "#65D7FF" },
  { id: "green", label: "Emerald Green", bg: "#091B15", surface: "#14251E", accent: "#00BD68", hot: "#73FFAC" },
  { id: "black", label: "True Black", bg: "#000000", surface: "#0A0A0B", accent: "#E51E35", hot: "#FF6875" },
];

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
            options={[{ value: "overview", label: "Overview" }, { value: "library", label: "Game Library" }]} />
        </Row>
      </Panel>),
    appearance: (
      <Panel title="Appearance">
        <div className="list">
          <Row title="Theme" hint="Pick a colour scheme. Changes apply straight away.">
            <div className="theme-picks" role="group" aria-label="Theme">
              {THEMES.map((th) => {
                const on = (settings.theme === "charcoal" ? "forge" : settings.theme) === th.id;
                return (
                  <button key={th.id} type="button" className={`theme-pick ${on ? "on" : ""}`} aria-pressed={on} onClick={() => setSetting("theme", th.id)}>
                    <span className="theme-sw" style={{ background: th.bg }}><i style={{ background: th.surface }} /><i style={{ background: th.accent }} /><i style={{ background: th.hot }} /></span>
                    <strong>{th.label}</strong>
                  </button>
                );
              })}
            </div>
          </Row>
          <Row title="Density" hint="Compact fits more on screen.">
            <Segmented label="Density" value={settings.density as "comfortable" | "compact"} onChange={(v) => setSetting("density", v)}
              options={[{ value: "comfortable", label: "Comfortable" }, { value: "compact", label: "Compact" }]} />
          </Row>
          <Row title="Reduce motion" hint="Turns off the line animation under page titles and other transitions.">
            <Switch label="Reduce motion" checked={settings.reduce_motion === "true"} onChange={(v) => setSetting("reduce_motion", String(v))} />
          </Row>
        </div>
      </Panel>),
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
    downloads: <Note title="Downloads">The Downloads page is a foundation in this version and has no settings yet.</Note>,
    mods: (
      <Panel title="Mods & Installation">
        <p className="muted" style={{ margin: "0 0 12px", maxWidth: "70ch" }}>The installer always shows a preview and asks you to confirm before it changes anything, and it makes a safety backup before replacing a file. These protections are always on and are not optional.</p>
        <Button small onClick={() => nav("/installer")}>Open Mod Installer</Button>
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
          <Row title="Manage backups" hint="Create, verify and restore backups."><Button small onClick={() => nav("/backups")}>Open Backups</Button></Row>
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
    notifications: <Note title="Notifications">ModForge has no notifications in this version, so there is nothing to configure. Results of actions appear as messages on screen.</Note>,
    privacy: (
      <Panel title="Privacy & Security">
        <div className="list">
          <Row title="Telemetry" hint="ModForge does not collect or send usage data."><Pill tone="ok">None</Pill></Row>
          <Row title="Network use" hint="Update checks (GitHub), game artwork (Steam and, if you add a key, SteamGridDB) only. Nothing else."><span /></Row>
          <Row title="Your files" hint="Game and save files are only changed after a preview you confirm, with a safety backup first."><span /></Row>
        </div>
      </Panel>),
    updates: <Updates version={info.version} />,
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
          <Row title="Version"><span>Alpha {info.version}</span></Row>
          <Row title="System"><span className="muted">{info.os}, {info.arch}</span></Row>
          <Row title="Database file"><span className="mono muted">{info.dbPath}</span></Row>
        </div>
      </Panel>),
  };

  const current = SECTIONS.some((x) => x.id === sec) ? sec : "general";

  return (
    <div className="page" style={{ maxWidth: 1000 }}>
      {<PageHead title={SECTIONS.find((x) => x.id === current)?.label ?? "Settings"} lede="Preferences are saved on this PC and applied immediately." />}
      {content[current]}
    </div>
  );
}
