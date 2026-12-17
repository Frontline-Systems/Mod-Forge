import { useState } from "react";
import { api, onProgress, pickFolder, type BackupRecord, type Progress, type RestorePlan, type RestoreResult } from "../../lib/api";
import { bytes, plural } from "../../lib/format";
import { useApp } from "../../app/AppContext";
import { Button, Dialog, ErrorBanner, Pill, Progress as Bar, Segmented } from "../../components/ui";

const phaseText: Record<Progress["phase"], string> = {
  copy: "Copying files", verify: "Checking the backup", restore: "Restoring files", safety: "Saving a safety backup first",
};
const actionPill = { create: <Pill tone="ok">New</Pill>, overwrite: <Pill tone="warn">Replace</Pill>, identical: <Pill>Same</Pill> };

export function RestoreDialog({ record, onClose, onDone }: { record: BackupRecord; onClose: () => void; onDone: () => Promise<void> | void }) {
  const { notify } = useApp();
  const [mode, setMode] = useState<"original" | "alternate">("original");
  const [alt, setAlt] = useState<string | null>(null);
  const [plan, setPlan] = useState<RestorePlan | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [ack, setAck] = useState(false);
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [result, setResult] = useState<RestoreResult | null>(null);

  const reset = () => { setPlan(null); setErr(null); setAck(false); };
  const msg = (e: unknown) => (e instanceof Error ? e.message : String(e));

  async function chooseAlt() {
    try { const p = await pickFolder(); if (p) { setAlt(p); reset(); } } catch (e) { setErr(msg(e)); }
  }
  async function preview() {
    setBusy(true); reset();
    try { setPlan(await api.restorePlan(record.id, mode === "alternate" ? alt : null)); }
    catch (e) { setErr(msg(e)); } finally { setBusy(false); }
  }
  async function run() {
    if (!plan) return;
    setBusy(true); setErr(null);
    const un = await onProgress(setProgress);
    try {
      const r = await api.restoreExecute(plan.id, true);
      setResult(r); setPlan(null);
      notify("ok", `Restored ${plural(r.restored, "file")}.`);
      await onDone();
    } catch (e) { setErr(msg(e)); setPlan(null); }
    finally { un(); setBusy(false); setProgress(null); }
  }

  const todo = plan ? plan.createCount + plan.overwriteCount : 0;
  const shown = plan ? [...plan.items].sort((a, b) => Number(a.action === "identical") - Number(b.action === "identical")).slice(0, 100) : [];

  return (
    <Dialog
      title={`Restore "${record.label}"`}
      onClose={busy ? () => undefined : onClose}
      actions={
        <>
          <Button variant="quiet" disabled={busy} onClick={onClose}>{result ? "Close" : "Cancel"}</Button>
          {!result && !plan && <Button variant="primary" disabled={busy || (mode === "alternate" && !alt)} onClick={preview}>{busy ? "Checking…" : "Preview restore"}</Button>}
          {plan && todo > 0 && <Button variant="primary" disabled={busy || !ack} onClick={run}>{busy ? "Restoring…" : `Restore ${plural(todo, "file")}`}</Button>}
        </>
      }
    >
      {result ? (
        <div className="stack" style={{ gap: 12 }}>
          <div className="banner ok"><strong>Restore finished and verified.</strong> {plural(result.restored, "file")} restored, {result.skippedIdentical} already matched.</div>
          {result.safetyBackup && (
            <div>
              <div className="faint small">Files that were replaced are saved in</div>
              <div className="mono">{result.safetyBackup.destDir}</div>
            </div>
          )}
        </div>
      ) : (
        <div className="stack" style={{ gap: 14 }}>
          <div>
            <div className="faint small" style={{ marginBottom: 6 }}>Restore to</div>
            <Segmented label="Restore destination" value={mode} onChange={(v) => { setMode(v); reset(); }}
              options={[{ value: "original", label: "Original locations" }, { value: "alternate", label: "A different folder" }]} />
          </div>
          {mode === "alternate" && (
            <div className="row"><Button small onClick={chooseAlt}>Choose folder</Button><span className="mono muted">{alt ?? "No folder chosen"}</span></div>
          )}
          {err && <ErrorBanner message={err} />}
          {plan && (
            <>
              <div>
                <strong>{plural(plan.createCount, "file")} will be created</strong>, <strong>{plan.overwriteCount} replaced</strong>, {plan.identicalCount} already match ({bytes(plan.totalBytes)} to copy).
              </div>
              {plan.overwriteCount > 0 && (
                <div className="banner warn">
                  {plural(plan.overwriteCount, "existing file")} will be replaced. ModForge first saves their current versions in a safety backup and checks it.
                </div>
              )}
              {todo === 0 ? (
                <div className="banner ok">Everything already matches this backup. Nothing to restore.</div>
              ) : (
                <>
                  <table className="files"><tbody>
                    {shown.map((i) => <tr key={i.rel}><td style={{ width: 70 }}>{actionPill[i.action]}</td><td className="mono" style={{ textAlign: "left", color: "var(--text)" }}>{i.target}</td></tr>)}
                  </tbody></table>
                  {plan.items.length > shown.length && <div className="faint small">Showing the first {shown.length} of {plan.items.length} files.</div>}
                  <label className="row" style={{ cursor: "pointer" }}>
                    <input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} />
                    <span>I have reviewed these changes and want to restore these files.</span>
                  </label>
                </>
              )}
            </>
          )}
          {busy && progress && (
            <div>
              <div className="row-between small muted" style={{ marginBottom: 6 }}><span>{phaseText[progress.phase]}</span><span>{progress.doneFiles} of {progress.totalFiles}</span></div>
              <Bar done={progress.doneBytes} total={progress.totalBytes} />
            </div>
          )}
        </div>
      )}
    </Dialog>
  );
}
