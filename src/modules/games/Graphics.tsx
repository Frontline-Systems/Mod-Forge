import { useState } from "react";
import { manage, type GraphicsPlan, type SettingView } from "../../lib/api";
import { when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { Button, Dialog, Empty, ErrorBanner, Panel, Pill } from "../../components/ui";
import { msg } from "../studio/shared";

function show(s: SettingView): string {
  if (s.value === null) return "—";
  if (s.kind === "bool") return s.value === "true" ? "On" : s.value === "false" ? "Off" : s.value;
  const i = s.choices.findIndex((c) => String(c) === s.value);
  return i >= 0 && s.labels[i] ? `${s.labels[i]} (${s.value})` : s.value;
}

export type Draft = Record<string, string>;

export function Graphics({ installationId, draft, setDraft }: { installationId: number; draft: Draft; setDraft: (d: Draft) => void }) {
  const { notify } = useApp();
  const { data, error, reload } = useLoad(() => manage.graphics(installationId));
  const hist = useLoad(() => manage.graphicsHistory(installationId));
  const [plan, setPlan] = useState<GraphicsPlan | null>(null);
  const [ack, setAck] = useState(false);
  const [busy, setBusy] = useState(false);
  const [restoreId, setRestoreId] = useState<string | null>(null);

  if (error) return <ErrorBanner message={error} />;
  if (!data) return <div className="muted">Reading settings…</div>;
  if (!data.supported) return <Panel title="Graphics Settings" aside={<Pill>Research required</Pill>}><Empty title="Not available for this game">{data.summary}</Empty></Panel>;

  const pending = Object.keys(draft).length;
  const set = (s: SettingView, v: string) => {
    const d = { ...draft };
    if (v === (s.value ?? "")) delete d[s.id]; else d[s.id] = v;
    setDraft(d);
  };
  async function preview() {
    try { setAck(false); setPlan(await manage.graphicsPlan(installationId, Object.entries(draft))); } catch (e) { notify("error", msg(e)); }
  }
  async function apply() {
    if (!plan) return;
    setBusy(true);
    try { notify("ok", await manage.graphicsApply(plan.planId)); setDraft({}); setPlan(null); await reload(); await hist.reload(); }
    catch (e) { notify("error", msg(e)); setPlan(null); await reload(); } finally { setBusy(false); }
  }
  async function restore() {
    if (!restoreId) return;
    setBusy(true);
    try { notify("ok", await manage.graphicsRestore(installationId, restoreId)); setDraft({}); await reload(); await hist.reload(); }
    catch (e) { notify("error", msg(e)); } finally { setBusy(false); setRestoreId(null); }
  }

  return (
    <div className="stack">
      <Panel title="Graphics Settings" aside={<Pill tone={data.status === "read-only" ? undefined : "warn"}>{data.status === "read-only" ? "Read-only" : "Experimental"}</Pill>}>
        <p className="muted" style={{ margin: "0 0 12px", maxWidth: "74ch" }}>{data.summary}</p>
        {data.file ? <div className="faint small">Settings file: <span className="mono">{data.file}</span></div>
          : <div className="banner warn"><div>{data.error}</div><div className="faint small" style={{ marginTop: 6 }}>Looked in: {data.searched.join(", ") || "Documents folder not available"}</div></div>}
        {data.error && data.file && <div style={{ marginTop: 10 }}><ErrorBanner message={data.error} /></div>}
        {data.settings.length > 0 && (
          <table className="files" style={{ marginTop: 14 }}>
            <thead><tr><th style={{ textAlign: "left" }}>Setting</th><th style={{ textAlign: "left" }}>Current value</th><th style={{ textAlign: "left" }}>New value</th><th style={{ textAlign: "left" }}>Status</th></tr></thead>
            <tbody>{data.settings.map((s) => (
              <tr key={s.id}>
                <td style={{ textAlign: "left" }}>{s.label}<div className="faint small">{s.note}</div></td>
                <td style={{ textAlign: "left" }} className="mono">{show(s)}</td>
                <td style={{ textAlign: "left" }}>
                  {!s.editable ? <span className="faint">{s.presence === "not-in-file" ? "Not in this file" : "Read-only"}</span>
                    : s.kind === "bool" ? <select className="select" aria-label={s.label} value={draft[s.id] ?? s.value ?? ""} onChange={(e) => set(s, e.target.value)} style={{ maxWidth: 140 }}><option value="true">On</option><option value="false">Off</option></select>
                    : s.kind === "choice" ? <select className="select" aria-label={s.label} value={draft[s.id] ?? s.value ?? ""} onChange={(e) => set(s, e.target.value)} style={{ maxWidth: 160 }}>{s.choices.map((c, i) => <option key={c} value={String(c)}>{s.labels[i] ?? c}</option>)}</select>
                    : <input className="input" aria-label={s.label} inputMode="decimal" value={draft[s.id] ?? s.value ?? ""} onChange={(e) => set(s, e.target.value)} style={{ maxWidth: 110 }} />}
                </td>
                <td style={{ textAlign: "left" }}>{s.presence === "not-in-file" ? <Pill>Unavailable</Pill> : !s.editable ? <Pill>Read-only</Pill> : draft[s.id] !== undefined ? <Pill tone="warn">Pending</Pill> : <Pill tone="ok">Editable</Pill>}</td>
              </tr>))}</tbody>
          </table>)}
        <div className="row" style={{ marginTop: 14, flexWrap: "wrap" }}>
          <Button variant="primary" disabled={pending === 0} onClick={preview}>Apply Settings{pending ? ` (${pending})` : ""}</Button>
          <Button variant="quiet" disabled={pending === 0} onClick={() => setDraft({})}>Discard Changes</Button>
          <Button variant="quiet" disabled title="The game's default values are not known to ModForge, so it cannot restore them. Use Restore previous below, or the game's own reset.">Restore Defaults: unavailable</Button>
        </div>
      </Panel>
      <Panel title="Restore previous settings">
        {data.restorable.length === 0 ? <div className="muted">No applied changes to undo yet. Every apply saves the previous file first.</div> : (
          <div className="list">{data.restorable.map((c) => (
            <div className="list-row row-between" key={c.id}><div><div>Applied {when(c.at)}</div><div className="faint small">{(JSON.parse(c.changes) as { label: string; from: string; to: string }[]).map((x) => `${x.label}: ${x.from} → ${x.to}`).join("; ")}</div></div>
              <Button small onClick={() => setRestoreId(c.id)}>Restore</Button></div>))}</div>)}
      </Panel>
      {plan && (
        <Dialog title="Apply settings" onClose={busy ? () => undefined : () => setPlan(null)} actions={<><Button variant="quiet" disabled={busy} onClick={() => setPlan(null)}>Cancel</Button><Button variant="primary" disabled={!ack || busy} onClick={apply}>{busy ? "Applying…" : "Apply"}</Button></>}>
          <div className="stack" style={{ gap: 12 }}>
            <table className="files"><tbody>{plan.changes.map((c) => <tr key={c.id}><td style={{ textAlign: "left" }}>{c.label}</td><td className="mono">{c.from} → {c.to}</td></tr>)}</tbody></table>
            <div className="banner warn">The current settings file is saved in a verified backup first. If writing or checking fails, the original is put back. Close the game before applying: it may rewrite this file.</div>
            <label className="row" style={{ cursor: "pointer" }}><input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} /><span>I have reviewed this and want to apply it.</span></label>
          </div>
        </Dialog>)}
      {restoreId && (
        <Dialog title="Restore previous settings" onClose={() => setRestoreId(null)} actions={<><Button variant="quiet" onClick={() => setRestoreId(null)}>Cancel</Button><Button variant="primary" disabled={busy} onClick={restore}>Restore</Button></>}>
          <div className="muted">The settings file goes back to how it was before that change. The file as it is now is saved in a safety backup first.</div>
        </Dialog>)}
    </div>
  );
}
