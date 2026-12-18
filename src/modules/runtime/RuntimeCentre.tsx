import { useCallback, useEffect, useState } from "react";
import { pickFile, runtime, type RuntimeStatus } from "../../lib/api";
import { useApp } from "../../app/AppContext";
import { Button, PageHead, Panel, Pill } from "../../components/ui";

const msg = (e: unknown) => (e && typeof e === "object" && "message" in e ? String((e as { message: unknown }).message) : String(e));
const Row = ({ k, children }: { k: string; children: React.ReactNode }) => (
  <div style={{ display: "flex", justifyContent: "space-between", gap: 16, padding: "6px 0", borderBottom: "1px solid var(--line, #2a2a32)" }}>
    <span className="faint">{k}</span><span style={{ textAlign: "right" }}>{children}</span>
  </div>
);

/** Minimal Runtime Centre. Deliberately plain until the runtime works inside GTA V. */
export function RuntimeCentre() {
  const { notify } = useApp();
  const [s, setS] = useState<RuntimeStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const refresh = useCallback(async () => { try { setS(await runtime.status()); } catch (e) { notify("error", msg(e)); } }, [notify]);
  useEffect(() => { refresh(); const t = setInterval(refresh, 5000); return () => clearInterval(t); }, [refresh]);

  const act = async (f: () => Promise<string | void>) => { setBusy(true); try { const r = await f(); if (r) notify("ok", r); await refresh(); } catch (e) { notify("error", msg(e)); } finally { setBusy(false); } };
  const install = async () => { const p = await pickFile(); if (p) act(() => runtime.install(p)); };

  if (!s) return <div className="page"><PageHead title="Runtime Centre" lede="Loading…" /></div>;
  const st = s.status;
  const verdict = st?.verdict;
  const conn = { gameNotRunning: ["plain", "GTA V is not running"], noRuntime: ["warn", "Runtime not installed"], connected: ["ok", "Connected"], error: ["bad", "Not connected"] }[s.connection] as ["ok" | "warn" | "bad" | "plain", string];
  const diag = [...s.diagnostics, ...s.logTail];

  return (
    <div className="page">
      <PageHead title="Runtime Centre" lede="Experimental. This build can connect and report; it cannot read or change game values yet." />
      <Panel title="Status" aside={<Pill tone={conn[0]}>{conn[1]}</Pill>}>
        <Row k="GTA V Legacy folder">{s.gameFolder ?? "Not found. Add it under Games."}</Row>
        <Row k="Game process">{s.gameRunning ?? "Not running"}</Row>
        <Row k="ASI loader (dinput8.dll)">{s.gameFolder ? (s.asiLoaderPresent ? "Present" : "Missing: GTA V will not load the runtime") : "—"}</Row>
        <Row k="Runtime file installed">{s.runtimeInstalled ? `Yes (${(s.installedHash ?? "").slice(0, 12)}…)` : "No"}</Row>
        <Row k="This app's runtime version">{s.appRuntimeVersion}</Row>
        <Row k="Connection">{s.connectionDetail || conn[1]}</Row>
        {st && <>
          <Row k="Edition (from file name)">{st.info.edition}</Row>
          <Row k="Game build fingerprint">{st.info.buildHash ? st.info.buildHash.slice(0, 16) + "…" : "—"}</Row>
          <Row k="Story Mode confirmed">{st.info.storyVerified ? "Yes" : "No (not confirmable in this build)"}</Row>
          <Row k="Anti-cheat module seen (heuristic)">{st.info.battleyeActive ? "Yes" : "No"}</Row>
          <Row k="Native access">{st.info.nativesAvailable ? "Available" : "Not available in this build"}</Row>
          <Row k="Compatibility">
            <Pill tone={verdict?.kind === "supported" ? "ok" : verdict?.kind === "blocked" ? "bad" : "warn"}>{verdict?.kind === "supported" ? "Supported" : verdict?.kind === "blocked" ? "Blocked" : "Read-only"}</Pill>
            <div className="faint small">{verdict?.reason}</div>
          </Row>
          <Row k="Safe mode">{st.safeMode ? "On" : "Off"}</Row>
        </>}
      </Panel>

      <Panel title="Controls">
        <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
          <Button disabled={busy || !s.gameFolder} onClick={install}>Install runtime from file…</Button>
          <Button disabled={busy || !s.runtimeInstalled} onClick={() => act(() => runtime.remove())}>Remove runtime</Button>
          <Button disabled={busy || s.connection !== "connected"} onClick={() => act(() => runtime.safeMode(!st?.safeMode))}>{st?.safeMode ? "Turn safe mode off" : "Turn safe mode on"}</Button>
          <Button disabled={busy} onClick={refresh}>Refresh</Button>
        </div>
        <p className="faint small" style={{ marginTop: 8 }}>
          Installing copies one file into the game folder (a previous copy is kept). Removing moves it to the ModForge data folder. Both need GTA V closed.
          ModForge does not install the ASI loader for you yet, and never changes anti-cheat settings.
        </p>
      </Panel>

      <Panel title="Diagnostics and logs" aside={<span className="faint small">{s.logPath}</span>}>
        {diag.length === 0 ? <p className="faint">Nothing logged yet. Start GTA V with the runtime installed.</p>
          : <pre style={{ maxHeight: 280, overflow: "auto", fontSize: 12, whiteSpace: "pre-wrap" }}>{diag.join("\n")}</pre>}
      </Panel>
    </div>
  );
}
