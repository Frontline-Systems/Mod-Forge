import { useCallback, useEffect, useState } from "react";
import { runtime, type RuntimeAction, type RuntimePlan, type RuntimeStatus, type RuntimeVerifyItem } from "../../lib/api";
import { useApp } from "../../app/AppContext";
import { Button, Panel, Pill } from "../../components/ui";
import { RIcon, type RIconName } from "./RuntimeIcons";
import { LoaderChoice } from "./LoaderChoice";
import "./runtime.css";

const msg = (e: unknown) => (e && typeof e === "object" && "message" in e ? String((e as { message: unknown }).message) : String(e));
const Row = ({ k, children }: { k: string; children: React.ReactNode }) => (
  <div style={{ display: "flex", justifyContent: "space-between", gap: 16, padding: "6px 0", borderBottom: "1px solid var(--line, #2a2a32)" }}>
    <span className="faint">{k}</span><span style={{ textAlign: "right" }}>{children}</span>
  </div>
);
const LABEL: Record<RuntimeAction, string> = { install: "Install", update: "Update", repair: "Repair", uninstall: "Uninstall" };
const FILE_STATE = { missing: "Not installed", current: "Installed, matches this version", olderOurs: "Installed (older version)", modified: "Installed but changed", foreign: "A different file with our name is present" } as const;
type Tone = "ok" | "warn" | "bad";
const STATUS_ICON: Record<Tone, RIconName> = { ok: "checkCircle", warn: "minusCircle", bad: "xCircle" };

