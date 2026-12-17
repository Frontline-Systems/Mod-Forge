import { useEffect, useState, type ReactNode } from "react";
import { Link } from "react-router-dom";
import { api, installer, studio, type Preflight, type StudioContext, type UninstallPlan } from "../../lib/api";
import { bytes, plural } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { Button, Dialog, Empty, ErrorBanner, PageHead, Panel, Pill, Progress as Bar } from "../../components/ui";
import { msg, phaseText, useProgress } from "../studio/shared";

/** Every Phase 4 module works on one game installation. This picks it and loads its context. */
export function InstallationFrame({ title, lede, children }: { title: string; lede: string; children: (ctx: StudioContext, refresh: () => Promise<void>) => ReactNode }) {
  const { data: games, error } = useLoad(api.listGames);
  const [instId, setInstId] = useState<number | null>(null);
  const [ctx, setCtx] = useState<StudioContext | null>(null);
  const [ctxError, setCtxError] = useState<string | null>(null);
  const options = (games ?? []).flatMap((g) => g.installations.map((i) => ({ i, name: g.name })));
  useEffect(() => {
    if (instId === null && options.length) setInstId((options.find((o) => o.i.validated) ?? options[0]).i.id);
  }, [options, instId]);
  async function refresh() {
    if (instId === null) return;
    try { setCtx(await studio.context(instId)); setCtxError(null); } catch (e) { setCtx(null); setCtxError(msg(e)); }
  }
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => { void refresh(); }, [instId]);

  const head = <PageHead title={title} lede={lede} />;
  if (error) return <div className="page">{head}<ErrorBanner message={error} /></div>;
  if (!games) return <div className="page">{head}</div>;
  if (options.length === 0) {
    return <div className="page">{head}<Panel><Empty title="No game folders recorded">Add or scan for a game in the <Link to="/library" style={{ color: "var(--ember-hot)" }}>Game Library</Link> first.</Empty></Panel></div>;
  }
  return (
    <div className="page">
      {head}
      <Panel>
        <div className="row" style={{ flexWrap: "wrap", gap: 14, alignItems: "flex-end" }}>
          <div className="field" style={{ flex: "1 1 360px", maxWidth: 560 }}>
            <label htmlFor="inst4">Game installation</label>
            <select id="inst4" className="select" value={instId ?? ""} onChange={(e) => { setInstId(Number(e.target.value)); setCtx(null); }}>
              {options.map((o) => <option key={o.i.id} value={o.i.id}>{o.name}  ({o.i.path})</option>)}
            </select>
          </div>
          {ctx && <div className="row" style={{ paddingBottom: 4 }}>{ctx.validation.valid ? <Pill tone="ok">Folder validated</Pill> : <Pill tone="bad">Folder not valid</Pill>}
            {ctx.capabilities.find((c) => c.id === "mod_install")?.support === "experimental" ? <Pill tone="warn">Installing: experimental</Pill> : <Pill>Installing: not supported yet</Pill>}</div>}
        </div>
        {ctxError && <div style={{ marginTop: 12 }}><ErrorBanner message={ctxError} /></div>}
        {ctx && !ctx.validation.valid && <div className="banner warn" style={{ marginTop: 12 }}>This folder no longer matches {ctx.game.name}. Re-check it in the Game Library.</div>}
      </Panel>
      {ctx && ctx.validation.valid && <div className="stack">{children(ctx, refresh)}</div>}
    </div>
  );
}

export const gameName = (id: string) => ({ "gta5-legacy": "GTA V Legacy", "gta5-enhanced": "GTA V Enhanced", rdr2: "Red Dead Redemption 2", fivem: "FiveM" } as Record<string, string>)[id] ?? id;

const lvl = { ok: "ok", warn: "warn", block: "bad" } as const;
export function CompatList({ items }: { items: { level: "ok" | "warn" | "block"; text: string }[] }) {
  return <div className="stack" style={{ gap: 6 }}>{items.map((c, i) => <div key={i} className="row" style={{ alignItems: "flex-start" }}><Pill tone={lvl[c.level]}>{c.level === "ok" ? "OK" : c.level === "warn" ? "Warning" : "Blocked"}</Pill><span>{c.text}</span></div>)}</div>;
}

