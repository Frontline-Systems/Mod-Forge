import { useCallback, useEffect, useState } from "react";
import { loader, type LoaderInfo, type LoaderSwitchPlan, type LoaderTarget } from "../../lib/api";
import { useApp } from "../../app/AppContext";
import { Button, Pill } from "../../components/ui";
import { KIND_LABEL, SAFE_MODES, canOfferOwnLoader, lastRunSummary } from "./loaderLogic";

const msg = (e: unknown) => (e && typeof e === "object" && "message" in e ? String((e as { message: unknown }).message) : String(e));

/** Runtime Centre → Loader. Ultimate ASI Loader stays the default; the ModForge Loader is an explicit, reversible opt-in. */
export function LoaderChoice() {
  const { notify } = useApp();
  const [i, setI] = useState<LoaderInfo | null>(null);
  const [plan, setPlan] = useState<LoaderSwitchPlan | null>(null);
  const [typed, setTyped] = useState("");
  const [busy, setBusy] = useState(false);
  const refresh = useCallback(async () => { try { setI(await loader.status()); } catch (e) { notify("error", msg(e)); } }, [notify]);
  useEffect(() => { refresh(); const t = setInterval(refresh, 6000); return () => clearInterval(t); }, [refresh]);
  const wrap = async (f: () => Promise<void>) => { setBusy(true); try { await f(); } catch (e) { notify("error", msg(e)); } finally { setBusy(false); } };
  if (!i) return null;

  const cur = i.status?.current;
  const offer = canOfferOwnLoader(i);
  const sum = lastRunSummary(i.lastRun);
  const ask = (t: LoaderTarget) => wrap(async () => { setTyped(""); setPlan(await loader.plan(t)); });
  const approve = () => plan && wrap(async () => { const r = await loader.apply(plan.target, typed); setPlan(null); notify("ok", r); await refresh(); });
  const undo = () => wrap(async () => { notify("ok", await loader.restore()); await refresh(); });
  const safe = (m: string | null) => wrap(async () => { await loader.setSafeMode(m); await refresh(); });
  const ready = !!plan && !plan.blocked && (!plan.needsConfirmation || typed === plan.confirmWord);

  return (
    <section className="rc-card" aria-label="Loader">
      <h2>Loader <span className="rc-exp" style={{ marginLeft: 8 }}>Experimental</span></h2>
      <p className="rc-sub">The loader is the small file that lets GTA V start the ModForge runtime. Ultimate ASI Loader is the default; the ModForge Loader is our own replacement and is still being tested.</p>
      <div className="rc-table">
        <div className="rc-tr"><b>In use now</b><span className="dd">{cur ? KIND_LABEL[cur] : "Unknown"}</span><span className="rc-st">{cur === "modforge" ? <Pill tone="warn">Experimental</Pill> : cur === "ultimate" ? <Pill tone="ok">Default</Pill> : <Pill>—</Pill>}</span></div>
        <div className="rc-tr"><b>Last game start</b><span className="dd">{sum.text}</span><span className="rc-st"><Pill tone={sum.health === "none" ? "plain" : sum.health}>{sum.health === "none" ? "No data" : sum.health === "ok" ? "OK" : sum.health === "warn" ? "Check" : "Problem"}</Pill></span></div>
        <div className="rc-tr"><b>Safe mode</b><span className="dd">{i.safeFlag ? `Set to ${i.safeFlag} for the next start` : "Off (automatic: the loader steps back by itself after repeated crashes)"}</span><span className="rc-st" /></div>
      </div>
      <div className="rc-acts" style={{ marginTop: 12 }}>
        <Button variant="primary" disabled={busy || !offer.ok} onClick={() => ask("modforge")} title={offer.why}>Use the ModForge Loader…</Button>
        <Button disabled={busy || !i.status?.ultimateAvailable || cur === "ultimate" || i.gameRunning} onClick={() => ask("ultimate")}>Switch back to Ultimate ASI Loader…</Button>
        <Button disabled={busy || !i.status?.lastSwitch || i.gameRunning} onClick={undo}>Undo last switch</Button>
      </div>
      {!offer.ok && offer.why && cur !== "modforge" && <p className="faint" style={{ marginTop: 8 }}>{offer.why}</p>}

      {plan && (
        <div className="rc-plan" style={{ marginTop: 12 }}>
          <b>{plan.blocked ? "Cannot continue" : "Review before anything changes"}</b>
          {plan.blocked ? <p>{plan.blocked}</p> : <ol>{plan.steps.map((x) => <li key={x}>{x}</li>)}</ol>}
          {plan.warnings.map((w) => <p key={w} className="faint">{w}</p>)}
          {plan.needsConfirmation && !plan.blocked && (
            <label style={{ display: "block", margin: "8px 0" }}>Type <code>{plan.confirmWord}</code> to confirm <input value={typed} onChange={(e) => setTyped(e.target.value)} aria-label="Confirmation word" style={{ marginLeft: 8 }} /></label>
          )}
          <div className="rc-acts">
            <Button variant="primary" disabled={busy || !ready} onClick={approve}>Approve and switch</Button>
            <Button variant="quiet" onClick={() => setPlan(null)}>Cancel</Button>
          </div>
        </div>
      )}

      <h3 style={{ marginTop: 16 }}>Safe mode for the next game start</h3>
      <div className="rc-acts">
        {SAFE_MODES.map((m) => <Button key={m.label} small variant={(i.safeFlag ?? null) === m.id ? "primary" : "default"} disabled={busy} onClick={() => safe(m.id)} title={m.desc}>{m.label}</Button>)}
        <Button small variant="quiet" disabled={busy} onClick={() => wrap(async () => { const n = await loader.resetCrashHistory(); notify("ok", n ? `Cleared ${n} earlier unclean launch record(s).` : "No crash history to clear."); })}>Clear crash history</Button>
      </div>
      {i.logTail.length > 0 && <details style={{ marginTop: 10 }}><summary>Loader log (last {i.logTail.length} lines)</summary><pre style={{ whiteSpace: "pre-wrap", fontSize: 12 }}>{i.logTail.join("\n")}</pre></details>}
      <div className="rc-banner" style={{ marginTop: 12 }}>No loader can promise it will never crash GTA V. The ModForge Loader never touches anti-cheat: if BattlEye is present it loads nothing. Close the game before switching.</div>
    </section>
  );
}
