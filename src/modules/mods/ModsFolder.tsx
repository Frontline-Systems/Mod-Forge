import { useState } from "react";
import { studio, type FolderPlan, type FolderResult, type StudioContext } from "../../lib/api";
import { bytes, plural } from "../../lib/format";
import { useApp } from "../../app/AppContext";
import { Button, Empty, ErrorBanner, Panel, Pill, Progress as Bar } from "../../components/ui";
import { WORKFLOW, msg, phaseText, useProgress } from "../studio/shared";

export function ModsFolder({ ctx, refresh }: { ctx: StudioContext; refresh: () => Promise<void> }) {
  const id = ctx.installation.id;
  const { notify } = useApp();
  const cap = ctx.capabilities.find((c) => c.id === "mods_folder");
  const st = ctx.modsFolder;
  const [plan, setPlan] = useState<FolderPlan | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [ack, setAck] = useState(false);
  const [busy, setBusy] = useState<"plan" | "run" | "verify" | null>(null);
  const [result, setResult] = useState<FolderResult | null>(null);
  const [verify, setVerify] = useState<{ checked: number; problems: string[] } | null>(null);
  const { p, track } = useProgress();

  if (cap?.support !== "experimental") {
    return <Panel title="Mod workspace"><Empty title="Not available for this game">{cap?.note ?? "Not supported."}</Empty></Panel>;
  }

  async function preview() {
    setBusy("plan"); setErr(null); setPlan(null); setResult(null); setAck(false);
    try { setPlan(await studio.foldersPlan(id)); } catch (e) { setErr(msg(e)); } finally { setBusy(null); }
  }
  async function run() {
    if (!plan) return;
    setBusy("run"); setErr(null);
    try {
      const r = await track(() => studio.foldersExecute(plan.id));
      setResult(r); setPlan(null); notify("ok", `Mods folder ready: ${plural(r.copied, "file")} copied and verified.`);
      await refresh();
    } catch (e) { setErr(msg(e)); setPlan(null); await refresh(); } finally { setBusy(null); }
  }
  async function check() {
    setBusy("verify"); setVerify(null);
    try { setVerify(await track(() => studio.foldersVerify(id))); } catch (e) { setErr(msg(e)); } finally { setBusy(null); }
  }

  const needsCopy = plan ? plan.copyCount > 0 : false;
  const blocked = !!plan?.blockedReason;

  return (
    <div className="stack">
      <Panel title="Create or repair the mods folder" aside={<Pill tone="warn">Experimental</Pill>}>
        <p className="muted" style={{ margin: "0 0 12px", maxWidth: "70ch" }}>
          Creates a <span className="mono">mods</span> folder inside the game folder and copies the update content and x64 archives into it, so mods can be applied there instead of to your original files.
          Your original files are only read. Nothing in the mods folder is ever overwritten.
        </p>
        <dl className="kv">
          <dt>Location</dt><dd className="mono-sm">{st?.modsDir}</dd>
          <dt>Status</dt><dd>{st?.exists ? <Pill tone="ok">Folder exists</Pill> : <Pill>Not created yet</Pill>} {st && st.managedFiles > 0 && <span className="muted"> {plural(st.managedFiles, "file")} copied by ModForge ({bytes(st.managedBytes)})</span>}</dd>
        </dl>
        <div className="row" style={{ marginTop: 14 }}>
          <Button variant="primary" disabled={busy !== null} onClick={preview}>{busy === "plan" ? "Checking the game folder…" : st?.exists ? "Preview what is missing" : "Preview mods folder setup"}</Button>
          {st && st.managedFiles > 0 && <Button disabled={busy !== null} onClick={check}>{busy === "verify" ? "Checking…" : "Check copies"}</Button>}
        </div>
        <div className="steps" style={{ marginTop: 14 }}>{WORKFLOW.map((s) => <span key={s}>{s}</span>)}</div>
        {err && <div style={{ marginTop: 12 }}><ErrorBanner message={err} /></div>}
        {busy === "verify" && p && <div style={{ marginTop: 12 }}><Bar done={p.doneBytes} total={p.totalBytes} /></div>}
        {verify && (
          <div className={`banner ${verify.problems.length ? "warn" : "ok"}`} style={{ marginTop: 12 }}>
            {verify.problems.length === 0 ? `All ${plural(verify.checked, "file")} match what ModForge copied. No modified or missing files.` : (
              <><strong>{plural(verify.problems.length, "file")} modified, missing or unreadable</strong> out of {verify.checked} checked. "Preview what is missing" re-copies missing files from your original game files; files that differ are never overwritten.
                <ul style={{ margin: "6px 0 0", maxHeight: 220, overflow: "auto" }}>{verify.problems.map((p) => <li key={p} className="mono-sm">{p}</li>)}</ul></>)}
          </div>
        )}
      </Panel>

      {plan && (
        <Panel title="Review before copying">
          <div className="stack" style={{ gap: 12 }}>
            <div>
              <strong>{plural(plan.copyCount, "file")}</strong> ({bytes(plan.copyBytes)}) will be copied.
              {plan.presentCount > 0 && <> {plural(plan.presentCount, "file")} already match and will be skipped.</>}
              {plan.conflictCount > 0 && <> <strong>{plural(plan.conflictCount, "file")}</strong> already exist with different content and will <strong>not</strong> be touched.</>}
            </div>
            {plan.freeSpace !== null && <div className="muted small">Free space on that drive: {bytes(plan.freeSpace)}.</div>}
            {plan.blockedReason && <div className="banner">{plan.blockedReason}</div>}
            {plan.warnings.map((w) => <div className="banner warn" key={w}>{w}</div>)}
            {plan.groups.length > 0 && (
              <table className="files"><tbody>
                {plan.groups.map((g) => <tr key={g.name}><td className="mono">{g.name}</td><td>{plural(g.files, "file")}, {bytes(g.bytes)}</td></tr>)}
              </tbody></table>
            )}
            {plan.conflicts.length > 0 && (
              <details open>
                <summary className="muted" style={{ cursor: "pointer" }}>Files that will be left alone ({plan.conflictCount})</summary>
                <table className="files" style={{ marginTop: 6 }}><tbody>
                  {plan.conflicts.map((c) => <tr key={c.rel}><td className="mono">{c.rel}</td><td>{c.reason}</td></tr>)}
                </tbody></table>
              </details>
            )}
            {plan.sample.length > 0 && (
              <details>
                <summary className="muted" style={{ cursor: "pointer" }}>Show files (first {plan.sample.length})</summary>
                <table className="files" style={{ marginTop: 6 }}><tbody>
                  {plan.sample.map((c) => <tr key={c.rel}><td className="mono">{c.rel}</td><td>{bytes(c.size)}</td></tr>)}
                </tbody></table>
              </details>
            )}
            {!needsCopy ? (
              <div className="banner ok">Nothing needs copying. The mods folder already contains everything required.</div>
            ) : (
              <>
                <div className="faint small">Files are copied as new files only. If anything fails or the check afterwards finds a mismatch, ModForge removes the files it copied in this run and leaves the rest alone.</div>
                <label className="row" style={{ cursor: "pointer" }}>
                  <input type="checkbox" checked={ack} disabled={blocked} onChange={(e) => setAck(e.target.checked)} />
                  <span>I have reviewed this and want ModForge to copy these files.</span>
                </label>
                {busy === "run" && p && (
                  <div>
                    <div className="row-between small muted" style={{ marginBottom: 6 }}><span>{phaseText[p.phase]}</span><span>{p.doneFiles} of {p.totalFiles}</span></div>
                    <Bar done={p.doneBytes} total={p.totalBytes} />
                  </div>
                )}
                <div className="row">
                  <Button variant="primary" disabled={!ack || blocked || busy !== null} onClick={run}>{busy === "run" ? "Copying…" : `Copy ${plural(plan.copyCount, "file")}`}</Button>
                  <Button variant="quiet" disabled={busy === "run"} onClick={() => setPlan(null)}>Cancel</Button>
                </div>
              </>
            )}
          </div>
        </Panel>
      )}

      {result && (
        <div className="banner ok">
          <strong>Mods folder ready and verified.</strong> {plural(result.copied, "file")} copied ({bytes(result.bytes)}).
          {result.alreadyPresent > 0 && ` ${result.alreadyPresent} already present.`}
          {result.conflictsSkipped > 0 && ` ${result.conflictsSkipped} left alone because they differ.`}
        </div>
      )}
    </div>
  );
}