export function DepList({ deps }: { deps: import("../../lib/api").DepStatus[] }) {
  if (deps.length === 0) return <div className="muted">This mod declares no requirements.</div>;
  const text = { satisfied: "Met", "too-old": "Too old", "not-installed": "Not installed", missing: "Missing" };
  return <div className="stack" style={{ gap: 6 }}>{deps.map((d) => (
    <div key={d.name} className="row" style={{ alignItems: "flex-start" }}>
      <Pill tone={d.state === "satisfied" ? "ok" : d.optional ? "plain" : "bad"}>{text[d.state]}</Pill>
      <span>{d.name}{d.minVersion && ` ${d.minVersion}+`}{d.optional && " (optional)"}{d.found && <span className="faint"> found: {d.found.name} {d.found.version ?? ""}</span>}</span>
    </div>))}</div>;
}

export function ConflictCard({ c }: { c: import("../../lib/api").Conflict }) {
  return (
    <div className="list-row" style={{ display: "block" }}>
      <div className="row" style={{ flexWrap: "wrap" }}><Pill tone={c.severity === "blocking" ? "bad" : "warn"}>{c.severity === "blocking" ? "Blocking" : "Warning"}</Pill><strong>{c.title}</strong></div>
      <div className="muted">{c.detail}</div>
      {c.files.length > 0 && <div className="mono-sm" style={{ marginTop: 6 }}>{c.files.slice(0, 6).join(", ")}{c.files.length > 6 || c.moreFiles > 0 ? ` and ${c.files.length - 6 + c.moreFiles} more` : ""}</div>}
      {c.resolutions.length > 0 && <ul className="small" style={{ margin: "8px 0 0 18px" }}>{c.resolutions.map((r) => <li key={r}>{r}</li>)}</ul>}
    </div>
  );
}

/** The installation preview and the confirmed install. */
export function InstallDialog({ modId, installationId, onClose, onDone }: { modId: string; installationId: number; onClose: () => void; onDone: () => void }) {
  const { notify } = useApp();
  const [pf, setPf] = useState<Preflight | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [ack, setAck] = useState(false);
  const [busy, setBusy] = useState(false);
  const { p, track } = useProgress();
  useEffect(() => { installer.preflight(modId, installationId).then(setPf).catch((e) => setErr(msg(e))); }, [modId, installationId]);
  async function go() {
    if (!pf?.planId) return;
    setBusy(true);
    try {
      const r = await track(() => installer.install(pf.planId!));
      notify("ok", `${pf.name} installed: ${r.created} created, ${r.replaced} replaced.`);
      onDone();
    } catch (e) { notify("error", msg(e)); } finally { setBusy(false); onClose(); }
  }
  const v = pf?.install;
  return (
    <Dialog title={pf ? `Install ${pf.name}${pf.version ? ` ${pf.version}` : ""}` : "Install"} onClose={busy ? () => undefined : onClose}
      actions={<><Button variant="quiet" disabled={busy} onClick={onClose}>Cancel</Button>
        <Button variant="primary" disabled={!pf?.canInstall || !ack || busy} onClick={go}>{busy ? "Installing…" : "Install"}</Button></>}>
      {err && <ErrorBanner message={err} />}
      {!pf && !err && <div className="muted">Checking…</div>}
      {pf && (
        <div className="stack" style={{ gap: 14 }}>
          {pf.blockers.length > 0 && <div className="banner">{pf.blockers.map((b) => <div key={b}>{b}</div>)}<div style={{ marginTop: 6 }}>Nothing was changed.</div></div>}
          <section><h3 style={{ margin: "0 0 6px" }}>Compatibility</h3><CompatList items={pf.compat.items} /></section>
          <section><h3 style={{ margin: "0 0 6px" }}>Requirements</h3><DepList deps={pf.deps} /></section>
          {pf.conflicts.length > 0 && <section><h3 style={{ margin: "0 0 6px" }}>Conflicts</h3>{pf.conflicts.map((c) => <ConflictCard key={c.id} c={c} />)}</section>}
          {pf.packageWarnings.length > 0 && <section><h3 style={{ margin: "0 0 6px" }}>Package warnings</h3>{pf.packageWarnings.map((w) => <div key={w} className="banner warn">{w.split(":").slice(2).join(":")}</div>)}</section>}
          {v && (
            <section>
              <h3 style={{ margin: "0 0 6px" }}>Files</h3>
              <div><strong>{v.create}</strong> installed, <strong>{v.replace}</strong> replaced, {v.same} already identical ({bytes(pf.requiredBytes)} to write{v.freeSpace != null && `, ${bytes(v.freeSpace)} free`}).</div>
              {pf.backupFiles > 0 && <div className="banner warn" style={{ marginTop: 8 }}>{plural(pf.backupFiles, "existing file")} will be replaced. Their current versions are saved in a verified safety backup first, so uninstalling puts them back.</div>}
              {pf.newFolders.length > 0 && <div className="faint small" style={{ marginTop: 8 }}>New folders: {pf.newFolders.length}</div>}
              <table className="files"><tbody>{v.items.map((i) => (
                <tr key={i.rel}><td style={{ width: 80 }}><Pill tone={i.action === "blocked" ? "bad" : i.action === "replace" ? "warn" : i.action === "create" ? "ok" : "plain"}>{i.action === "create" ? "New" : i.action === "replace" ? "Replace" : i.action === "blocked" ? "Blocked" : "Same"}</Pill></td>
                  <td className="mono" style={{ textAlign: "left", color: "var(--text)" }}>{i.rel}</td></tr>))}</tbody></table>
              {v.more > 0 && <div className="faint small">And {v.more} more files not shown.</div>}
            </section>
          )}
          {pf.canInstall && <label className="row" style={{ cursor: "pointer" }}><input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} /><span>I have reviewed this and want to install this mod.</span></label>}
          {busy && p && <div><div className="row-between small muted" style={{ marginBottom: 6 }}><span>{phaseText[p.phase]}</span><span>{p.doneFiles} of {p.totalFiles}</span></div><Bar done={p.doneBytes} total={p.totalBytes} /></div>}
        </div>
      )}
    </Dialog>
  );
}

