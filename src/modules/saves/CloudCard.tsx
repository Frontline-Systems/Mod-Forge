import { type CloudStatus } from "../../lib/api";
import { when } from "../../lib/format";
import { Pill } from "../../components/ui";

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
