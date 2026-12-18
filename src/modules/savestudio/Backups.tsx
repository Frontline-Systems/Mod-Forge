import { useEffect, useState } from "react";
import { api, onProgress, saves as sapi, type BackupPlan, type BackupRecord, type Progress, type RestorePlan, type SaveRecord, type VerifyReport } from "../../lib/api";
import { bytes, plural, when } from "../../lib/format";
import { useApp } from "../../app/AppContext";
import { Button, Dialog, Empty, Pill, Progress as Bar } from "../../components/ui";
import { gameTitle, msg, useStudio } from "./ctx";

/** Preview, then create and verify, a backup of one save through the shared engine. */
export function BackupDialog({ save, onClose }: { save: SaveRecord; onClose: () => void }) {
  const { reload } = useStudio();
  const { notify } = useApp();
  const [plan, setPlan] = useState<BackupPlan | null>(null);
  const [busy, setBusy] = useState(false);
  const [prog, setProg] = useState<Progress | null>(null);
  useEffect(() => { sapi.backupPlan(save.id).then(setPlan).catch((e) => { notify("error", msg(e)); onClose(); }); /* eslint-disable-next-line */ }, [save.id]);
  useEffect(() => { const un = onProgress(setProg); return () => { void un.then((f) => f()); }; }, []);
  async function run() {
    if (!plan) return;
    setBusy(true);
    try { const r = await sapi.backupExecute(plan.id, save.id); notify("ok", r.verified ? "Backup created and verified." : "Backup created."); await reload(); onClose(); }
    catch (e) { notify("error", msg(e)); } finally { setBusy(false); }
  }
  return (
    <Dialog title={`Back up ${save.name}`} onClose={busy ? () => undefined : onClose}
      actions={<><Button disabled={busy} onClick={onClose}>Cancel</Button><Button variant="primary" disabled={!plan || busy} onClick={run}>{busy ? "Backing up…" : "Back up and verify"}</Button></>}>
      {!plan ? <p className="muted">Preparing…</p> : (
        <div className="stack">
          <p>{plural(plan.fileCount, "file")}, {bytes(plan.totalBytes)} → <span className="mono small">{plan.destDir}</span></p>
          {plan.warnings.map((w) => <p key={w} className="muted small">{w}</p>)}
          <p className="faint small">Each backup goes into its own new folder, so an earlier backup is never overwritten.</p>
          {busy && prog && <Bar done={prog.doneBytes} total={prog.totalBytes} />}
        </div>
      )}
    </Dialog>
  );
}

export function BackupManager() {
  const { saves, backups, reload, selected } = useStudio();
  const { notify, info } = useApp();
  const [backing, setBacking] = useState<SaveRecord | null>(null);
  const [pick, setPick] = useState<string>(selected ?? "");
  const [report, setReport] = useState<Record<string, VerifyReport | "running">>({});
  const mine = backups.filter((b) => saves.some((s) => s.id === b.saveId));
  const total = mine.reduce((a, b) => a + b.backup.totalBytes, 0);
  const rec = saves.find((s) => s.id === pick);
  const nameOf = (id: string) => saves.find((s) => s.id === id)?.name ?? "(removed save)";

  async function verify(b: BackupRecord) {
    setReport((r) => ({ ...r, [b.id]: "running" }));
    try { const v = await api.backupVerify(b.id); setReport((r) => ({ ...r, [b.id]: v })); await reload(); } catch (e) { notify("error", msg(e)); setReport((r) => { const c = { ...r }; delete c[b.id]; return c; }); }
  }
  return (
    <div className="ss-page">
      <div className="ss-head"><h2>Backup Manager</h2></div>
      <div className="ss-stats">
        <div><b>{mine.filter((b) => b.backup.kind === "backup").length}</b><span>Backups</span></div>
        <div><b>{bytes(total)}</b><span>Storage used</span></div>
        <div><b>{mine.filter((b) => b.backup.verified).length}</b><span>Verified</span></div>
      </div>
      <div className="ss-box">
        <h3 className="ss-h">Create a backup</h3>
        <div className="row" style={{ flexWrap: "wrap" }}>
          <select className="select" aria-label="Save to back up" value={pick} onChange={(e) => setPick(e.target.value)} style={{ minWidth: 280 }}>
            <option value="">Choose a save…</option>{saves.filter((s) => !s.missing).map((s) => <option key={s.id} value={s.id}>{s.name} — {gameTitle(s.gameId)}</option>)}</select>
          <Button variant="primary" disabled={!rec} onClick={() => rec && setBacking(rec)}>Back up…</Button>
        </div>
        <p className="faint small" style={{ marginTop: 8 }}>Backups are named after the save and the time they were made, and are verified against the original. Stored in: <span className="mono">{info?.backupRoot ?? "…"}</span>. Change the location in the main Settings page.</p>
      </div>
      <h3 className="ss-h">Backup history</h3>
      {mine.length === 0 ? <Empty title="No backups yet">Create one above. Editing and restoring also make their own safety backups.</Empty> : (
        <div className="ss-table">{[...mine].sort((a, b) => b.backup.createdAt.localeCompare(a.backup.createdAt)).map(({ saveId, backup: b }) => {
          const v = report[b.id];
          return (
            <div key={b.id} className="ss-row">
              <div className="ss-row-main"><b>{b.label}</b><small>{nameOf(saveId)} · {when(b.createdAt)} · {bytes(b.totalBytes)}{b.kind === "safety" ? " · safety backup" : ""}</small>
                {v && v !== "running" && <small style={{ color: v.problems.length ? "var(--ember-hot)" : "var(--ok)" }}>{v.problems.length ? v.problems.join("; ") : `Checked ${plural(v.checked, "file")}: all match.`}</small>}</div>
              <div className="ss-row-pills"><Pill tone={b.verified ? "ok" : "warn"}>{b.verified ? "Verified" : "Unverified"}</Pill></div>
              <div className="ss-acts"><Button small disabled={v === "running"} onClick={() => verify(b)}>{v === "running" ? "Checking…" : "Verify now"}</Button></div>
            </div>);
        })}</div>
      )}
      <p className="faint small" style={{ marginTop: 10 }}>Retention limits and exporting backup packages are not available yet. Backups are kept until you delete them.</p>
      {backing && <BackupDialog save={backing} onClose={() => setBacking(null)} />}
    </div>
  );
}

