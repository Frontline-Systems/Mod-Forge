import { useState } from "react";
import { api, onProgress, pickFile, pickFolder, type BackupPlan, type BackupRecord, type BackupResult, type Progress } from "../../lib/api";
import { bytes, plural, when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { Icon } from "../../components/Icon";
import { Button, Empty, ErrorBanner, PageHead, Panel, Pill, Progress as Bar } from "../../components/ui";
import { RestoreDialog } from "./RestoreDialog";

const phaseText: Record<Progress["phase"], string> = {
  copy: "Copying files", verify: "Verifying copies", restore: "Restoring files", safety: "Saving a safety backup first",
};

export function Backups() {
  const { info, notify } = useApp();
  const { data: records, error, reload } = useLoad(api.backupList);
  const [sources, setSources] = useState<string[]>([]);
  const [label, setLabel] = useState("");
  const [dest, setDest] = useState<string | null>(null);
  const [plan, setPlan] = useState<BackupPlan | null>(null);
  const [planError, setPlanError] = useState<string | null>(null);
  const [busy, setBusy] = useState<"plan" | "run" | null>(null);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [result, setResult] = useState<BackupResult | null>(null);
  const [verifying, setVerifying] = useState<string | null>(null);
  const [restoring, setRestoring] = useState<BackupRecord | null>(null);
  const fail = (e: unknown) => notify("error", e instanceof Error ? e.message : String(e));
  const destination = dest ?? info.backupRoot;

  function changed() { setPlan(null); setPlanError(null); setResult(null); }

  async function add(kind: "folder" | "file") {
    try {
      const p = await (kind === "folder" ? pickFolder() : pickFile());
      if (p && !sources.includes(p)) { setSources([...sources, p]); changed(); }
    } catch (e) { fail(e); }
  }

  async function chooseDest() {
    try { const p = await pickFolder(); if (p) { setDest(p); changed(); } } catch (e) { fail(e); }
  }

  async function preview() {
    setBusy("plan"); setPlan(null); setPlanError(null); setResult(null);
    try { setPlan(await api.backupPlan(sources, label, dest)); }
    catch (e) { setPlanError(e instanceof Error ? e.message : String(e)); }
    finally { setBusy(null); }
  }

  async function run() {
    if (!plan) return;
    setBusy("run"); setProgress(null);
    const un = await onProgress(setProgress);
    try {
      const r = await api.backupExecute(plan.id);
      setResult(r); setPlan(null); setSources([]); setLabel("");
      notify("ok", `Backup created and verified (${plural(r.fileCount, "file")}).`);
      await reload();
    } catch (e) { fail(e); setPlan(null); }
    finally { un(); setBusy(null); setProgress(null); }
  }

  async function verify(r: BackupRecord) {
    setVerifying(r.id); setProgress(null);
    const un = await onProgress(setProgress);
    try {
      const rep = await api.backupVerify(r.id);
      if (rep.problems.length === 0) notify("ok", `All ${plural(rep.checked, "file")} match their checksums.`);
      else notify("error", `${plural(rep.problems.length, "problem")} found: ${rep.problems.slice(0, 3).join("; ")}`);
      await reload();
    } catch (e) { fail(e); await reload(); }
    finally { un(); setVerifying(null); setProgress(null); }
  }

  const label_ = (r: BackupRecord) => (r.kind === "safety" ? `${r.label} (safety backup)` : r.label);

  return (
    <div className="page">
      <PageHead title="Backup Centre" lede="Copy files or folders somewhere safe, check the copy, and restore it later. Originals are never changed by a backup." />
      {error && <ErrorBanner message={error} />}
      <div className="stack">
        <Panel title="New backup">
          <div className="stack" style={{ gap: 16 }}>
            <div>
              <div className="faint small" style={{ marginBottom: 8 }}>What to back up</div>
              {sources.length === 0 ? (
                <div className="muted" style={{ marginBottom: 10 }}>Nothing selected yet.</div>
              ) : (
                <div className="list" style={{ marginBottom: 10 }}>
                  {sources.map((s) => (
                    <div className="list-row row-between" key={s} style={{ padding: "6px 0" }}>
                      <span className="mono">{s}</span>
                      <Button variant="quiet" small aria-label={`Remove ${s}`} onClick={() => { setSources(sources.filter((x) => x !== s)); changed(); }}><Icon name="x" size={14} /></Button>
                    </div>
                  ))}
                </div>
              )}
              <div className="row">
                <Button small onClick={() => add("folder")}><Icon name="folder" size={15} />Add folder</Button>
                <Button small onClick={() => add("file")}><Icon name="file" size={15} />Add file</Button>
              </div>
            </div>

            <div className="row" style={{ alignItems: "flex-end", flexWrap: "wrap", gap: 18 }}>
              <div className="field">
                <label htmlFor="blabel">Name</label>
                <input id="blabel" className="input" style={{ width: 240 }} maxLength={60} placeholder="For example, Before updating" value={label} onChange={(e) => { setLabel(e.target.value); changed(); }} />
              </div>
              <div className="field" style={{ flex: 1, minWidth: 260 }}>
                <label>Store backup in</label>
                <div className="row">
                  <span className="mono" style={{ flex: 1 }}>{destination}</span>
                  <Button small onClick={chooseDest}>Change</Button>
                  {dest && <Button small variant="quiet" onClick={() => { setDest(null); changed(); }}>Use default</Button>}
                </div>
              </div>
            </div>

            <div><Button variant="primary" disabled={sources.length === 0 || busy !== null} onClick={preview}>{busy === "plan" ? "Checking…" : "Preview backup"}</Button></div>
            {planError && <ErrorBanner message={planError} />}
          </div>
        </Panel>

        {plan && (
          <Panel title="Review before copying">
            <p style={{ margin: "0 0 10px" }}>
              ModForge will copy <strong>{plural(plan.fileCount, "file")}</strong> ({bytes(plan.totalBytes)}) into a new folder, then check every copy against its checksum.
            </p>
            <div className="faint small">New folder</div>
            <div className="mono" style={{ marginBottom: 12 }}>{plan.destDir}</div>
            {plan.warnings.map((w) => <div className="banner warn" key={w} style={{ marginBottom: 8 }}>{w}</div>)}
            <details style={{ margin: "8px 0 16px" }}>
              <summary className="muted" style={{ cursor: "pointer" }}>Show files{plan.items.length > 200 ? " (first 200)" : ""}</summary>
              <table className="files" style={{ marginTop: 8 }}><tbody>
                {plan.items.slice(0, 200).map((i) => <tr key={i.rel}><td className="mono">{i.src}</td><td>{bytes(i.size)}</td></tr>)}
              </tbody></table>
            </details>
            {busy === "run" && progress && (
              <div style={{ marginBottom: 14 }}>
                <div className="row-between small muted" style={{ marginBottom: 6 }}><span>{phaseText[progress.phase]}</span><span>{progress.doneFiles} of {progress.totalFiles}</span></div>
                <Bar done={progress.doneBytes} total={progress.totalBytes} />
              </div>
            )}
            <div className="row">
              <Button variant="primary" disabled={busy !== null} onClick={run}>{busy === "run" ? "Working…" : "Create backup"}</Button>
              <Button variant="quiet" disabled={busy !== null} onClick={() => setPlan(null)}>Cancel</Button>
            </div>
          </Panel>
        )}

        {result && (
          <div className="banner ok">
            <strong>Backup created and verified.</strong> {plural(result.fileCount, "file")}, {bytes(result.totalBytes)}.
            <div className="mono muted" style={{ marginTop: 4 }}>{result.destDir}</div>
          </div>
        )}

        <Panel title="Your backups" aside={<Button variant="quiet" small onClick={() => void api.openLocation("backups").catch(fail)}><Icon name="external" size={14} />Open folder</Button>}>
          {!records || records.length === 0 ? (
            <Empty title="No backups yet">Backups you create, and safety backups taken before a restore, are listed here.</Empty>
          ) : (
            <div className="list">
              {records.map((r) => (
                <div className="list-row" key={r.id}>
                  <div className="row-between" style={{ alignItems: "flex-start" }}>
                    <div style={{ minWidth: 0 }}>
                      <div className="row"><span style={{ fontWeight: 600 }}>{label_(r)}</span>
                        {r.verified ? <Pill tone="ok">Verified</Pill> : <Pill tone="bad">Needs checking</Pill>}</div>
                      <div className="faint small">{when(r.createdAt)}. {plural(r.fileCount, "file")}, {bytes(r.totalBytes)}.</div>
                      <div className="mono faint">{r.destPath}</div>
                    </div>
                    <div className="row">
                      <Button small disabled={verifying !== null} onClick={() => verify(r)}>{verifying === r.id ? "Checking…" : "Verify"}</Button>
                      <Button small disabled={verifying !== null} onClick={() => setRestoring(r)}>Restore</Button>
                    </div>
                  </div>
                  {verifying === r.id && progress && <div style={{ marginTop: 8 }}><Bar done={progress.doneBytes} total={progress.totalBytes} /></div>}
                </div>
              ))}
            </div>
          )}
        </Panel>
      </div>
      {restoring && <RestoreDialog record={restoring} onClose={() => setRestoring(null)} onDone={reload} />}
    </div>
  );
}
