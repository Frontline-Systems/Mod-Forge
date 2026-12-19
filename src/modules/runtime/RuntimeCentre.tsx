import { useCallback, useEffect, useState } from "react";
import { liveGame, loader, runtime, type LiveStatus, type LoaderInfo, type RuntimeAction, type RuntimeAutoPlan, type RuntimePlan, type RuntimeStatus, type RuntimeVerifyItem } from "../../lib/api";
import { useApp } from "../../app/AppContext";
import { Button, Panel, Pill } from "../../components/ui";
import { RIcon, type RIconName } from "./RuntimeIcons";
import { KIND_LABEL, SAFE_MODES, TABS, componentRows, lastRunSummary, mainAction, overviewHeadline, recoveryTitle, versionRows, type TabId, type Tone } from "./loaderLogic";
import "./runtime.css";

const msg = (e: unknown) => (e && typeof e === "object" && "message" in e ? String((e as { message: unknown }).message) : String(e));
const Row = ({ k, children }: { k: string; children: React.ReactNode }) => (
  <div style={{ display: "flex", justifyContent: "space-between", gap: 16, padding: "6px 0", borderBottom: "1px solid var(--line, #2a2a32)" }}>
    <span className="faint">{k}</span><span style={{ textAlign: "right" }}>{children}</span>
  </div>
);
const LABEL: Record<RuntimeAction, string> = { install: "Install", update: "Update", repair: "Repair", uninstall: "Uninstall" };
const pill = (t: Tone) => (t === "plain" ? undefined : t);
const STATUS_ICON: Record<"ok" | "warn" | "bad", RIconName> = { ok: "checkCircle", warn: "minusCircle", bad: "xCircle" };

function Tile({ icon, title, sub, tone }: { icon: RIconName; title: string; sub: string; tone: "ok" | "warn" | "bad" }) {
  return (
    <div className={`rc-tile ${tone}`}>
      <span className="ti"><RIcon name={icon} size={34} /></span>
      <span className="tt"><b>{title}</b><span>{sub}</span></span>
      <span className="ts"><RIcon name={STATUS_ICON[tone]} size={28} /></span>
    </div>
  );
}
function Act({ icon, label, desc, onClick, disabled, primary }: { icon: RIconName; label: string; desc: string; onClick: () => void; disabled?: boolean; primary?: boolean }) {
  return (
    <div className="rc-act-row">
      <button type="button" className={`rc-act ${primary ? "primary" : ""}`} disabled={disabled} onClick={onClick}><RIcon name={icon} size={19} />{label}</button>
      <div className="d">{desc}</div>
    </div>
  );
}