export function RestoreCentre() {
  const { saves, backups, reload, selected, select } = useStudio();
  const { notify } = useApp();
  const [plan, setPlan] = useState<RestorePlan | null>(null);
  const [busy, setBusy] = useState(false);
  const [history, setHistory] = useState<{ id: number; detail: string; at: string }[]>([]);
  const rec = saves.find((s) => s.id === selected);
  const list = backups.filter((b) => b.saveId === selected).map((b) => b.backup).sort((a, b) => b.createdAt.localeCompare(a.createdAt));
  const missing = saves.filter((s) => s.missing);
  useEffect(() => { sapi.history().then((h) => setHistory(h.filter((e) => e.kind === "restore").slice(0, 8))).catch(() => {}); }, [busy]);

  async function preview(b: BackupRecord) { try { setPlan(await api.restorePlan(b.id, null)); } catch (e) { notify("error", msg(e)); } }
  async function run() {
    if (!plan || !selected) return;
    setBusy(true);
    try { const r = await sapi.restoreExecute(plan.id, selected); notify("ok", r.safetyBackup ? "Restored. The file it replaced was saved first." : "Restored."); setPlan(null); await reload(); }
    catch (e) { notify("error", msg(e)); } finally { setBusy(false); }
  }
  return (
    <div className="ss-page">
      <div className="ss-head"><h2>Restore Centre</h2></div>
      <div className="banner warn">Restoring writes a file on this PC. A verified safety backup of the current save is made first, so the restore can be undone.</div>
      {missing.length > 0 && <div className="banner">{plural(missing.length, "save")} no longer on disk: {missing.map((s) => s.name).join(", ")}. Pick one below to recover it from a backup.</div>}
      <div className="ss-box">
        <h3 className="ss-h">Choose a save</h3>
        <select className="select" aria-label="Save to restore" value={selected ?? ""} onChange={(e) => select(e.target.value || null)} style={{ minWidth: 320 }}>
          <option value="">Choose a save…</option>{saves.map((s) => <option key={s.id} value={s.id}>{s.name} — {gameTitle(s.gameId)}{s.missing ? " (missing)" : ""}</option>)}</select>
        {selected && (list.length === 0 ? <p className="muted" style={{ marginTop: 10 }}>No backups of this save.</p> : (
          <div className="ss-table" style={{ marginTop: 12 }}>{list.map((b) => (
            <div key={b.id} className="ss-row"><div className="ss-row-main"><b>{when(b.createdAt)}</b><small>{bytes(b.totalBytes)}</small></div>
              <div className="ss-row-pills"><Pill tone={b.verified ? "ok" : "warn"}>{b.verified ? "Verified" : "Unverified"}</Pill></div>
              <div className="ss-acts"><Button small onClick={() => preview(b)}>Preview restore</Button></div></div>))}</div>
        ))}
      </div>
      <h3 className="ss-h">Recovery history</h3>
      {history.length === 0 ? <p className="muted small">No restores yet.</p> : <ul className="ss-list plain">{history.map((h) => <li key={h.id}><span>{h.detail}</span><small>{when(h.at)}</small></li>)}</ul>}
      {plan && (
        <Dialog title="Confirm restore" onClose={() => setPlan(null)} actions={<><Button onClick={() => setPlan(null)}>Cancel</Button><Button variant="primary" disabled={busy} onClick={run}>{busy ? "Restoring…" : "Restore"}</Button></>}>
          <p>{plan.overwriteCount} file(s) will be replaced, {plan.createCount} created, {plan.identicalCount} already identical{rec ? ` (${rec.name})` : ""}.</p>
          <ul className="list">{plan.items.map((i) => <li key={i.target} className="list-row small"><span className="mono">{i.target}</span><span>{i.action}</span></li>)}</ul>
          <p className="muted small">A verified safety backup of whatever is replaced is taken first.</p>
        </Dialog>
      )}
    </div>
  );
}
