import { useEffect, useState } from "react";
import { manage, type PrelaunchReport } from "../../lib/api";
import { when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { Button, Dialog, ErrorBanner, Panel, Pill } from "../../components/ui";
import { msg } from "../studio/shared";
import { StatusPill } from "./shared";

export function LaunchSettings({ installationId }: { installationId: number }) {
  const { notify } = useApp();
  const { data, error, reload } = useLoad(() => manage.launchConfig(installationId));
  const hist = useLoad(() => manage.launchHistory(installationId));
  const [exe, setExe] = useState("");
  const [args, setArgs] = useState<string[]>([]);
  const [block, setBlock] = useState(false);
  useEffect(() => { if (data) { setExe(data.exe); setArgs(data.args); setBlock(data.blockOnFailed); } }, [data]);
  if (error) return <ErrorBanner message={error} />;
  if (!data) return <div className="muted">Loading…</div>;
  async function save() {
    try { await manage.launchSave(installationId, exe, args, block); notify("ok", "Launch settings saved."); await reload(); } catch (e) { notify("error", msg(e)); }
  }
  return (
    <div className="stack">
      <Panel title="Launch Settings">
        <p className="muted" style={{ margin: "0 0 14px", maxWidth: "72ch" }}>ModForge starts one of the game's own executables directly from its folder. It never runs scripts or custom commands, and only the arguments listed below are accepted.</p>
        <div className="field" style={{ maxWidth: 420 }}>
          <label htmlFor="exe">Launch executable</label>
          <select id="exe" className="select" value={exe} onChange={(e) => setExe(e.target.value)}>
            {data.exes.map((x) => <option key={x.name} value={x.name} disabled={!x.exists}>{x.name}{x.exists ? "" : " (not found)"}</option>)}
          </select>
          <div className="faint small" style={{ marginTop: 6 }}>Launchers such as PlayGTAV.exe start the game through its store. Starting the game's own executable directly may not work for every store version.</div>
        </div>
        <h3 style={{ margin: "18px 0 8px" }}>Arguments</h3>
        {data.options.length === 0 ? <div className="muted">No launch arguments are supported for this game yet (research required). None will be passed.</div> : (
          <div className="stack" style={{ gap: 8 }}>{data.options.map((o) => (
            <label key={o.arg} className="row" style={{ alignItems: "flex-start", cursor: "pointer" }}>
              <input type="checkbox" checked={args.includes(o.arg)} onChange={(e) => setArgs(e.target.checked ? [...args, o.arg] : args.filter((a) => a !== o.arg))} />
              <span><strong>{o.label}</strong> <span className="mono">{o.arg}</span><div className="faint small">{o.note}</div></span>
            </label>))}</div>)}
        <label className="row" style={{ cursor: "pointer", marginTop: 18 }}><input type="checkbox" checked={block} onChange={(e) => setBlock(e.target.checked)} /><span>Do not launch while a pre-launch check has failed (off by default; warnings never block)</span></label>
        <div className="row" style={{ marginTop: 16 }}><Button variant="primary" onClick={save}>Save launch settings</Button></div>
      </Panel>
      <Panel title="Launch history">
        {(hist.data ?? []).length === 0 ? <div className="muted">No launches yet.</div> : <div className="list">{hist.data!.map((l) => (
          <div className="list-row" key={l.id}><div className="row"><strong>{l.exe}</strong><Pill tone={l.outcome === "started" ? "ok" : "bad"}>{l.outcome === "started" ? "Process started" : "Failed"}</Pill></div>
            <div className="faint small">{when(l.at)}. {l.detail}{l.pid ? ` Process ${l.pid}.` : ""}</div></div>))}</div>}
      </Panel>
    </div>
  );
}

export function PreLaunch({ installationId, pending, go }: { installationId: number; pending: number; go: (section: string) => void }) {
  const [rep, setRep] = useState<PrelaunchReport | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  async function run() { setBusy(true); try { setRep(await manage.prelaunch(installationId, pending > 0)); setErr(null); } catch (e) { setErr(msg(e)); } finally { setBusy(false); } }
  useEffect(() => { void run(); /* eslint-disable-next-line react-hooks/exhaustive-deps */ }, [installationId]);
  return (
    <Panel title="Pre-Launch Check" aside={<Button small variant="quiet" disabled={busy} onClick={run}>{busy ? "Checking…" : "Run again"}</Button>}>
      {err && <ErrorBanner message={err} />}
      {rep && <ReportList rep={rep} go={go} />}
    </Panel>
  );
}

export function ReportList({ rep, go }: { rep: PrelaunchReport; go: (section: string) => void }) {
  return (
    <div className="list">{rep.items.map((i) => (
      <div className="list-row row-between" key={i.id} style={{ alignItems: "flex-start" }}>
        <div style={{ minWidth: 0 }}><div className="row"><strong>{i.label}</strong><StatusPill s={i.status} /></div><div className="muted small">{i.detail}</div></div>
        {i.action && <Button small onClick={() => go(i.action!.section)}>{i.action.label}</Button>}
      </div>))}</div>
  );
}

/** Launch Game: validate, check, review, then start. Success is only claimed once the OS reports a process. */
export function LaunchDialog({ installationId, pending, applyPending, go, onClose }: { installationId: number; pending: number; applyPending: () => Promise<boolean>; go: (s: string) => void; onClose: () => void }) {
  const { notify } = useApp();
  const [rep, setRep] = useState<PrelaunchReport | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [done, setDone] = useState<string | null>(null);
  useEffect(() => { manage.prelaunch(installationId, pending > 0).then(setRep).catch((e) => setErr(msg(e))); }, [installationId, pending]);
  async function start(apply: boolean) {
    setBusy(true);
    try {
      if (apply && pending > 0 && !(await applyPending())) return;
      const r = await manage.launch(installationId, apply ? false : pending > 0, true);
      setDone(r.message);
    } catch (e) { notify("error", msg(e)); } finally { setBusy(false); }
  }
  const needsReview = (rep?.failed ?? 0) + (rep?.warnings ?? 0) > 0;
  return (
    <Dialog title="Launch Game" onClose={busy ? () => undefined : onClose}
      actions={done ? <Button variant="primary" onClick={onClose}>Close</Button> : <>
        <Button variant="quiet" disabled={busy} onClick={onClose}>Cancel</Button>
        {pending > 0 && <Button disabled={!rep?.canContinue || busy} onClick={() => start(false)}>Launch without applying</Button>}
        <Button variant="primary" disabled={!rep?.canContinue || busy} onClick={() => start(true)}>{busy ? "Working…" : pending > 0 ? "Apply changes and continue" : "Continue to Game"}</Button></>}>
      {err && <ErrorBanner message={err} />}
      {!rep && !err && <div className="muted">Running pre-launch checks…</div>}
      {done && <div className="banner ok">{done}</div>}
      {rep && !done && (
        <div className="stack" style={{ gap: 12 }}>
          {rep.blockReason && <div className="banner">{rep.blockReason}</div>}
          {needsReview && !rep.blockReason && <div className="banner warn">Review the items below. Warnings do not stop the game from starting unless you chose that in Launch Settings.</div>}
          {pending > 0 && <div className="banner warn">You have {pending} graphics change(s) that are not applied. Applying them first saves a backup of the settings file.</div>}
          <ReportList rep={rep} go={(s) => { onClose(); go(s); }} />
        </div>)}
    </Dialog>
  );
}