/** Runtime Centre: one place to install, update, verify and recover the ModForge Loader and Core Runtime. Everything that changes the game folder goes through a plan the person approves first. */
export function RuntimeCentre() {
  const { notify } = useApp();
  const [tab, setTab] = useState<TabId>("overview");
  const [s, setS] = useState<RuntimeStatus | null>(null);
  const [li, setLi] = useState<LoaderInfo | null>(null);
  const [live, setLive] = useState<LiveStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [auto, setAuto] = useState<RuntimeAutoPlan | null>(null);
  const [typed, setTyped] = useState("");
  const [plan, setPlan] = useState<RuntimePlan | null>(null);
  const [ver, setVer] = useState<RuntimeVerifyItem[] | null>(null);
  const refresh = useCallback(async () => {
    try { setS(await runtime.status()); } catch (e) { notify("error", msg(e)); }
    loader.status().then(setLi).catch(() => undefined);
    liveGame.status().then(setLive).catch(() => undefined);
  }, [notify]);
  useEffect(() => { refresh(); const t = setInterval(refresh, 5000); return () => clearInterval(t); }, [refresh]);
  const wrap = async (f: () => Promise<void>) => { setBusy(true); try { await f(); } catch (e) { notify("error", msg(e)); } finally { setBusy(false); } };

  const reviewAuto = () => wrap(async () => { setVer(null); setPlan(null); setTyped(""); setAuto(await runtime.autoPlan()); });
  const approveAuto = () => auto && wrap(async () => { const r = await runtime.autoApply(typed); setAuto(null); notify("ok", r); setVer(await runtime.verify().catch(() => null)); await refresh(); });
  const askPlan = (a: RuntimeAction) => wrap(async () => { setVer(null); setAuto(null); setPlan(await runtime.plan(a)); });
  const approvePlan = () => plan && wrap(async () => { const r = await runtime.apply(plan.action); setPlan(null); notify("ok", r); setVer(await runtime.verify().catch(() => null)); await refresh(); });

  if (!s) return <div className="page rc-page"><header className="rc-head"><div className="rc-head-l"><span className="rc-bar" /><div><h1>Runtime Centre</h1><p>Loading…</p></div></div></header></div>;
  const ins = s.inspection, b = s.bundle, st = s.status, verdict = st?.verdict;
  const running = !!s.gameRunning, connected = s.connection === "connected";
  const head = overviewHeadline(s), act = mainAction(s, busy);
  const fullscreen = live?.display.mode === "fullscreen";
  const gameFound = !!s.gameFolder && ins?.edition === "legacy";

  const reviewPanel = auto && (
    <Panel title={`${auto.label}: review`} aside={auto.blocked ? <Pill tone="bad">Cannot proceed</Pill> : <Pill tone="warn">Needs your approval</Pill>}>
      {auto.blocked ? <>
        <p>{auto.blocked}</p>
        {auto.needsAdmin && <p className="small faint">{s.elevated ? "ModForge is already running as administrator, so something else is blocking this folder. Nothing was changed. Use Export diagnostics (Advanced tab)." : "This folder needs administrator permission. Restarting ModForge as administrator shows a standard Windows permission prompt. Nothing has been changed."}</p>}
      </> : <>
        <p className="faint small">ModForge will:</p>
        <ul>{auto.steps.map((x) => <li key={x}>{x}</li>)}</ul>
        {auto.needsMigrationApproval && (
          <div className="rc-plan" style={{ margin: "10px 0" }}>
            <b>A loader that is not ModForge's is installed as dinput8.dll.</b>
            <p className="small">It is never replaced silently and never deleted. To migrate to the ModForge Loader, type <code>{auto.confirmWord}</code>: the old file is backed up, the backup is checked and test-restored, and only then is it replaced. Leave this empty to install only the runtime and keep your current loader.</p>
            <label>Confirmation word <input value={typed} onChange={(e) => setTyped(e.target.value)} aria-label="Confirmation word" style={{ marginLeft: 8 }} /></label>
          </div>
        )}
      </>}
      {auto.warnings.length > 0 && <ul className="small" style={{ color: "var(--warn, #e0a030)" }}>{auto.warnings.map((x) => <li key={x}>{x}</li>)}</ul>}
      <div style={{ display: "flex", gap: 8, marginTop: 8 }}>
        {auto.blocked && auto.needsAdmin && !s.elevated && <Button variant="primary" disabled={busy} onClick={() => wrap(async () => { await runtime.restartElevated(); })}>Restart as administrator</Button>}
        {!auto.blocked && <Button variant="primary" disabled={busy} onClick={approveAuto}>Approve and {auto.needsMigrationApproval && typed === auto.confirmWord ? "migrate and install" : "install"}</Button>}
        <Button onClick={() => setAuto(null)}>{auto.blocked ? "Close" : "Cancel"}</Button>
      </div>
    </Panel>
  );
  const verPanel = ver && (
    <Panel title="Verification" aside={<Pill tone={ver.every((v) => v.status === "ok" || v.status === "other") ? "ok" : "warn"}>{ver.every((v) => v.status === "ok" || v.status === "other") ? "Verified" : "Needs attention"}</Pill>}>
      {ver.map((v) => <Row key={v.name} k={v.name}><Pill tone={v.status === "ok" ? "ok" : v.status === "other" ? undefined : "warn"}>{v.status === "older" ? "update available" : v.status}</Pill> <span className="faint small">{v.detail}</span></Row>)}
    </Panel>
  );
  const mainButton = (
    <div className="rc-act-row">
      <button type="button" className="rc-act primary" disabled={act.disabled} onClick={reviewAuto}><RIcon name={s.autoUpToDate ? "checkCircle" : "download"} size={19} />{act.label}</button>
      <div className="d">{act.why ?? (s.autoUpToDate ? "The ModForge Loader and Core Runtime in the game folder match this version." : "Installs or updates the ModForge Loader and Core Runtime together. You review the plan first; a failure rolls everything back.")}</div>
    </div>
  );

  return (
    <div className="page rc-page">
      <header className="rc-head">
        <div className="rc-head-l"><span className="rc-bar" /><div><h1>Runtime Centre</h1><p>Install and check the ModForge Loader and Core Runtime for GTA V Legacy.</p></div></div>
        <span className="rc-exp"><RIcon name="flask" size={18} /> Experimental</span>
      </header>

      <div className="rc-tabs" role="tablist" aria-label="Runtime Centre sections">
        {TABS.map((t) => <button key={t.id} type="button" role="tab" aria-selected={tab === t.id} className={`rc-tab ${tab === t.id ? "on" : ""}`} onClick={() => setTab(t.id)}>{t.label}</button>)}
      </div>

      {tab === "overview" && <>
        <div className={`rc-banner ${head.tone}`} role="status" style={{ marginTop: 14 }}>
          <RIcon name={head.tone === "ok" ? "checkCircle" : head.tone === "bad" ? "xCircle" : "warn"} size={20} /> {head.text}
        </div>
        <div className="rc-tiles" style={{ marginTop: 14 }}>
          <Tile icon="gamepad" title="Game" sub={gameFound ? "GTA V Legacy" : "Not found"} tone={gameFound ? "ok" : "warn"} />
          <Tile icon="link" title="ModForge Loader" sub={s.loader ? KIND_LABEL[s.loader.current].replace(" (experimental)", "") : "Unknown"} tone={s.loader?.current === "modforge" ? "ok" : "warn"} />
          <Tile icon="chip" title="Core Runtime" sub={!ins || ins.runtime === "missing" ? "Not installed" : ins.runtime === "current" ? `v${b?.version ?? "?"}` : "Update available"} tone={ins?.runtime === "current" ? "ok" : "warn"} />
          <Tile icon="monitor" title="Inside GTA V" sub={connected ? (s.loaded?.kind === "loadedCurrent" ? `Verified v${s.loadedIdentity?.version}` : "Connected, needs attention") : running ? "Not connected" : "Game not running"} tone={s.loaded?.kind === "loadedCurrent" ? "ok" : connected || running ? "bad" : "warn"} />
        </div>
        <div className="rc-stack">
          {live?.recovery && <div className="rc-banner bad" role="alert"><RIcon name="xCircle" size={20} /> The in-game menu switched itself off: {recoveryTitle(live.recovery.reason)}. See the Recovery tab.</div>}
          {fullscreen && <div className="rc-banner warn"><RIcon name="warn" size={20} /> GTA V is set to exclusive fullscreen. The in-game menu cannot be drawn over it and may blank or minimise the game. Switch GTA V to Borderless (Settings, Graphics).</div>}
          <section className="rc-card">
            <h2>Install or update</h2>
            <p className="rc-sub">One action for both components. It detects what is missing, outdated or damaged and updates them together.</p>
            <div className="rc-acts" style={{ marginTop: 10 }}>{mainButton}</div>
            <div className="rc-banner" style={{ marginTop: 12 }}><RIcon name="warn" size={20} /> Close the game before changing files. Your settings, other mods and earlier backups are never touched, and a failed change is rolled back.</div>
          </section>
          {reviewPanel}{verPanel}
          {plan && null}
        </div>
      </>}

      {tab === "components" && (
        <section className="rc-card" style={{ marginTop: 14 }}>
          <h2>Components</h2>
          <p className="rc-sub">ModForge uses only its own loader. A loader from anyone else is never replaced without your typed approval and a verified backup.</p>
          <div className="rc-table">
            <div className="rc-tr"><span>Component</span><span>Details</span><span style={{ justifySelf: "end", paddingRight: 30 }}>Status</span></div>
            {componentRows(s).map((r) => <div className="rc-tr" key={r.name}><b>{r.name}</b><span className="dd">{r.detail}</span><span className={`rc-st ${r.tone === "plain" ? "" : r.tone}`}>{r.status}</span></div>)}
          </div>
          <p className="faint small" style={{ marginTop: 10 }}>The in-game menu is display-only for now: every entry that would change the game stays disabled until native access is verified in a real game. Story Mode only.</p>
        </section>
      )}

      {tab === "updates" && <div className="rc-stack">
        <section className="rc-card">
          <h2>Versions</h2>
          <p className="rc-sub">What this app bundles, what is installed, and what is actually running inside GTA V.</p>
          {versionRows(s).map((r) => <Row key={r.what} k={r.what}><Pill tone={pill(r.tone)}>{r.value}</Pill></Row>)}
          {s.loaded && <p className="small" style={{ marginTop: 10 }}>{s.loadedText}</p>}
          <div className="rc-acts" style={{ marginTop: 12 }}>{mainButton}</div>
          <p className="faint small">When ModForge itself updates, it does not change the game folder. Come back here and use the button above, with GTA V closed, then start the game again to load the new version.</p>
        </section>
        {reviewPanel}{verPanel}
      </div>}

      {tab === "recovery" && <div className="rc-stack">
        {live?.recovery && (
          <section className="rc-card" aria-label="Overlay recovery">
            <h2>In-game menu switched itself off</h2>
            <p className="rc-sub">{recoveryTitle(live.recovery.reason)}</p>
            <p className="small">{live.recovery.detail}</p>
            {live.status?.runtimeVersion && <p className="faint small">Runtime v{live.status.runtimeVersion}{live.recovery.input ? `, input ${live.recovery.input}` : ""}.</p>}
            <div className="rc-acts"><Button variant="primary" disabled={busy} onClick={() => wrap(async () => { await liveGame.clearRecovery(); notify("ok", "The in-game menu is re-enabled. It starts working again within a second of the game being open."); await refresh(); })}>Re-enable the in-game menu</Button></div>
          </section>
        )}
        <section className="rc-card">
          <h2>Repair</h2>
          <p className="rc-sub">Fix a damaged or changed install, or step back to a safe state.</p>
          <div className="rc-acts">
            <Act primary icon="checkCircle" label="Verify installation" desc="Check that every file is present and matches this version." disabled={busy || !s.gameFolder || !b} onClick={() => wrap(async () => { setAuto(null); setPlan(null); setVer(await runtime.verify()); })} />
            <Act icon="wrench" label="Repair runtime file" desc="Replace the runtime file with the bundled copy (the old one is backed up)." disabled={busy || running || !ins || ins.runtime === "missing" || ins.runtime === "current"} onClick={() => askPlan("repair")} />
            <Act icon="refresh" label="Restore the previous loader" desc={li?.status?.lastSwitch ? "Put back the loader ModForge replaced (from its verified backup)." : "Nothing to restore: ModForge has not replaced a loader."} disabled={busy || running || !li?.status?.lastSwitch} onClick={() => wrap(async () => { notify("ok", await loader.restore()); await refresh(); })} />
            <Act icon="trash" label="Uninstall the runtime" desc="Remove the runtime file from the game folder. The loader and other mods stay." disabled={busy || running || !ins || ins.runtime === "missing" || ins.runtime === "foreign" || ins.runtime === "modified"} onClick={() => askPlan("uninstall")} />
          </div>
        </section>
        {plan && (
          <Panel title={`${LABEL[plan.action]} runtime: review`} aside={plan.blocked ? <Pill tone="bad">Cannot proceed</Pill> : <Pill tone="warn">Needs your approval</Pill>}>
            {plan.blocked ? <p>{plan.blocked}</p> : <><p className="faint small">ModForge will:</p><ul>{plan.steps.map((x) => <li key={x}>{x}</li>)}</ul>{plan.backups.length > 0 && <p className="small">Backed up first: {plan.backups.join(", ")}</p>}</>}
            {plan.warnings.length > 0 && <ul className="small" style={{ color: "var(--warn, #e0a030)" }}>{plan.warnings.map((x) => <li key={x}>{x}</li>)}</ul>}
            <div style={{ display: "flex", gap: 8, marginTop: 8 }}>{!plan.blocked && <Button variant="primary" disabled={busy} onClick={approvePlan}>Approve and {LABEL[plan.action].toLowerCase()}</Button>}<Button onClick={() => setPlan(null)}>{plan.blocked ? "Close" : "Cancel"}</Button></div>
          </Panel>
        )}
        {verPanel}
        <section className="rc-card">
          <h2>Safe mode</h2>
          <p className="rc-sub">Use this to rule the loader out if GTA V will not start or crashes. It applies to the next game start.</p>
          <div className="rc-acts">
            {SAFE_MODES.map((m) => <Button key={m.label} small variant={(li?.safeFlag ?? null) === m.id ? "primary" : "default"} disabled={busy} onClick={() => wrap(async () => { await loader.setSafeMode(m.id); await refresh(); })} title={m.desc}>{m.label}</Button>)}
            <Button small variant="quiet" disabled={busy} onClick={() => wrap(async () => { const n = await loader.resetCrashHistory(); notify("ok", n ? `Cleared ${n} earlier unclean launch record(s).` : "No crash history to clear."); })}>Clear crash history</Button>
            <Button small disabled={busy || !connected} onClick={() => wrap(async () => { await runtime.safeMode(!st?.safeMode); await refresh(); })}>{st?.safeMode ? "Disable runtime safe mode" : "Enable runtime safe mode"}</Button>
          </div>
          <p className="faint small" style={{ marginTop: 8 }}>{li?.safeFlag ? `Set to ${li.safeFlag} for the next start.` : "Off. The loader also steps back by itself after repeated crashes."} No loader can promise it will never crash GTA V. The ModForge Loader never touches anti-cheat: if BattlEye is present it loads nothing.</p>
        </section>
      </div>}

      {tab === "advanced" && <div className="rc-adv" style={{ marginTop: 14 }}>
        <Panel title="Package" aside={b ? <Pill tone="ok">Bundled</Pill> : <Pill tone="bad">Missing</Pill>}>
          {b ? <>
            <Row k="Bundled runtime version">{b.version} (matches this app)</Row>
            <Row k="Runtime hash (SHA-256)">{b.asiSha256.slice(0, 20)}…</Row>
            <Row k="ModForge Loader (experimental)">v{b.loaderVersion ?? "?"}</Row>
            {b.loaderSha256 && <Row k="Loader hash (SHA-256)">{b.loaderSha256.slice(0, 20)}…</Row>}
            <Row k="Supports">GTA V {b.editions.join(", ")}, Story Mode only</Row>
            <Row k="Verified game builds">{b.knownBuilds === 0 ? "None yet (writes stay off)" : b.knownBuilds}</Row>
            <Row k="Native editing">{b.nativeAccess ? "Available" : "Not available in this build"}</Row>
          </> : <p className="faint">{s.bundleError ?? "This build does not include the runtime."}</p>}
        </Panel>
        <Panel title="Game and installation">
          <Row k="GTA V Legacy folder">{s.gameFolder ?? "Not found. Add it under Games."}</Row>
          <Row k="Game process">{s.gameRunning ?? "Not running"}</Row>
          <Row k="ModForge permissions">{s.elevated ? "Running as administrator" : "Standard permissions (asks for administrator only if the game folder needs it)"}</Row>
          {ins && <>
            <Row k="Runtime in game folder">{ins.runtime}{ins.installedVersion ? ` (record: v${ins.installedVersion})` : ""}</Row>
            <Row k="Loader (dinput8.dll)">{KIND_LABEL[ins.loader]}</Row>
            {ins.otherProxies.length > 0 && <Row k="Other proxy DLLs">{ins.otherProxies.join(", ")}</Row>}
            {ins.existingMods.length > 0 && <Row k="Existing mods (untouched)">{ins.existingMods.join(", ")}</Row>}
            {ins.staleTempFiles.length > 0 && <Row k="Leftover install files">{ins.staleTempFiles.join(", ")}</Row>}
          </>}
          <Row k="Connection"><Pill tone={connected ? "ok" : s.connection === "error" ? "bad" : s.connection === "noRuntime" ? "warn" : undefined}>{connected ? "Connected" : s.connection === "gameNotRunning" ? "GTA V is not running" : s.connection === "noRuntime" ? "Runtime not installed" : "Not connected"}</Pill> {s.connectionDetail && <span className="faint small">{s.connectionDetail}</span>}</Row>
          {s.loadedIdentity && <Row k="Running runtime">v{s.loadedIdentity.version} · {s.loadedIdentity.sha256.slice(0, 16)}… · overlay build: {s.loadedIdentity.overlayBuild}</Row>}
          {s.lastSession && <Row k="Last session loaded">v{s.lastSession.version} · {s.lastSession.sha256.slice(0, 16)}…</Row>}
          {st && <>
            <Row k="Edition (from file name)">{st.info.edition}</Row>
            <Row k="Story Mode confirmed">{st.info.storyVerified ? "Yes" : "No (not confirmable in this build)"}</Row>
            <Row k="Anti-cheat module seen (heuristic)">{st.info.battleyeActive ? "Yes" : "No"}</Row>
            <Row k="Compatibility"><Pill tone={verdict?.kind === "supported" ? "ok" : verdict?.kind === "blocked" ? "bad" : "warn"}>{verdict?.kind === "supported" ? "Supported" : verdict?.kind === "blocked" ? "Blocked" : "Read-only"}</Pill><div className="faint small">{verdict?.reason}</div></Row>
          </>}
        </Panel>
        <Panel title="Loader">
          <Row k="Last game start">{li ? lastRunSummary(li.lastRun).text : "Unknown"}</Row>
          {li && li.logTail.length > 0 && <details><summary>Loader log (last {li.logTail.length} lines)</summary><pre style={{ whiteSpace: "pre-wrap", fontSize: 12 }}>{li.logTail.join("\n")}</pre></details>}
        </Panel>
        <Panel title="In-game menu rendering" aside={live?.status ? <Pill tone={live.status.overlay === "ok" ? "ok" : live.status.overlay === "recovered-off" || live.status.overlay === "failed" ? "bad" : "warn"}>{live.status.overlay}</Pill> : <Pill>No data yet</Pill>}>
          {live?.status ? <>
            <Row k="Runtime / overlay build">v{live.status.runtimeVersion ?? "older than 0.4.27"} · {live.status.overlayBuild ?? "(not reported: an older overlay)"}</Row>
            <Row k="Input mode in use">{live.status.input}</Row>
            <Row k="Renders (avg / max)">{live.status.renders} · {live.status.avgRenderMs} ms / {live.status.maxRenderMs} ms</Row>
            <Row k="Display mode (GTA V settings)">{live.display.mode}{live.display.raw !== undefined ? ` (raw ${live.display.raw})` : ""}</Row>
            {live.status.error && <Row k="Last error">{live.status.error}</Row>}
            {live.status.gameWindowInfo && <details><summary>Game window as seen when the menu opened</summary><pre style={{ whiteSpace: "pre-wrap", fontSize: 12 }}>{JSON.stringify({ before: live.status.gameWindowInfo, after: live.status.lastOpen }, null, 2)}</pre></details>}
          </> : <p className="faint">Nothing yet. Open the menu once in a game with the runtime installed.</p>}
          {live && <p className="faint small">{live.display.advice}</p>}
        </Panel>
        <Panel title="Diagnostics and logs" aside={<span className="faint small">{s.logPath}</span>}>
          {[...s.diagnostics, ...s.logTail].length === 0 ? <p className="faint">Nothing logged yet. Start GTA V with the runtime installed.</p> : <pre style={{ maxHeight: 280, overflow: "auto", fontSize: 12, whiteSpace: "pre-wrap" }}>{[...s.diagnostics, ...s.logTail].join("\n")}</pre>}
          <div style={{ display: "flex", gap: 8, flexWrap: "wrap", marginTop: 12 }}>
            <Button onClick={() => runtime.openLogs().catch((e) => notify("error", msg(e)))}>Open runtime logs</Button>
            <Button disabled={busy} onClick={() => wrap(async () => { const p = await runtime.exportDiagnostics(); notify("ok", `Diagnostics saved: ${p}`); })}>Export diagnostics</Button>
          </div>
          <p className="faint small" style={{ marginTop: 8 }}>The export includes the install state, the loaded runtime's identity, loader and overlay logs, with your user and folder names replaced by placeholders. It is not sent anywhere automatically.</p>
        </Panel>
      </div>}
    </div>
  );
}
