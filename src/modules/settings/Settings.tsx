import type { ReactNode } from "react";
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

export function Settings() {
  const { info, settings, setSetting, refreshInfo, notify } = useApp();
  const diag = useLoad(api.diagnostics);
  const d = diag.data;
  const fail = (e: unknown) => notify("error", e instanceof Error ? e.message : String(e));

  async function changeBackupRoot() {
    try {
      const p = await pickFolder();
      if (p) { await setSetting("backup_root", p); await refreshInfo(); }
    } catch (e) { fail(e); }
  }
  async function resetBackupRoot() { await setSetting("backup_root", ""); await refreshInfo(); }
  const open = (k: "data" | "logs" | "backups") => void api.openLocation(k).catch(fail);

  return (
    <div className="page">
      <PageHead title="Settings" lede="Preferences are saved on this PC and applied immediately." />
      <div className="stack">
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
        </Panel>

        <Panel title="General">
          <Row title="Open on start" hint="The page ModForge shows when it launches.">
            <Segmented label="Start page" value={settings.start_page as "overview" | "library"} onChange={(v) => setSetting("start_page", v)}
              options={[{ value: "overview", label: "Overview" }, { value: "library", label: "Game Library" }]} />
          </Row>
        </Panel>

        <ArtworkSettings />

        <Panel title="Storage">
          <div className="list">
            <Row title="Backup location" hint="New backups are stored here. Existing backups stay where they were created.">
              <Button small onClick={changeBackupRoot}>Change</Button>
              <Button small variant="quiet" disabled={!settings.backup_root} onClick={resetBackupRoot}>Use default</Button>
              <Button small variant="quiet" onClick={() => open("backups")}>Open</Button>
            </Row>
            <div className="list-row mono">{info.backupRoot}</div>
            <Row title="Application data" hint="Database and logs.">
              <Button small variant="quiet" onClick={() => open("data")}>Open</Button>
            </Row>
            <div className="list-row mono">{info.dataDir}</div>
          </div>
        </Panel>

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
        </Panel>

        <Updates version={info.version} />

        <Panel title="About ModForge">
          <div className="list">
            <Row title="Version"><span>Alpha {info.version}</span></Row>
            <Row title="System"><span className="muted">{info.os}, {info.arch}</span></Row>
            <Row title="Database file"><span className="mono muted">{info.dbPath}</span></Row>
          </div>
        </Panel>
      </div>
    </div>
  );
}
