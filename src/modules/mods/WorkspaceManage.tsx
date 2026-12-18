import { useState } from "react";
import { studio, type StudioContext, type WsRemovePlan } from "../../lib/api";
import { bytes, plural } from "../../lib/format";
import { useApp } from "../../app/AppContext";
import { useLoad } from "../../lib/useLoad";
import { Button, Dialog, ErrorBanner, Panel, Pill, Progress as Bar } from "../../components/ui";
import { msg, useProgress } from "../studio/shared";

const STATE_TONE = { ok: "ok", modified: "warn", missing: "bad", "mod-owned": "plain" } as const;
const STATE_TEXT = { ok: "Matches", modified: "Changed", missing: "Missing", "mod-owned": "Owned by a mod" } as const;

/** Inspect, repair, back up, restore, reset and remove the ModForge-managed files of the workspace. Unrelated files are never touched. */
export function WorkspaceManage({ ctx, refresh }: { ctx: StudioContext; refresh: () => Promise<void> }) {
  const id = ctx.installation.id;
  const { notify } = useApp();
  const report = useLoad(() => studio.wsInspect(id));
  const backups = useLoad(studio.wsBackups);
  const [busy, setBusy] = useState<string | null>(null);
  const [rm, setRm] = useState<{ plan: WsRemovePlan; reset: boolean } | null>(null);
  const [includeChanged, setIncludeChanged] = useState(false);
  const [ack, setAck] = useState(false);
  const [restoreId, setRestoreId] = useState<string | null>(null);
  const { p, track } = useProgress();
  const r = report.data;

  async function again() { await report.reload(); await backups.reload(); await refresh(); }
  async function act<T>(label: string, f: () => Promise<T>, done: (x: T) => string) {
    setBusy(label);
    try { notify("ok", done(await track(f))); } catch (e) { notify("error", msg(e)); } finally { setBusy(null); await again(); }
  }
  async function openRemove(reset: boolean) {
    try { setIncludeChanged(false); setAck(false); setRm({ plan: await studio.wsRemovePlan(id), reset }); } catch (e) { notify("error", msg(e)); }
  }
  const problems = (r?.files ?? []).filter((f) => f.state === "modified" || f.state === "missing");

  if (!ctx.modsFolder) return null;
  return (
    <>
      <Panel title="Workspace health" aside={<Button variant="quiet" disabled={!!busy} onClick={() => report.reload()}>{report.loading ? "Checking…" : "Check again"}</Button>}>
        {report.error && <ErrorBanner message={String(report.error)} />}
        {r && (
          <div className="stack" style={{ gap: 10 }}>
            <div className="row" style={{ flexWrap: "wrap", gap: 6 }}>
              {r.structure.map(([n, ok]) => <Pill key={n} tone={ok ? "ok" : "plain"}>{ok ? "Found" : "Not found"}: {n}</Pill>)}
            </div>
            <dl className="kv">
              <dt>Storage</dt><dd>{bytes(r.diskBytes)} on disk · {plural(r.managedFiles, "file")} copied by ModForge ({bytes(r.managedBytes)}){r.otherFiles > 0 && <> · {plural(r.otherFiles, "other file")} of yours ({bytes(r.otherBytes)})</>}{r.freeSpace != null && <> · {bytes(r.freeSpace)} free on this drive</>}</dd>
              <dt>Against originals</dt><dd><Pill tone="ok">{r.ok} match</Pill> {r.modified > 0 && <Pill tone="warn">{r.modified} changed</Pill>} {r.missing > 0 && <Pill tone="bad">{r.missing} missing</Pill>} {r.modOwned > 0 && <Pill>{r.modOwned} owned by mods</Pill>}</dd>
            </dl>
            {problems.length > 0 && (
              <table className="files"><tbody>{problems.map((f) => (
                <tr key={f.rel}>
                  <td style={{ width: 110 }}><Pill tone={STATE_TONE[f.state]}>{STATE_TEXT[f.state]}</Pill></td>
                  <td style={{ textAlign: "left", color: "var(--text)" }}>{f.rel}<div className="faint small">{f.detail}{!f.repairable && " The original game file no longer matches, so it cannot be repaired from it."}</div></td>
                  <td style={{ width: 150 }}>
                    <div className="row" style={{ gap: 6 }}>
                      <Button variant="quiet" disabled={!f.repairable || !!busy} onClick={() => act("repair", () => studio.wsRepair(id, f.rel), () => `Repaired ${f.rel}. Any changed version was kept next to it as .modforge-replaced.`)}>Repair</Button>
                      <Button variant="quiet" disabled={f.state === "missing" || !!busy} onClick={() => act("backup", () => studio.wsBackup(id, [f.rel]), () => `Backed up ${f.rel}.`)}>Back up</Button>
                    </div>
                  </td>
                </tr>))}</tbody></table>
            )}
            {r.notes.map((n, i) => <div key={i} className="faint small">{n}</div>)}
            {busy && p && <Bar done={p.doneBytes} total={p.totalBytes} />}
          </div>
        )}
      </Panel>
      <Panel title="Back up, restore, reset or remove">
        <div className="stack" style={{ gap: 10 }}>
          <div className="row" style={{ flexWrap: "wrap" }}>
            <Button disabled={!r?.exists || !!busy} onClick={() => act("backup", () => studio.wsBackup(id, null), (b) => `Workspace backed up (${plural(b.fileCount, "file")}) and verified.`)}>Back up whole workspace</Button>
            <Button variant="quiet" disabled={!r?.exists || !!busy} onClick={() => openRemove(true)}>Reset workspace…</Button>
            <Button variant="danger" disabled={!r?.exists || !!busy} onClick={() => openRemove(false)}>Remove managed files…</Button>
          </div>
          <div className="faint small">Only files ModForge copied are ever removed. Your own files in the workspace are left alone. A file is only deleted when it can be put back: from the original game file, or from a verified backup made first. Resetting and removing are blocked while mods are installed.</div>
          {(backups.data ?? []).length > 0 && (
            <table className="files"><tbody>{(backups.data ?? []).slice(0, 5).map((b) => (
              <tr key={b.id}>
                <td style={{ textAlign: "left", color: "var(--text)" }}>{b.label}<div className="faint small">{b.createdAt.replace("T", " ").slice(0, 16)} · {plural(b.fileCount, "file")} · {bytes(b.totalBytes)}</div></td>
                <td style={{ width: 90 }}><Pill tone={b.verified ? "ok" : "warn"}>{b.verified ? "Verified" : "Unverified"}</Pill></td>
                <td style={{ width: 110 }}><Button variant="quiet" disabled={!!busy || !r?.exists} onClick={() => setRestoreId(b.id)}>Restore…</Button></td>
              </tr>))}</tbody></table>
          )}
        </div>
      </Panel>
      {restoreId && (
        <Dialog title="Restore workspace backup" onClose={() => setRestoreId(null)}
          actions={<><Button variant="quiet" onClick={() => setRestoreId(null)}>Cancel</Button>
            <Button variant="primary" onClick={() => { const b = restoreId; setRestoreId(null); void act("restore", () => studio.wsRestore(id, b), (x) => `Restored ${plural(x.restored, "file")}; ${x.skippedIdentical} were already identical.`); }}>Restore</Button></>}>
          <div className="faint small">The backup is verified before anything is written. Files it replaces are saved to a safety backup first. Backups of anything other than this workspace are refused.</div>
        </Dialog>
      )}
      {rm && (
        <Dialog title={rm.reset ? "Reset workspace" : "Remove managed workspace files"} onClose={() => setRm(null)}
          actions={<><Button variant="quiet" onClick={() => setRm(null)}>Cancel</Button>
            <Button variant={rm.reset ? "primary" : "danger"} disabled={!ack || rm.plan.blockers.length > 0}
              onClick={() => { const x = rm; setRm(null); void act(x.reset ? "reset" : "remove", () => studio.wsRemove(id, includeChanged, x.reset), (res) => `${plural(res.removed, "file")} removed${res.backup ? `, ${plural(res.backup.fileCount, "changed file")} backed up first` : ""}; ${plural(res.keptOther, "file")} of yours left alone.${x.reset ? " Fresh copies were made and verified." : ""}`); }}>
              {rm.reset ? "Reset" : "Remove"}</Button></>}>
          <div className="stack" style={{ gap: 10 }}>
            {rm.plan.blockers.map((b, i) => <div key={i} className="banner warn">{b}</div>)}
            <div>{plural(rm.plan.willRemove.length, "unchanged file")} will be removed{rm.reset && " and copied again from the game's originals"}. {plural(rm.plan.otherFiles, "file")} of yours will not be touched.</div>
            {rm.plan.needBackup.length > 0 && <div className="faint small">{plural(rm.plan.needBackup.length, "file")} cannot be put back from the original (it changed or is missing), so a verified backup is made first.</div>}
            {rm.plan.changed.length > 0 && (
              <label className="row" style={{ cursor: "pointer" }}><input type="checkbox" checked={includeChanged} onChange={(e) => setIncludeChanged(e.target.checked)} />
                <span>Also {rm.reset ? "replace" : "remove"} {plural(rm.plan.changed.length, "file")} you changed (backed up and verified first). Otherwise they stay as they are.</span></label>
            )}
            <label className="row" style={{ cursor: "pointer" }}><input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} /><span>I have reviewed this and want to continue.</span></label>
          </div>
        </Dialog>
      )}
    </>
  );
}