const actionText = { remove: "Will be removed", "restore-original": "Original will be restored", "leave-modified": "Changed since install. Left alone", "already-gone": "Already gone" };
export function UninstallDialog({ modId, name, onClose, onDone }: { modId: string; name: string; onClose: () => void; onDone: () => void }) {
  const { notify } = useApp();
  const [view, setView] = useState<{ plan: UninstallPlan; neededBy: string[] } | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [ack, setAck] = useState(false);
  const [busy, setBusy] = useState(false);
  useEffect(() => { installer.uninstallPlan(modId).then(setView).catch((e) => setErr(msg(e))); }, [modId]);
  async function go() {
    if (!view) return;
    setBusy(true);
    try { const r = await installer.uninstall(view.plan.id); notify(r.failed.length ? "error" : "ok", `${name} uninstalled: ${r.removed} removed, ${r.restored} original${r.restored === 1 ? "" : "s"} restored.`); onDone(); }
    catch (e) { notify("error", msg(e)); } finally { setBusy(false); onClose(); }
  }
  const blocked = (view?.neededBy.length ?? 0) > 0;
  return (
    <Dialog title={`Uninstall ${name}`} onClose={busy ? () => undefined : onClose}
      actions={<><Button variant="quiet" onClick={onClose} disabled={busy}>Cancel</Button><Button variant="primary" disabled={!view || !ack || busy || blocked} onClick={go}>{busy ? "Working…" : "Uninstall"}</Button></>}>
      {err && <ErrorBanner message={err} />}
      {view && (
        <div className="stack" style={{ gap: 12 }}>
          {blocked && <div className="banner">Other installed mods need this one: {view.neededBy.join(", ")}. Uninstall them first.</div>}
          <div className="muted">Only files ModForge installed for this mod are touched, and only while they still match what ModForge wrote. Anything you changed is left as it is. The mod stays in your library.</div>
          <table className="files"><tbody>{view.plan.items.map((i) => <tr key={i.rel}><td className="mono" style={{ textAlign: "left", color: "var(--text)" }}>{i.rel}</td><td>{actionText[i.action]}</td></tr>)}</tbody></table>
          <label className="row" style={{ cursor: "pointer" }}><input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} /><span>I have reviewed this and want to uninstall this mod.</span></label>
        </div>
      )}
    </Dialog>
  );
}
