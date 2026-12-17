import { useEffect, useState } from "react";
import { api, onProgress, saves as sapi, type BackupPlan, type BackupRecord, type RestorePlan, type Progress } from "../../lib/api";
import { bytes, plural, when } from "../../lib/format";
import { useApp } from "../../app/AppContext";
import { Button, Dialog, Panel, Pill, Progress as Bar } from "../../components/ui";
import { SavePicker, msg, useStudio } from "./shared";

function useSaveBackups(id: string | null) {
  const [list, setList] = useState<BackupRecord[]>([]);
  const load = async () => { setList(id ? await sapi.backups(id) : []); };
  useEffect(() => { load().catch(() => setList([])); /* eslint-disable-next-line */ }, [id]);
  return { list, load };
}

export function BackupManager() {
  const { selected, select, reload } = useStudio();
  const { notify } = useApp();
  const { list, load } = useSaveBackups(selected);
  const [plan, setPlan] = useState<BackupPlan | null>(null);
  const [busy, setBusy] = useState(false);
  const [prog, setProg] = useState<Progress | null>(null);
  useEffect(() => { const un = onProgress(setProg); return () => { void un.then((f) => f()); }; }, []);
  useEffect(() => setPlan(null), [selected]);

  async function preview() { if (!selected) return; try { setPlan(await sapi.backupPlan(selected)); } catch (e) { notify("error", msg(e)); } }
  async function run() {
    if (!plan || !selected) return;
    setBusy(true);
    try {
      const r = await sapi.backupExecute(plan.id, selected);
      notify("ok", r.verified ? "Backup created and verified." : "Backup created.");
      setPlan(null); await load(); await reload();
    } catch (e) { notify("error", msg(e)); } finally { setBusy(false); setProg(null); }
  }
  return (
    <div className="stack">
      <Panel title="Back up a save"><SavePicker value={selected} onChange={select} />
        <div className="row" style={{ marginTop: 12 }}><Button disabled={!selected || busy} onClick={preview}>Preview backup</Button></div>
        {plan && (
          <div className="stack" style={{ marginTop: 12 }}>
            <p>{plural(plan.fileCount, "file")}, {bytes(plan.totalBytes)} → <span className="mono small">{plan.destDir}</span></p>
            {plan.warnings.map((w) => <p key={w} className="muted small">{w}</p>)}
            {busy && prog && <Bar done={prog.doneBytes} total={prog.totalBytes} />}
            <div className="row"><Button variant="primary" disabled={busy} onClick={run}>Back up and verify</Button></div>
          </div>
        )}
      </Panel>
      <Panel title="Backups of this save">
        {!selected ? <p className="muted">Choose a save.</p> : list.length === 0 ? <p className="muted">No backups yet.</p> : (
          <ul className="list">{list.map((b) => (
            <li key={b.id} className="list-row"><span>{b.label} <span className="faint small">{when(b.createdAt)} · {bytes(b.totalBytes)}</span></span>
              <Pill tone={b.verified ? "ok" : "warn"}>{b.verified ? "Verified" : "Unverified"}</Pill></li>
          ))}</ul>
        )}
      </Panel>
    </div>
  );
}

export function RestoreCentre() {
  const { selected, select, reload, saves } = useStudio();
  const { notify } = useApp();
  const { list } = useSaveBackups(selected);
  const [plan, setPlan] = useState<RestorePlan | null>(null);
  const [busy, setBusy] = useState(false);
  const rec = saves.find((s) => s.id === selected);

  async function preview(b: BackupRecord) { try { setPlan(await api.restorePlan(b.id, null)); } catch (e) { notify("error", msg(e)); } }
  async function run() {
    if (!plan || !selected) return;
    setBusy(true);
    try {
      const r = await sapi.restoreExecute(plan.id, selected);
      notify("ok", r.safetyBackup ? "Restored. The file it replaced was saved first." : "Restored.");
      setPlan(null); await reload();
    } catch (e) { notify("error", msg(e)); } finally { setBusy(false); }
  }
  return (
    <div className="stack">
      <div className="banner warn">Restoring writes a file on this PC. For PS5 saves, ModForge only restores its own file copy. <strong>It does not write anything to a console.</strong></div>
      <Panel title="Restore from a backup"><SavePicker value={selected} onChange={select} />
        {selected && (list.length === 0 ? <p className="muted" style={{ marginTop: 10 }}>No backups for this save.</p> : (
          <ul className="list" style={{ marginTop: 10 }}>{list.map((b) => (
            <li key={b.id} className="list-row"><span>{when(b.createdAt)} <span className="faint small">{bytes(b.totalBytes)}</span></span><Button small onClick={() => preview(b)}>Preview restore</Button></li>
          ))}</ul>
        ))}
      </Panel>
      {plan && (
        <Dialog title="Confirm restore" onClose={() => setPlan(null)}
          actions={<><Button onClick={() => setPlan(null)}>Cancel</Button><Button variant="primary" disabled={busy} onClick={run}>Restore</Button></>}>
          <p>{plan.overwriteCount} file(s) will be replaced, {plan.createCount} created, {plan.identicalCount} already identical{rec ? ` (${rec.name})` : ""}.</p>
          <ul className="list">{plan.items.map((i) => <li key={i.target} className="list-row small"><span className="mono">{i.target}</span><span>{i.action}</span></li>)}</ul>
          <p className="muted small">A verified safety backup of whatever is replaced is taken first.</p>
        </Dialog>
      )}
    </div>
  );
}
