import { useMemo, useState, type ReactNode } from "react";
import { useNavigate } from "react-router-dom";
import { api, pickFolder } from "../../lib/api";
import { bytes, when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { Updates } from "./Updates";
import { ArtworkSettings } from "./ArtworkSettings";
import { Icon, type IconName } from "../../components/Icon";
import { Ps5Settings } from "./Ps5Settings";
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

type Sec = { id: string; label: string; icon: IconName; words: string };
const SECTIONS: Sec[] = [
  { id: "general", label: "General", icon: "settings", words: "start page open launch" },
  { id: "appearance", label: "Appearance", icon: "palette", words: "theme density motion dark black" },
  { id: "games", label: "Games & Storage", icon: "folder", words: "artwork images steamgriddb cache data folder" },
  { id: "downloads", label: "Downloads", icon: "downloads", words: "downloads" },
  { id: "mods", label: "Mods & Installation", icon: "sliders", words: "mods installer install" },
  { id: "backups", label: "Backups & Recovery", icon: "clock", words: "backup restore location" },
  { id: "savestudio", label: "Save Studio", icon: "saves", words: "saves save studio cloud address" },
  { id: "ps5", label: "PS5 & Save Cloud", icon: "controller", words: "ps5 console save cloud playstation" },
  { id: "notifications", label: "Notifications", icon: "bell", words: "notifications alerts" },
  { id: "privacy", label: "Privacy & Security", icon: "lock", words: "privacy security telemetry network" },
  { id: "updates", label: "Updates", icon: "refresh", words: "updates version" },
  { id: "advanced", label: "Advanced", icon: "terminal", words: "logs diagnostics database" },
  { id: "about", label: "About ModForge", icon: "info", words: "about version system" },
];

const Note = ({ title, children }: { title: string; children: ReactNode }) => <Panel title={title}><p className="muted" style={{ margin: 0, maxWidth: "70ch" }}>{children}</p></Panel>;

export function Settings() {
  const { info, settings, setSetting, refreshInfo, notify } = useApp();
  const nav = useNavigate();
  const diag = useLoad(api.diagnostics);
  const d = diag.data;
  const [sec, setSec] = useState("general");
  const [q, setQ] = useState("");
  const shown = useMemo(() => SECTIONS.filter((x) => !q.trim() || `${x.label} ${x.words}`.toLowerCase().includes(q.trim().toLowerCase())), [q]);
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
          <Row title="Theme" hint="Both themes are dark. Black uses true black surfaces.">
            <Segmented label="Theme" value={settings.theme as "charcoal" | "black"} onChange={(v) => setSetting("theme", v)}
              options={[{ value: "charcoal", label: "Charcoal" }, { value: "black", label: "Black" }]} />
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
    savestudio: <Note title="Save Studio">PC saves are read-only until their formats are validated, and imports are always copies. The Save Cloud address is set under PS5 &amp; Save Cloud.</Note>,
    ps5: <Ps5Settings />,
    notifications: <Note title="Notifications">ModForge has no notifications in this version, so there is nothing to configure. Results of actions appear as messages on screen.</Note>,
    privacy: (
      <Panel title="Privacy & Security">
        <div className="list">
          <Row title="Telemetry" hint="ModForge does not collect or send usage data."><Pill tone="ok">None</Pill></Row>
          <Row title="Network use" hint="Update checks (GitHub), game artwork (Steam and, if you add a key, SteamGridDB), and the Save Cloud status only if you set an address. Nothing else."><span /></Row>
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

  const current = shown.some((x) => x.id === sec) ? sec : shown[0]?.id;

  return (
    <div className="page" style={{ maxWidth: 1240 }}>
      <PageHead title="Settings" lede="Preferences are saved on this PC and applied immediately." />
      <div className="set">
        <aside className="set-nav" aria-label="Settings categories">
          <div className="set-search"><Icon name="search" size={16} /><input aria-label="Search settings" placeholder="Search settings…" value={q} onChange={(e) => setQ(e.target.value)} /></div>
          {shown.map((x) => (
            <button key={x.id} className={`set-item ${current === x.id ? "on" : ""}`} aria-current={current === x.id} onClick={() => setSec(x.id)}><Icon name={x.icon} size={19} />{x.label}</button>
          ))}
          {shown.length === 0 && <div className="faint small" style={{ padding: 10 }}>No settings match.</div>}
        </aside>
        <div className="set-body">{current ? content[current] : null}</div>
      </div>
    </div>
  );
}
