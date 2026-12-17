import { cloud, saves as api, type CloudStatus } from "../../lib/api";
import { plural, when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { Button, Empty, ErrorBanner, Panel, Pill } from "../../components/ui";
import { SupportPill, useStudio } from "./shared";

export function CloudCard({ s }: { s: CloudStatus | null }) {
  if (!s) return <p className="muted">Checking…</p>;
  const tone = s.state === "operational" ? "ok" : s.state === "degraded" || s.state === "maintenance" ? "warn" : "plain";
  const label: Record<string, string> = {
    operational: "Operational", degraded: "Degraded", offline: "Offline", maintenance: "Maintenance",
    not_configured: "Not configured", capability_unavailable: "Capability unavailable",
  };
  return (
    <div className="stack">
      <div className="row"><Pill tone={tone}>{label[s.state] ?? s.state}</Pill>{s.checkedAt && <span className="faint small">checked {when(s.checkedAt)}</span>}</div>
      {s.message && <p className="muted small">{s.message}</p>}
      {s.status?.capabilities && (
        <div className="caps">{Object.entries(s.status.capabilities).map(([k, v]) => <Pill key={k} tone={v === "operational" ? "ok" : "plain"}>{k}: {label[v] ?? v}</Pill>)}</div>
      )}
    </div>
  );
}

export function Overview() {
  const { go } = useStudio();
  const { data, error } = useLoad(api.overview);
  const { data: cs } = useLoad(cloud.status);
  if (error) return <ErrorBanner message={error} />;
  if (!data) return <p className="muted">Loading…</p>;
  const st = data.stats;
  const none = st.total === 0;
  return (
    <div className="stack">
      {none && (
        <Empty title="No saves tracked yet">
          Scan this PC for GTA V and Red Dead Redemption 2 saves, or import a save file yourself.
          <div className="row" style={{ marginTop: 12 }}>
            <Button variant="primary" onClick={() => go("pc")}>Open PC Save Manager</Button>
            <Button onClick={() => go("ps5")}>Open PS5 Save Manager</Button>
          </div>
        </Empty>
      )}
      <div className="split">
        <Panel title="Your saves">
          <dl className="kv">
            <dt>Tracked</dt><dd>{st.total}</dd>
            <dt>PC</dt><dd>{st.pc}</dd>
            <dt>PS5 (imported files)</dt><dd>{st.ps5}</dd>
            <dt>No longer on disk</dt><dd>{st.missing}</dd>
            <dt>With a verified backup</dt><dd>{st.withBackup}</dd>
            <dt>Backups made</dt><dd>{st.backups}</dd>
            <dt>Latest backup</dt><dd>{st.latestBackupAt ? when(st.latestBackupAt) : "None yet"}</dd>
            <dt>Imports / exports</dt><dd>{st.imports} / {st.exports}</dd>
          </dl>
        </Panel>
        <Panel title="ModForge Save Cloud" aside={<Button small variant="quiet" onClick={() => go("settings")}>Settings</Button>}>
          <CloudCard s={cs} />
          <p className="faint small" style={{ marginTop: 10 }}>
            {data.cloudJobs === null ? "No cloud jobs: no cloud processing is available in this build." : plural(data.cloudJobs, "cloud job")}
          </p>
        </Panel>
      </div>
      <Panel title="What each game supports today">
        <table className="fx">
          <thead><tr><th>Game</th><th>Platform</th><th>Capability</th><th>Status</th></tr></thead>
          <tbody>
            {data.games.flatMap((g) => g.features.map((f, i) => (
              <tr key={g.gameId + f.label}><td>{i === 0 ? g.name : ""}</td><td>{i === 0 ? g.platform.toUpperCase() : ""}</td><td>{f.label}</td><td><SupportPill s={f.support} /></td></tr>
            )))}
          </tbody>
        </table>
      </Panel>
      <div className="split">
        <Panel title="Recent activity">
          {data.recentActivity.length === 0 ? <p className="muted">Nothing yet.</p> : (
            <ul className="list">{data.recentActivity.map((e) => <li key={e.id} className="list-row"><span>{e.detail}</span><span className="faint small">{when(e.at)}</span></li>)}</ul>
          )}
        </Panel>
        <Panel title="Recent imports and exports">
          {data.recentImports.length + data.recentExports.length === 0 ? <p className="muted">Nothing yet.</p> : (
            <ul className="list">{[...data.recentImports, ...data.recentExports].sort((a, b) => b.at.localeCompare(a.at)).map((e) => (
              <li key={e.id} className="list-row"><span>{e.kind}: {e.detail}</span><span className="faint small">{when(e.at)}</span></li>
            ))}</ul>
          )}
        </Panel>
      </div>
    </div>
  );
}
