import { useState } from "react";
import { installer, studio, type ModHealth, type RepairPreview, type StudioContext } from "../../lib/api";
import { opLabel, plural, when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { Button, Dialog, Empty, ErrorBanner, Panel, Pill, Progress as Bar } from "../../components/ui";
import { msg, useProgress } from "../studio/shared";
import { InstallationFrame, UninstallDialog } from "./shared";

export function RepairCentre() {
  return (
    <InstallationFrame title="Repair Centre" lede="Find and fix damaged mod installs. Nothing is changed until you have seen exactly what will happen. Repairs keep a copy of anything they replace.">
      {(ctx) => <RepairBody ctx={ctx} />}
    </InstallationFrame>
  );
}

export function RepairBody({ ctx }: { ctx: StudioContext }) {
  const { notify } = useApp();
  const id = ctx.installation.id;
  const scan = useLoad(() => installer.repairScan(id));
  const log = useLoad(installer.repairLog);
  const [plan, setPlan] = useState<{ mod: ModHealth; p: RepairPreview } | null>(null);
  const [remove, setRemove] = useState<ModHealth | null>(null);
  const [ack, setAck] = useState(false);
  const [busy, setBusy] = useState(false);
  const [verify, setVerify] = useState<string | null>(null);
  const { p: prog, track } = useProgress();
  const r = scan.data;

  async function reloadAll() { await scan.reload(); await log.reload(); }
  async function preview(m: ModHealth) { setAck(false); try { setPlan({ mod: m, p: await installer.repairPlan(m.id) }); } catch (e) { notify("error", msg(e)); } }
  async function run() {
    if (!plan) return;
    setBusy(true);
    try { notify("ok", await track(() => installer.repairExecute(plan.p.planId))); } catch (e) { notify("error", msg(e)); } finally { setBusy(false); setPlan(null); await reloadAll(); }
  }
  async function recover() {
    try { const out = await installer.repairRecover(id); notify("ok", out.length ? out.join(" ") : "Nothing to recover."); } catch (e) { notify("error", msg(e)); } finally { await reloadAll(); }
  }
  async function revalidate() {
    try { const out = await installer.repairRevalidate(id); notify("ok", out.length ? out.join(" ") : "Records match the files on disk."); } catch (e) { notify("error", msg(e)); } finally { await reloadAll(); }
  }
  async function checkFolder() {
    setVerify("Checking…");
    try { const v = await studio.foldersVerify(id); setVerify(v.problems.length ? `${v.checked} files checked, ${v.problems.length} problem(s): ${v.problems.slice(0, 5).join("; ")}` : `${v.checked} files checked. No problems found.`); } catch (e) { setVerify(msg(e)); }
  }

  return (
    <div className="stack">
      {scan.error && <ErrorBanner message={scan.error} />}
      <Panel title="Health" aside={<Button small variant="quiet" onClick={() => void reloadAll()}>Scan again</Button>}>
        {!r ? <div className="muted">Scanning…</div> : (
          <div className="stack">
            <div className="row" style={{ flexWrap: "wrap" }}>
              <Pill tone="ok">{r.healthy} healthy</Pill><Pill tone={r.damaged ? "bad" : "plain"}>{r.damaged} damaged</Pill>
              <Pill tone={r.interrupted.length ? "warn" : "plain"}>{r.interrupted.length} unfinished</Pill><Pill tone={r.conflicts ? "bad" : "plain"}>{r.conflicts} blocking conflicts</Pill>
              {r.modsFolderPresent === false && <Pill tone="bad">Mods folder missing</Pill>}
            </div>
            {r.recommendations.length > 0 && <div className="banner warn"><strong>What to do next</strong><ol style={{ margin: "6px 0 0", paddingLeft: 20, listStyle: "decimal" }}>{r.recommendations.map((x, i) => <li key={i}>{x}</li>)}</ol></div>}
            {r.conflictDetails.length > 0 && <div className="stack" style={{ gap: 8 }}><strong>Possible mod conflicts</strong>{r.conflictDetails.map((c, i) => (
              <div key={i} className="banner" style={{ borderColor: c.severity === "blocking" ? "var(--bad)" : undefined }}><div className="row" style={{ flexWrap: "wrap" }}><Pill tone={c.severity === "blocking" ? "bad" : "warn"}>{c.severity === "blocking" ? "Blocking" : "Warning"}</Pill><span>{c.title}</span></div>
                <div className="faint small">{c.mods.join(", ")}. {c.advice}</div></div>))}</div>}
            {r.interrupted.length > 0 && <div className="banner warn"><strong>{plural(r.interrupted.length, "operation")} did not finish</strong> (for example the app closed mid-install). Roll them back to undo exactly what they wrote.
              <div style={{ marginTop: 8 }}><Button small variant="primary" onClick={recover}>Roll back unfinished operations</Button></div></div>}
            {r.mods.length === 0 ? <Empty title="No installed mods">Installed mods are checked here.</Empty> : <div className="list">{r.mods.map((m) => (
              <div className="list-row row-between" key={m.id} style={{ alignItems: "flex-start" }}>
                <div style={{ minWidth: 0 }}>
                  <div className="row"><strong>{m.name}</strong>{m.version && <span className="muted">v{m.version}</span>}<Pill tone={m.state === "healthy" ? "ok" : "bad"}>{m.state === "healthy" ? "Healthy" : m.state === "damaged" ? "Damaged" : "Stored copy damaged"}</Pill></div>
                  <div className="faint small">{m.note} {plural(m.files, "file")} tracked.</div>
                  {m.recommendation && <div className="small" style={{ marginTop: 2 }}><strong>Recommended: </strong>{m.recommendation}</div>}
                  {m.missing.length > 0 && <div className="mono-sm">Missing: {m.missing.slice(0, 5).join(", ")}{m.missing.length > 5 ? "…" : ""}</div>}
                  {m.modified.length > 0 && <div className="mono-sm">Changed: {m.modified.slice(0, 5).join(", ")}{m.modified.length > 5 ? "…" : ""}</div>}
                </div>
                <div className="row">
                  {m.repairable && <Button small variant="primary" onClick={() => preview(m)}>Repair</Button>}
                  <Button small onClick={() => setRemove(m)} title="Removes the mod's files. Files other mods use are never deleted.">Remove safely</Button>
                </div>
              </div>))}</div>}
          </div>)}
      </Panel>
      <Panel title="Other tools">
        <div className="row" style={{ flexWrap: "wrap" }}>
          <Button onClick={checkFolder}>Check the mods folder</Button>
          <Button onClick={revalidate} title="Fixes ModForge's records when files were deleted outside ModForge. Never changes files.">Revalidate records</Button>
        </div>
        {verify && <div className="muted" style={{ marginTop: 10 }}>{verify}</div>}
        <p className="faint small" style={{ margin: "12px 0 0", maxWidth: "72ch" }}>To restore saved copies of files, use <strong>Backups</strong>. The Repair Centre cannot fix everything: if a mod's stored copy is damaged, or a file was replaced by something that is not a normal file, it tells you instead of guessing.</p>
      </Panel>
      <Panel title="Repair history">
        {(log.data ?? []).length === 0 ? <div className="muted">No repairs yet.</div> : <div className="list">{log.data!.map((l) => (
          <div className="list-row" key={l.id}><div className="row"><strong>{opLabel[l.kind] ?? l.kind.replace("-", " ")}</strong><Pill tone={l.outcome === "succeeded" ? "ok" : l.outcome === "rolled_back" ? "warn" : "bad"}>{l.outcome.replace("_", " ")}</Pill></div>
            <div className="faint small">{when(l.at)}. {l.detail}</div></div>))}</div>}
      </Panel>
      {plan && (
        <Dialog title={`Repair ${plan.mod.name}`} onClose={busy ? () => undefined : () => setPlan(null)}
          actions={<><Button variant="quiet" disabled={busy} onClick={() => setPlan(null)}>Cancel</Button><Button variant="primary" disabled={!ack || busy} onClick={run}>{busy ? "Repairing…" : "Repair"}</Button></>}>
          <div className="stack" style={{ gap: 12 }}>
            <div><strong>{plan.p.restore}</strong> missing file(s) restored, <strong>{plan.p.replace}</strong> changed file(s) replaced with the stored copy.</div>
            {plan.p.replace > 0 && <div className="banner warn">The current versions of changed files are saved in a verified backup first. If anything fails part-way, the files are put back as they were.</div>}
            <table className="files"><tbody>{plan.p.items.map((i) => <tr key={i.rel}><td style={{ width: 80 }}><Pill tone={i.action === "restore" ? "ok" : "warn"}>{i.action === "restore" ? "Restore" : "Replace"}</Pill></td><td className="mono" style={{ textAlign: "left", color: "var(--text)" }}>{i.rel}</td></tr>)}</tbody></table>
            {plan.p.more > 0 && <div className="faint small">And {plan.p.more} more.</div>}
            <label className="row" style={{ cursor: "pointer" }}><input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} /><span>I have reviewed this and want to repair this mod.</span></label>
            {busy && prog && <Bar done={prog.doneBytes} total={prog.totalBytes} />}
          </div>
        </Dialog>)}
      {remove && <UninstallDialog modId={remove.id} name={remove.name} onClose={() => setRemove(null)} onDone={() => void reloadAll()} />}
    </div>
  );
}
