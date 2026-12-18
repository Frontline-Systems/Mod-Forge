import { useCallback, useEffect, useState } from "react";
import { runtime, type RuntimeAction, type RuntimePlan, type RuntimeStatus, type RuntimeVerifyItem } from "../../lib/api";
import { useApp } from "../../app/AppContext";
import { Button, PageHead, Panel, Pill } from "../../components/ui";

const msg = (e: unknown) => (e && typeof e === "object" && "message" in e ? String((e as { message: unknown }).message) : String(e));
const Row = ({ k, children }: { k: string; children: React.ReactNode }) => (
  <div style={{ display: "flex", justifyContent: "space-between", gap: 16, padding: "6px 0", borderBottom: "1px solid var(--line, #2a2a32)" }}>
    <span className="faint">{k}</span><span style={{ textAlign: "right" }}>{children}</span>
  </div>
);
const LABEL: Record<RuntimeAction, string> = { install: "Install", update: "Update", repair: "Repair", uninstall: "Uninstall" };
const FILE_STATE = { missing: "Not installed", current: "Installed, matches this version", olderOurs: "Installed (older version)", modified: "Installed but changed", foreign: "A different file with our name is present" } as const;

/** Runtime Centre. Everything that changes the game folder goes through a plan the user approves first. */
export function RuntimeCentre() {
  const { notify } = useApp();
  const [s, setS] = useState<RuntimeStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [plan, setPlan] = useState<RuntimePlan | null>(null);
  const [ver, setVer] = useState<RuntimeVerifyItem[] | null>(null);
  const [notices, setNotices] = useState<string | null>(null);
  const refresh = useCallback(async () => { try { setS(await runtime.status()); } catch (e) { notify("error", msg(e)); } }, [notify]);
  useEffect(() => { refresh(); const t = setInterval(refresh, 5000); return () => clearInterval(t); }, [refresh]);

  const wrap = async (f: () => Promise<void>) => { setBusy(true); try { await f(); } catch (e) { notify("error", msg(e)); } finally { setBusy(false); } };
  const ask = (a: RuntimeAction) => wrap(async () => { setVer(null); setPlan(await runtime.plan(a)); });
  const approve = () => plan && wrap(async () => { const r = await runtime.apply(plan.action); setPlan(null); notify("ok", r); setVer(await runtime.verify().catch(() => null)); await refresh(); });
  const verify = () => wrap(async () => { setPlan(null); setVer(await runtime.verify()); });

  if (!s) return <div className="page"><PageHead title="Runtime Centre" lede="Loading…" /></div>;
  const st = s.status, verdict = st?.verdict, ins = s.inspection, b = s.bundle;
  const conn = { gameNotRunning: ["plain", "GTA V is not running"], noRuntime: ["warn", "Runtime not installed"], connected: ["ok", "Connected"], error: ["bad", "Not connected"] }[s.connection] as ["ok" | "warn" | "bad" | "plain", string];
  const running = !!s.gameRunning;
  const can = (a: RuntimeAction) => !busy && !!s.gameFolder && !!b && !running && (
    a === "install" ? ins?.runtime === "missing" || ins?.runtime === "foreign" || ins?.runtime === "modified"
    : a === "update" ? s.updateAvailable
    : a === "repair" ? !!ins && ins.runtime !== "missing" && ins.runtime !== "current"
    : !!ins && (ins.runtime === "current" || ins.runtime === "olderOurs"));
  const diag = [...s.diagnostics, ...s.logTail];

  return (
    <div className="page">
      <PageHead title="Runtime Centre" lede="Experimental. The runtime installs and connects; it cannot read or change game values yet." />

      <Panel title="Runtime package" aside={s.updateAvailable ? <Pill tone="warn">Update available</Pill> : b ? <Pill tone="ok">Bundled</Pill> : <Pill tone="bad">Missing</Pill>}>
        {b ? <>
          <Row k="Bundled runtime version">{b.version} (matches this app)</Row>
          <Row k="Integrity hash (SHA-256)">{b.asiSha256.slice(0, 20)}…</Row>
          <Row k="Supports">GTA V {b.editions.join(", ")}, Story Mode only</Row>
          <Row k="Verified game builds">{b.knownBuilds === 0 ? "None yet (writes stay off)" : b.knownBuilds}</Row>
          <Row k="Native editing">{b.nativeAccess ? "Available" : "Not available in this build"}</Row>
          <Row k="ASI loader">{b.loaderBundled
            ? <>Included: Ultimate ASI Loader {b.loaderVersion} ({b.loaderLicence}) <Button variant="quiet" small disabled={busy} onClick={() => wrap(async () => setNotices(notices === null ? await runtime.notices() : null))}>{notices === null ? "View licence and notices" : "Hide notices"}</Button></>
            : "Not included: separate prerequisite"}</Row>
          {b.loaderBundled && b.loaderSha256 && <Row k="Loader integrity hash (SHA-256)">{b.loaderSha256.slice(0, 20)}…</Row>}
        </> : <p className="faint">{s.bundleError ?? "This build does not include the runtime."}</p>}
      </Panel>

      {notices !== null && (
        <Panel title="Third-party licences and notices">
          <pre style={{ maxHeight: 360, overflow: "auto", whiteSpace: "pre-wrap", fontSize: 12, margin: 0 }}>{notices}</pre>
        </Panel>
      )}

      <Panel title="Game and installation">
        <Row k="GTA V Legacy folder">{s.gameFolder ?? "Not found. Add it under Games."}</Row>
        <Row k="Game process">{s.gameRunning ?? "Not running"}</Row>
        <Row k="ModForge permissions">{s.elevated ? "Running as administrator" : "Standard permissions (asks for administrator only if the game folder needs it)"}</Row>
        {ins && ins.staleTempFiles.length > 0 && <Row k="Leftover install files">{ins.staleTempFiles.join(", ")} (removed on the next install, update or repair)</Row>}
        {ins && <>
          <Row k="Runtime in game folder">{FILE_STATE[ins.runtime]}{ins.installedVersion ? ` (v${ins.installedVersion})` : ""}</Row>
          <Row k="ASI loader (dinput8.dll)">{ins.loader === "missing" ? (b?.loaderBundled ? "Not present: ModForge will add its bundled loader when you approve" : "Missing: a separate prerequisite") : ins.loader === "bundled" ? "ModForge's bundled loader" : "Present (not ours, left untouched)"}</Row>
          {ins.otherProxies.length > 0 && <Row k="Other proxy DLLs">{ins.otherProxies.join(", ")}</Row>}
          {ins.existingMods.length > 0 && <Row k="Existing mods (untouched)">{ins.existingMods.join(", ")}</Row>}
        </>}
        <Row k="Connection"><Pill tone={conn[0]}>{conn[1]}</Pill> {s.connectionDetail && <span className="faint small">{s.connectionDetail}</span>}</Row>
        {st && <>
          <Row k="Edition (from file name)">{st.info.edition}</Row>
          <Row k="Game build fingerprint">{st.info.buildHash ? st.info.buildHash.slice(0, 16) + "…" : "—"}</Row>
          <Row k="Story Mode confirmed">{st.info.storyVerified ? "Yes" : "No (not confirmable in this build)"}</Row>
          <Row k="Anti-cheat module seen (heuristic)">{st.info.battleyeActive ? "Yes" : "No"}</Row>
          <Row k="Compatibility"><Pill tone={verdict?.kind === "supported" ? "ok" : verdict?.kind === "blocked" ? "bad" : "warn"}>{verdict?.kind === "supported" ? "Supported" : verdict?.kind === "blocked" ? "Blocked" : "Read-only"}</Pill><div className="faint small">{verdict?.reason}</div></Row>
          <Row k="Safe mode">{st.safeMode ? "On" : "Off"}</Row>
        </>}
      </Panel>

      <Panel title="Controls">
        <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
          {(["install", "update", "repair", "uninstall"] as RuntimeAction[]).map((a) => <Button key={a} variant={a === "install" || a === "update" ? "primary" : "default"} disabled={!can(a)} onClick={() => ask(a)}>{LABEL[a]} Runtime</Button>)}
          <Button disabled={busy || !s.gameFolder || !b} onClick={verify}>Verify Installation</Button>
          <Button onClick={() => runtime.openLogs().catch((e) => notify("error", msg(e)))}>Open Runtime Logs</Button>
          <Button onClick={() => wrap(async () => { const p = await runtime.exportDiagnostics(); notify("ok", `Diagnostics saved: ${p}`); })}>Export diagnostics</Button>
          <Button disabled={busy || s.connection !== "connected"} onClick={() => wrap(async () => { await runtime.safeMode(!st?.safeMode); await refresh(); })}>{st?.safeMode ? "Disable Safe Mode" : "Enable Safe Mode"}</Button>
        </div>
        {running && <p className="faint small" style={{ marginTop: 8 }}>GTA V is running. Install, update, repair and uninstall are unavailable until it is closed.</p>}
        <p className="faint small" style={{ marginTop: 8 }}>
          Nothing changes until you approve a plan. Files that would be replaced are backed up first, nothing is overwritten silently, and a failed change is rolled back.
          ModForge never replaces an existing ASI loader and never changes anti-cheat settings.
        </p>
      </Panel>

      {plan && (
        <Panel title={`${LABEL[plan.action]} Runtime: review`} aside={plan.blocked ? <Pill tone="bad">Cannot proceed</Pill> : <Pill tone="warn">Needs your approval</Pill>}>
          {plan.blocked ? <>
            <p>{plan.blocked}</p>
            {plan.needsAdmin && <p className="small faint">{s.elevated
              ? "ModForge is already running as administrator, so something else is blocking this folder (Windows or another program). Nothing was changed. Use Export diagnostics and send it to us."
              : "This folder needs administrator permission. Restarting ModForge as administrator shows a standard Windows permission prompt. Nothing has been changed."}</p>}
          </> : <>
            <p className="faint small">ModForge will:</p>
            <ul>{plan.steps.map((x) => <li key={x}>{x}</li>)}</ul>
            {plan.backups.length > 0 && <p className="small">Backed up first: {plan.backups.join(", ")}</p>}
          </>}
          {plan.warnings.length > 0 && <ul className="small" style={{ color: "var(--warn, #e0a030)" }}>{plan.warnings.map((x) => <li key={x}>{x}</li>)}</ul>}
          <div style={{ display: "flex", gap: 8, marginTop: 8 }}>
            {plan.blocked && plan.needsAdmin && !s.elevated && <Button variant="primary" disabled={busy} onClick={() => wrap(async () => { await runtime.restartElevated(); })}>Restart as administrator</Button>}
            {!plan.blocked && <Button variant="primary" disabled={busy} onClick={approve}>Approve and {LABEL[plan.action].toLowerCase()}</Button>}
            <Button onClick={() => setPlan(null)}>{plan.blocked ? "Close" : "Cancel"}</Button>
          </div>
        </Panel>
      )}

      {ver && (
        <Panel title="Verification" aside={<Pill tone={ver.every((v) => v.status === "ok" || v.status === "other") ? "ok" : "warn"}>{ver.every((v) => v.status === "ok" || v.status === "other") ? "Verified" : "Needs attention"}</Pill>}>
          {ver.map((v) => <Row key={v.name} k={v.name}><Pill tone={v.status === "ok" ? "ok" : v.status === "other" ? "plain" : "warn"}>{v.status}</Pill> <span className="faint small">{v.detail}</span></Row>)}
        </Panel>
      )}

      <Panel title="Diagnostics and logs" aside={<span className="faint small">{s.logPath}</span>}>
        {diag.length === 0 ? <p className="faint">Nothing logged yet. Start GTA V with the runtime installed.</p>
          : <pre style={{ maxHeight: 280, overflow: "auto", fontSize: 12, whiteSpace: "pre-wrap" }}>{diag.join("\n")}</pre>}
      </Panel>
    </div>
  );
}
