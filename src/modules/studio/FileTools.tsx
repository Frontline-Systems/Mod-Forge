import { useEffect, useState } from "react";
import { api, onProgress, studio, type ArchiveListing, type BackupPlan, type BackupRecord, type Comparison, type Progress } from "../../lib/api";
import { bytes, plural, unixTime, when } from "../../lib/format";
import { useApp } from "../../app/AppContext";
import { Button, Dialog, ErrorBanner, Pill, Progress as Bar } from "../../components/ui";
import { RestoreDialog } from "../backups/RestoreDialog";
import { msg } from "./shared";

const verdictPill = {
  identical: <Pill tone="ok">Identical to the original</Pill>,
  modified: <Pill tone="warn">Differs from the original</Pill>,
  missing: <Pill tone="bad">Missing from the game folder</Pill>,
  "added-by-mod": <Pill>Added by a mod</Pill>,
  "no-original": <Pill>No original saved</Pill>,
} as const;

const short = (h: string) => (h ? `${h.slice(0, 16)}…` : "none");

/** Original-versus-current comparison, plus integrity against what ModForge recorded when it wrote the file. Reads only. */
export function CompareDialog({ installationId, rel, onClose }: { installationId: number; rel: string; onClose: () => void }) {
  const [c, setC] = useState<Comparison | null>(null);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => { studio.compare(installationId, rel).then(setC).catch((e) => setErr(msg(e))); }, [installationId, rel]);
  return (
    <Dialog title={`Compare: ${rel.split("/").pop()}`} onClose={onClose} actions={<Button onClick={onClose}>Close</Button>}>
      <div className="stack" style={{ gap: 12, minWidth: 0 }}>
        {err && <ErrorBanner message={err} />}
        {!c && !err && <div className="muted">Comparing…</div>}
        {c && (
          <>
            <div className="row" style={{ flexWrap: "wrap" }}>{verdictPill[c.verdict]}
              {c.matchesRecorded === true && <Pill tone="ok">Matches what ModForge installed</Pill>}
              {c.matchesRecorded === false && <Pill tone="bad">Changed since ModForge installed it</Pill>}</div>
            <div>{c.summary}</div>
            <dl className="kv">
              <dt>Now</dt><dd>{c.current.exists ? `${bytes(c.current.size)}, ${unixTime(c.current.modified)}` : "Not present"} <span className="mono-sm">{short(c.current.blake3)}</span></dd>
              {c.original && <><dt>Original</dt><dd>{bytes(c.original.size)} <span className="mono-sm">{short(c.original.blake3)}</span><div className="faint small">{c.originalSource}</div></dd></>}
              {c.recordedBlake3 && <><dt>Recorded</dt><dd className="mono-sm">{short(c.recordedBlake3)} <span className="faint">(checksum when ModForge wrote it)</span></dd></>}
              {c.managedBy && <><dt>Managed by</dt><dd>{c.managedBy}</dd></>}
            </dl>
            {c.diff && (
              <div className="cmp-scroll">
                <table className="cmp-grid">
                  <thead><tr><th className="ln" /><th>Original</th><th className="ln" /><th>Current</th></tr></thead>
                  <tbody>{c.diff.map((d, i) => d.kind === "gap" ? (
                    <tr key={i} className="gap"><td colSpan={4}>{d.text}</td></tr>
                  ) : (
                    <tr key={i} className={d.kind}>
                      <td className="ln">{d.left ?? ""}</td><td className="l">{d.kind === "add" ? "" : d.text}</td>
                      <td className="ln">{d.right ?? ""}</td><td className="r">{d.kind === "del" ? "" : d.text}</td>
                    </tr>))}</tbody>
                </table>
              </div>
            )}
            {c.diffNote && <div className="banner">{c.diffNote}</div>}
            <div className="faint small">Only copies ModForge itself holds are used as the original. It never guesses what the stock file was.</div>
          </>
        )}
      </div>
    </Dialog>
  );
}