function Tile({ icon, title, sub, tone }: { icon: RIconName; title: string; sub: string; tone: Tone }) {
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

/** Runtime Centre. Everything that changes the game folder goes through a plan the user approves first. */
export function RuntimeCentre() {
  const { notify } = useApp();
  const [s, setS] = useState<RuntimeStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [plan, setPlan] = useState<RuntimePlan | null>(null);
  const [ver, setVer] = useState<RuntimeVerifyItem[] | null>(null);
  const [notices, setNotices] = useState<string | null>(null);
  const [adv, setAdv] = useState(false);
  const [help, setHelp] = useState(false);
  const refresh = useCallback(async () => { try { setS(await runtime.status()); } catch (e) { notify("error", msg(e)); } }, [notify]);
  useEffect(() => { refresh(); const t = setInterval(refresh, 5000); return () => clearInterval(t); }, [refresh]);

  const wrap = async (f: () => Promise<void>) => { setBusy(true); try { await f(); } catch (e) { notify("error", msg(e)); } finally { setBusy(false); } };
  const ask = (a: RuntimeAction) => wrap(async () => { setVer(null); setPlan(await runtime.plan(a)); });
  const approve = () => plan && wrap(async () => { const r = await runtime.apply(plan.action); setPlan(null); notify("ok", r); setVer(await runtime.verify().catch(() => null)); await refresh(); });
  const verify = () => wrap(async () => { setPlan(null); setVer(await runtime.verify()); });

  if (!s) return <div className="page rc-page"><header className="rc-head"><div className="rc-head-l"><span className="rc-bar" /><div><h1>Runtime Centre</h1><p>Loading…</p></div></div></header></div>;
  const st = s.status, verdict = st?.verdict, ins = s.inspection, b = s.bundle;
  const running = !!s.gameRunning;
  const connected = s.connection === "connected";
  const gameFound = !!s.gameFolder && ins?.edition === "legacy";
  const installedOk = ins?.runtime === "current" && ins.loader !== "missing";
  const can = (a: RuntimeAction) => !busy && !!s.gameFolder && !!b && !running && (
    a === "install" ? ins?.runtime === "missing" || ins?.runtime === "foreign" || ins?.runtime === "modified"
    : a === "update" ? s.updateAvailable
    : a === "repair" ? !!ins && ins.runtime !== "missing"
    : !!ins && (ins.runtime === "current" || ins.runtime === "olderOurs"));
  const diag = [...s.diagnostics, ...s.logTail];

  const connTile: [Tone, string] = connected ? ["ok", "Connected"] : s.connection === "gameNotRunning" ? ["warn", "Game not running"] : s.connection === "noRuntime" ? ["warn", "Runtime not installed"] : ["bad", "Not connected"];
  const instTile: [Tone, string] = installedOk ? ["ok", "Verified"] : ins?.runtime === "missing" ? ["warn", "Not installed"] : ["warn", "Needs attention"];
  const runtimeTile: [Tone, string] = !ins || ins.runtime === "missing" ? ["warn", "Not installed"] : [ins.runtime === "current" ? "ok" : "warn", `v${ins.installedVersion ?? b?.version ?? "?"}`];

  const steps = [
    { t: "Find your game", d: gameFound ? "GTA V Legacy detected." : "Add GTA V Legacy under Games first.", done: gameFound },
    { t: "Install and verify the runtime", d: installedOk ? "Both runtime files verified." : "Install the runtime, then verify it.", done: installedOk },
    { t: "Launch Story Mode", d: "Open GTA V Legacy in Story Mode.", done: connected || running },
    { t: "Check connection", d: connected ? "Connected to the runtime." : "Return here to see the connection status.", done: connected },
  ];
  const activeStep = steps.findIndex((x) => !x.done);

  const compRuntime: [string, string] = !ins || ins.runtime === "missing" ? ["", "Not installed"] : ins.runtime === "current" ? ["ok", "Installed"] : ins.runtime === "olderOurs" ? ["warn", "Update available"] : ["warn", "Changed"];
  const compLoader: [string, string] = !ins ? ["", "Unknown"] : ins.loader === "bundled" ? ["ok", "Installed"] : ins.loader === "other" ? ["", "Another loader"] : b?.loaderBundled ? ["", "Not installed"] : ["warn", "Prerequisite missing"];

  return (
    <div className="page rc-page">
      <header className="rc-head">
        <div className="rc-head-l"><span className="rc-bar" /><div><h1>Runtime Centre</h1><p>Connect ModForge to your supported PC games.</p></div></div>
        <span className="rc-exp"><RIcon name="flask" size={18} /> Experimental</span>
      </header>

      <section className="rc-card rc-what">
        <div className="rc-what-l">
          <h2>What is the runtime?</h2>
          <p>The runtime is a small component that runs inside your game and connects it to ModForge. It currently provides connection and installation diagnostics. Live editing is not available yet.</p>
          <div className="rc-tags">
            <span className="rc-tag"><RIcon name="gamepad" size={18} /> Story Mode only</span>
            <span className="rc-tag"><RIcon name="penOff" size={18} /> Live editing unavailable</span>
          </div>
        </div>
        <div className="rc-diagram" aria-hidden="true">
          <div className="rc-node"><RIcon name="monitor" size={56} stroke={1.4} />ModForge Desktop</div>
          <span className="rc-wire" />
          <div className="rc-node glow"><RIcon name="chip" size={56} stroke={1.4} />Core Runtime</div>
          <span className="rc-wire" />
          <div className="rc-node"><RIcon name="gamepad" size={56} stroke={1.4} />GTA V Legacy</div>
        </div>
      </section>

      <div className="rc-tiles">
        <Tile icon="gamepad" title="Game detected" sub={gameFound ? "GTA V Legacy" : "Not found"} tone={gameFound ? "ok" : "warn"} />
        <Tile icon="chip" title="Runtime installed" sub={runtimeTile[1]} tone={runtimeTile[0]} />
        <Tile icon="link" title="Connection" sub={connTile[1]} tone={connTile[0]} />
        <Tile icon="download" title="Installation" sub={instTile[1]} tone={instTile[0]} />
      </div>

      {plan && (
        <div className="rc-stack">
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
        </div>
      )}

      {ver && (
        <div className="rc-stack">
          <Panel title="Verification" aside={<Pill tone={ver.every((v) => v.status === "ok" || v.status === "other") ? "ok" : "warn"}>{ver.every((v) => v.status === "ok" || v.status === "other") ? "Verified" : "Needs attention"}</Pill>}>
            {ver.map((v) => <Row key={v.name} k={v.name}><Pill tone={v.status === "ok" ? "ok" : v.status === "other" ? "plain" : "warn"}>{v.status}</Pill> <span className="faint small">{v.detail}</span></Row>)}
          </Panel>
        </div>
      )}

      <div className="rc-grid2">
        <section className="rc-card">
          <h2>Getting started</h2>
          <p className="rc-sub">Follow these steps to use ModForge with GTA V Legacy.</p>
          <div className="rc-steps">
            {steps.map((x, i) => (
              <div key={x.t} className={`rc-step ${x.done ? "done" : ""} ${i === activeStep ? "active" : ""}`}>
                <span className="mk">{x.done && <RIcon name="check" size={16} stroke={2.6} />}</span>
                <span><b>{x.t}</b><span>{x.d}</span></span>
              </div>
            ))}
          </div>
        </section>

        <section className="rc-card">
          <h2>Manage runtime</h2>
          <p className="rc-sub">Install, verify, repair or remove the ModForge runtime.</p>
          <div className="rc-acts">
            {can("install") && <Act primary icon="plus" label="Install Runtime" desc="Add the runtime (and the bundled loader if none is present) after you review and approve." onClick={() => ask("install")} />}
            <Act primary={!can("install")} icon="checkCircle" label="Verify Installation" desc="Check that all runtime files are present and match this version." disabled={busy || !s.gameFolder || !b} onClick={verify} />
            <Act icon="wrench" label="Repair" desc="Reinstall or restore the runtime if something isn't working correctly." disabled={!can("repair")} onClick={() => ask("repair")} />
            <Act icon="trash" label="Uninstall" desc="Remove the ModForge runtime from GTA V Legacy." disabled={!can("uninstall")} onClick={() => ask("uninstall")} />
            <Act icon="refresh" label="Update" desc={s.updateAvailable ? "A newer runtime is bundled with this app." : "No update available."} disabled={!can("update")} onClick={() => ask("update")} />
          </div>
          <div className="rc-banner"><RIcon name="warn" size={20} /> Close the game before changing runtime files. Changes require approval and backups.</div>
        </section>
      </div>

      <LoaderChoice />

      <div className="rc-grid2">
        <section className="rc-card">
          <h2>Runtime components</h2>
          <p className="rc-sub">The components installed for GTA V Legacy.</p>
          <div className="rc-table">
            <div className="rc-tr"><span>Component</span><span>Details</span><span style={{ justifySelf: "end", paddingRight: 30 }}>Status</span></div>
            <div className="rc-tr"><b>ModForge ASI Loader</b><span className="dd">First-party component · independent loader · opt-in, experimental (see Loader above)</span><span className="rc-st">Experimental</span></div>
            <div className="rc-tr"><b>ModForge Core Runtime</b><span className="dd">v{ins?.installedVersion ?? b?.version ?? "?"} · First-party component</span><span className={`rc-st ${compRuntime[0]}`}>{compRuntime[1]}</span></div>
            <div className="rc-tr"><b>Ultimate ASI Loader</b><span className="dd">{ins?.loader === "other" ? "Not ModForge's copy · Third-party component" : `v${b?.loaderVersion ?? "?"} · Third-party component (temporary default)`}</span><span className={`rc-st ${compLoader[0]}`}>{compLoader[1]}</span></div>
            {["Native Game API", "In-game Menu", "Script Framework"].map((n) => <div className="rc-tr" key={n}><b>{n}</b><span className="dd">First-party component · planned, not available</span><span className="rc-st">Planned</span></div>)}
          </div>
        </section>

        <section className="rc-card">
          <h2>Need help?</h2>
          <p className="rc-sub">Having trouble with the runtime? Use these tools to diagnose and get support.</p>
          <div className="rc-help">
            <Act icon="book" label="Troubleshooting" desc="Step-by-step solutions for common runtime issues." onClick={() => setHelp(!help)} />
            <Act icon="upload" label="Export diagnostics" desc="Create a diagnostic log to share with support." disabled={busy} onClick={() => wrap(async () => { const p = await runtime.exportDiagnostics(); notify("ok", `Diagnostics saved: ${p}`); })} />
          </div>
        </section>
      </div>

      {help && (
        <section className="rc-card rc-trouble">
          <h2>Troubleshooting</h2>
          <ol>
            <li><b>Install says Windows denied permission.</b> Use "Restart as administrator" in the review panel. Windows shows its normal permission prompt.</li>
            <li><b>Not connecting.</b> Start GTA V Legacy in Story Mode from the Rockstar launcher (not Online) and wait until you are in the world. Connection is checked every few seconds.</li>
            <li><b>The runtime does not load.</b> It needs an ASI loader beside GTA5.exe, and only one. If another loader is present, ModForge leaves it alone and uses it. Rockstar's launcher has its own Story Mode option for BattlEye; ModForge never changes it.</li>
            <li><b>Install, update, repair and uninstall are greyed out.</b> They are unavailable while GTA V is running. Close the game first.</li>
            <li><b>Files look wrong.</b> Use Verify Installation, then Repair. Changed files are backed up first, and a failed change is rolled back.</li>
            <li><b>Still stuck.</b> Use Export diagnostics and send the file to us. It replaces your user and folder names with placeholders and is not sent anywhere automatically.</li>
          </ol>
        </section>
      )}

      <button type="button" className={`rc-adv-head ${adv ? "open" : ""}`} onClick={() => setAdv(!adv)} aria-expanded={adv}>
        <RIcon name="chevron" size={20} /><b>Advanced details &amp; logs</b><span>Versions, file hashes, compatibility and diagnostic logs</span>
      </button>

      {adv && (
        <div className="rc-adv">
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
            <Row k="Connection"><Pill tone={connected ? "ok" : s.connection === "error" ? "bad" : s.connection === "noRuntime" ? "warn" : "plain"}>{connected ? "Connected" : s.connection === "gameNotRunning" ? "GTA V is not running" : s.connection === "noRuntime" ? "Runtime not installed" : "Not connected"}</Pill> {s.connectionDetail && <span className="faint small">{s.connectionDetail}</span>}</Row>
            {st && <>
              <Row k="Edition (from file name)">{st.info.edition}</Row>
              <Row k="Game build fingerprint">{st.info.buildHash ? st.info.buildHash.slice(0, 16) + "…" : "—"}</Row>
              <Row k="Story Mode confirmed">{st.info.storyVerified ? "Yes" : "No (not confirmable in this build)"}</Row>
              <Row k="Anti-cheat module seen (heuristic)">{st.info.battleyeActive ? "Yes" : "No"}</Row>
              <Row k="Compatibility"><Pill tone={verdict?.kind === "supported" ? "ok" : verdict?.kind === "blocked" ? "bad" : "warn"}>{verdict?.kind === "supported" ? "Supported" : verdict?.kind === "blocked" ? "Blocked" : "Read-only"}</Pill><div className="faint small">{verdict?.reason}</div></Row>
              <Row k="Safe mode">{st.safeMode ? "On" : "Off"}</Row>
            </>}
            <div style={{ display: "flex", gap: 8, flexWrap: "wrap", marginTop: 12 }}>
              <Button onClick={() => runtime.openLogs().catch((e) => notify("error", msg(e)))}>Open Runtime Logs</Button>
              <Button disabled={busy || !connected} onClick={() => wrap(async () => { await runtime.safeMode(!st?.safeMode); await refresh(); })}>{st?.safeMode ? "Disable Safe Mode" : "Enable Safe Mode"}</Button>
            </div>
            <p className="faint small" style={{ marginTop: 8 }}>
              Nothing changes until you approve a plan. Files that would be replaced are backed up first, nothing is overwritten silently, and a failed change is rolled back.
              ModForge never replaces an existing ASI loader and never changes anti-cheat settings.
            </p>
          </Panel>

          <Panel title="Diagnostics and logs" aside={<span className="faint small">{s.logPath}</span>}>
            {diag.length === 0 ? <p className="faint">Nothing logged yet. Start GTA V with the runtime installed.</p>
              : <pre style={{ maxHeight: 280, overflow: "auto", fontSize: 12, whiteSpace: "pre-wrap" }}>{diag.join("\n")}</pre>}
          </Panel>
        </div>
      )}
    </div>
  );
}
