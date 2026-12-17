import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { api, type GameEntry, type Overview as OverviewData } from "../../lib/api";
import { plural, when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { Button, Empty, ErrorBanner, Panel, Pill } from "../../components/ui";


const planned = [
  "Save Studio V2", "Smart Mod Installer", "Repair Centre",
  "FiveM Owner Centre", "FiveM Client Centre", "Audio Studio", "ModForge Marketplace",
];

function gameStatus(g: GameEntry) {
  if (g.installations.length === 0) return <Pill>Not recorded</Pill>;
  return g.installations.some((i) => i.validated) ? <Pill tone="ok">Found</Pill> : <Pill tone="warn">Needs attention</Pill>;
}

export function Overview() {
  const nav = useNavigate();
  const { notify } = useApp();
  const { data, error, reload } = useLoad<[OverviewData, GameEntry[]]>(() => Promise.all([api.overview(), api.listGames()]));
  const [scanning, setScanning] = useState(false);

  async function scan() {
    setScanning(true);
    try {
      const r = await api.scanGames();
      notify("ok", r.found === 0 ? "Scan finished. No supported games were found automatically." : `Scan finished. ${plural(r.found, "installation")} found, ${r.new} new.`);
      await reload();
    } catch (e) {
      notify("error", e instanceof Error ? e.message : String(e));
    } finally {
      setScanning(false);
    }
  }

  if (error) return <div className="page"><ErrorBanner message={error} /></div>;
  if (!data) return <div className="page" />;
  const [ov, games] = data;
  const s = ov.stats;

  const summary =
    s.installations === 0
      ? "No game folders are recorded yet. Scan this PC, or point ModForge at a folder yourself."
      : `${s.gamesWithInstallation} of ${ov.supportedGames} supported games have a folder recorded.`;

  return (
    <div className="page">
      <div className="hero">
        <h1>Build. Mod. Play.</h1>
        <p>{summary}</p>
        <div className="row">
          <Button variant="primary" onClick={scan} disabled={scanning}>{scanning ? "Scanning…" : "Scan for games"}</Button>
          <Button onClick={() => nav("/backups")}>Create a backup</Button>
        </div>
      </div>

      <div className="stack">
        <div className="grid-2">
          <Panel title="Game library" aside={<Button variant="quiet" small onClick={() => nav("/library")}>Open library</Button>}>
            <div className="list">
              {games.map((g) => {
                const first = g.installations[0];
                return (
                  <div className="list-row row-between" key={g.id}>
                    <div style={{ minWidth: 0 }}>
                      <div style={{ fontWeight: 600 }}>{g.name}</div>
                      <div className="mono faint">{first ? first.path : "No folder recorded"}</div>
                    </div>
                    {gameStatus(g)}
                  </div>
                );
              })}
            </div>
          </Panel>

          <Panel title="Backups">
            {s.backups === 0 ? (
              <Empty title="No backups yet">
                Copy saves or config files somewhere safe before you change them.
                <div style={{ marginTop: 12 }}><Button onClick={() => nav("/backups")}>Create a backup</Button></div>
              </Empty>
            ) : (
              <div className="stack" style={{ gap: 10 }}>
                <div>
                  <div className="faint small">Latest backup</div>
                  <div style={{ fontWeight: 600 }}>{when(s.lastBackupAt)}</div>
                </div>
                <div className="row">
                  {s.lastBackupVerified ? <Pill tone="ok">Verified</Pill> : <Pill tone="bad">Needs checking</Pill>}
                  <span className="muted">{plural(s.backups, "backup")} stored</span>
                </div>
                <div><Button small onClick={() => nav("/backups")}>Manage backups</Button></div>
              </div>
            )}
            <div className="faint small" style={{ marginTop: 14 }}>Stored in</div>
            <div className="mono muted">{ov.backupRoot}</div>
          </Panel>
        </div>

        <div className="grid-2">
          <Panel title="Recent activity">
            {ov.recentActivity.length === 0 ? (
              <Empty title="Nothing yet">Events such as scans, backups and restores will appear here.</Empty>
            ) : (
              <div className="list">
                {ov.recentActivity.map((a) => (
                  <div className="list-row row-between" key={a.id}>
                    <div className="row" style={{ minWidth: 0 }}>
                      {a.level !== "info" && <Pill tone={a.level === "error" ? "bad" : "warn"}>{a.level === "error" ? "Error" : "Warning"}</Pill>}
                      <span>{a.message}</span>
                    </div>
                    <span className="faint small" style={{ whiteSpace: "nowrap" }}>{when(a.ts)}</span>
                  </div>
                ))}
              </div>
            )}
          </Panel>

          <Panel title="Shortcuts">
            <div className="stack" style={{ gap: 6, alignItems: "flex-start" }}>
              <Button variant="quiet" onClick={() => nav("/studio")}>Open Game File Studio</Button>
              <Button variant="quiet" onClick={() => nav("/library")}>Locate a game folder</Button>
              <Button variant="quiet" onClick={() => nav("/backups")}>Restore from a backup</Button>
              <Button variant="quiet" onClick={() => void api.openLocation("logs").catch((e) => notify("error", String(e.message ?? e)))}>Open log folder</Button>
              <Button variant="quiet" onClick={() => nav("/settings")}>Settings</Button>
            </div>
          </Panel>
        </div>

        <Panel title="Not available yet">
          <p className="muted" style={{ margin: "0 0 12px" }}>
            These modules are planned for later phases. They are not part of this version and nothing here is simulated.
          </p>
          <div className="chips">{planned.map((p) => <span className="chip" key={p}>{p}</span>)}</div>
        </Panel>

        <div className="faint small">ModForge Alpha {ov.version}</div>
      </div>
    </div>
  );
}