/** Back up one file through the shared backup engine: preview, copy, verify. */
export function FileBackupDialog({ installationId, rel, onClose, onDone }: { installationId: number; rel: string; onClose: () => void; onDone: () => void }) {
  const { notify } = useApp();
  const [plan, setPlan] = useState<BackupPlan | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [p, setP] = useState<Progress | null>(null);
  useEffect(() => {
    (async () => {
      try {
        const path = await studio.filePath(installationId, rel);
        setPlan(await api.backupPlan([path], `file-${rel.split("/").pop()}`, null));
      } catch (e) { setErr(msg(e)); }
    })();
  }, [installationId, rel]);
  async function run() {
    if (!plan) return;
    setBusy(true);
    const un = await onProgress(setP);
    try {
      const r = await api.backupExecute(plan.id);
      notify(r.verified ? "ok" : "error", r.verified ? `Backed up ${rel} and verified the copy.` : "The backup was made but could not be verified.");
      onDone(); onClose();
    } catch (e) { setErr(msg(e)); } finally { un(); setBusy(false); }
  }
  return (
    <Dialog title="Back up this file" onClose={busy ? () => undefined : onClose}
      actions={<><Button variant="quiet" disabled={busy} onClick={onClose}>Cancel</Button><Button variant="primary" disabled={!plan || busy} onClick={run}>{busy ? "Backing up…" : "Back up"}</Button></>}>
      <div className="stack" style={{ gap: 10 }}>
        {err && <ErrorBanner message={err} />}
        {plan ? (
          <>
            <div><strong>{rel}</strong>: {plural(plan.fileCount, "file")}, {bytes(plan.totalBytes)}.</div>
            <div className="faint small">The copy is stored in your backup folder, checked against the original, and kept until you delete it. The game file is only read.</div>
            {plan.warnings.map((w, i) => <div key={i} className="banner warn">{w}</div>)}
          </>
        ) : !err && <div className="muted">Preparing…</div>}
        {busy && p && <Bar done={p.doneBytes} total={p.totalBytes} />}
      </div>
    </Dialog>
  );
}

/** Backups that contain this file, with restore through the normal restore preview. */
export function FileBackups({ installationId, rel, refreshKey }: { installationId: number; rel: string; refreshKey: number }) {
  const [rows, setRows] = useState<BackupRecord[] | null>(null);
  const [restore, setRestore] = useState<BackupRecord | null>(null);
  const [n, setN] = useState(0);
  useEffect(() => { setRows(null); studio.fileBackups(installationId, rel).then(setRows).catch(() => setRows([])); }, [installationId, rel, refreshKey, n]);
  if (!rows) return null;
  return (
    <div>
      <div style={{ fontWeight: 600, marginBottom: 6 }}>Backups of this file</div>
      {rows.length === 0 ? <div className="faint small">No backup contains this file yet.</div> : (
        <div className="list">{rows.slice(0, 6).map((b) => (
          <div className="list-row row-between" key={b.id}>
            <div style={{ minWidth: 0 }}>
              <div className="row"><span>{when(b.createdAt)}</span><Pill tone={b.verified ? "ok" : "warn"}>{b.verified ? "Verified" : "Not verified"}</Pill>{b.kind === "safety" && <Pill>Safety</Pill>}</div>
              <div className="faint small">{b.label}</div>
            </div>
            <Button small onClick={() => setRestore(b)}>Restore…</Button>
          </div>))}</div>
      )}
      {restore && <RestoreDialog record={restore} onClose={() => setRestore(null)} onDone={() => setN((x) => x + 1)} />}
    </div>
  );
}

/** Read-only list of what is inside a ZIP. Nothing is extracted. */
export function ArchiveDialog({ installationId, rel, onClose }: { installationId: number; rel: string; onClose: () => void }) {
  const [a, setA] = useState<ArchiveListing | null>(null);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => { studio.archiveList(installationId, rel).then(setA).catch((e) => setErr(msg(e))); }, [installationId, rel]);
  return (
    <Dialog title={`Inside ${rel.split("/").pop()}`} onClose={onClose} actions={<Button onClick={onClose}>Close</Button>}>
      <div className="stack" style={{ gap: 10 }}>
        {err && <ErrorBanner message={err} />}
        {!a && !err && <div className="muted">Reading…</div>}
        {a && (
          <>
            <div>{plural(a.totalEntries, "entry", "entries")}, {bytes(a.totalBytes)} when unpacked.{a.encrypted > 0 && ` ${a.encrypted} are password-protected.`}</div>
            <div className="cmp-scroll" style={{ maxHeight: "40vh" }}>
              <table className="fx"><thead><tr><th>Name</th><th className="r">Size</th></tr></thead>
                <tbody>{a.entries.map((e) => <tr key={e.name}><td className="n"><span className="nm">{e.name}</span></td><td className="r muted">{e.isDir ? "" : bytes(e.size)}</td></tr>)}</tbody></table>
            </div>
            {a.truncated && <div className="faint small">Showing the first {a.entries.length} entries.</div>}
            <div className="faint small">{a.note} RPF archives are not listed: ModForge reads only their header.</div>
          </>
        )}
      </div>
    </Dialog>
  );
}
