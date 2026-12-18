import { useEffect, useMemo, useRef, useState } from "react";
import { installer, onFilesDropped, pickFile, pickFolder, studio, type AdapterInfo, type Compat, type Suggestion, type DepStatus, type ModDetails, type ModRecord, type PackageReport, type StudioContext, type UpdateOffer, type UpdatePreview } from "../../lib/api";
import { bytes, opLabel, plural, when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { Icon } from "../../components/Icon";
import { Button, Dialog, Empty, ErrorBanner, Panel, Pill, Progress as Bar } from "../../components/ui";
import { msg, useProgress } from "../studio/shared";
import { CompatList, ConflictCard, DepList, InstallDialog, InstallationFrame, UninstallDialog } from "./shared";
import { ModProfiles } from "./ModProfiles";

type Tab = "installer" | "library" | "installed" | "profiles" | "updates" | "compat" | "conflicts" | "history";
const tabs: { id: Tab; label: string }[] = [
  { id: "installer", label: "Installer" }, { id: "library", label: "Mod Library" }, { id: "installed", label: "Installed Mods" }, { id: "profiles", label: "Mod Profiles" },
  { id: "updates", label: "Update Manager" }, { id: "compat", label: "Compatibility Checker" }, { id: "conflicts", label: "Conflict Manager" }, { id: "history", label: "Installation History" },
];

export function ModInstaller() {
  const [tab, setTab] = useState<Tab>("installer");
  return (
    <InstallationFrame title="Mod Installer" lede="Import mod packages, check them, and install them safely. Every change is previewed, confirmed, backed up and recorded.">
      {(ctx, refresh) => (
        <>
          <div className="tabs" role="tablist" style={{ flexWrap: "wrap" }}>
            {tabs.map((t) => <button key={t.id} role="tab" className="tab" aria-selected={tab === t.id} onClick={() => setTab(t.id)}>{t.label}</button>)}
          </div>
          {tab === "installer" && <ImportPanel ctx={ctx} go={() => setTab("library")} />}
          {tab === "library" && <Library ctx={ctx} refresh={refresh} installedOnly={false} />}
          {tab === "installed" && <Library ctx={ctx} refresh={refresh} installedOnly />}
          {tab === "profiles" && <ModProfiles ctx={ctx} refresh={refresh} />}
          {tab === "updates" && <Updates ctx={ctx} />}
          {tab === "compat" && <CompatChecker ctx={ctx} />}
          {tab === "conflicts" && <Conflicts ctx={ctx} />}
          {tab === "history" && <InstallHistory />}
        </>
      )}
    </InstallationFrame>
  );
}

function ReportView({ r }: { r: PackageReport }) {
  const m = r.manifest;
  return (
    <div className="stack" style={{ gap: 10 }}>
      <div className="kv"><span>Package</span><span>{r.fileName} ({r.kind})</span><span>Contents</span><span>{plural(r.fileCount, "file")}, {bytes(r.totalBytes)}</span><span>Package hash</span><span className="mono-sm">{r.packageBlake3.slice(0, 24)}…</span></div>
      {m ? (
        <div className="banner">
          <strong>Declared by the package author, not verified.</strong> {m.name && <>Name: {m.name}. </>}{m.version && <>Version: {m.version}. </>}{m.author && <>Author: {m.author}. </>}
          {m.editions.length > 0 && <>Says it supports: {m.editions.join(", ")}. </>}{m.description && <div className="muted">{m.description}</div>}
          {m.instructions && <div className="muted">Instructions: {m.instructions}</div>}
        </div>
      ) : <div className="banner">No modforge.json in this package, so there is no declared name, version or requirements.</div>}
      {r.layoutNote && <div className="banner warn">{r.layoutNote}</div>}
      {r.warnings.map((w, i) => <div key={i} className={`banner ${w.level === "info" ? "" : "warn"}`}>{w.level === "high" ? "Warning: " : ""}{w.detail}</div>)}
      <table className="files"><tbody>{r.files.slice(0, 40).map((f) => <tr key={f.rel}><td className="mono" style={{ textAlign: "left", color: "var(--text)" }}>{f.rel}</td><td>{bytes(f.size)}</td></tr>)}</tbody></table>
      {r.fileCount > 40 && <div className="faint small">And {r.fileCount - 40} more files.</div>}
    </div>
  );
}

export function ImportPanel({ ctx, go }: { ctx: StudioContext; go: () => void }) {
  const { notify } = useApp();
  const id = ctx.installation.id;
  const [src, setSrc] = useState<string | null>(null);
  const [report, setReport] = useState<PackageReport | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [imported, setImported] = useState<ModRecord | null>(null);
  const [installing, setInstalling] = useState(false);
  const { p, track } = useProgress();
  const enabled = ctx.capabilities.find((c) => c.id === "mod_install")?.support === "experimental";
  const [sugg, setSugg] = useState<Suggestion | null>(null);
  const [over, setOver] = useState(false);
  const [wizard, setWizard] = useState(false);
  const adapters = useLoad(installer.adapters);

  async function open(s: string) {
    setErr(null); setReport(null); setImported(null); setSugg(null);
    try {
      setSrc(s); setBusy(true);
      const [r, g] = await Promise.all([installer.inspect(s), installer.suggest(id, s)]);
      setReport(r); setSugg(g);
    } catch (e) { setErr(msg(e)); setSrc(null); } finally { setBusy(false); }
  }
  async function choose(kind: "zip" | "folder" | "file") {
    try { const s = await (kind === "folder" ? pickFolder() : pickFile()); if (s) await open(s); } catch (e) { setErr(msg(e)); }
  }
  // Drag and drop (desktop app). The latest handler is kept in a ref so the window listener is registered once.
  const openRef = useRef(open);
  openRef.current = open;
  useEffect(() => {
    let un: (() => void) | undefined;
    let dead = false;
    void onFilesDropped((paths) => {
      if (paths.length > 1) notify("ok", "Only one package can be inspected at a time. Using the first one.");
      if (paths[0]) void openRef.current(paths[0]);
    }, setOver).then((u) => { if (dead) u(); else un = u; });
    return () => { dead = true; un?.(); };
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  async function doImport(prefix?: string) {
    if (!src) return;
    setBusy(true);
    try {
      const r = await track(() => (prefix ? installer.importAt(id, src, prefix) : installer.importPackage(id, src)));
      setImported(r.record); setWizard(false); notify("ok", `Imported ${r.record.name} into your library.`);
    } catch (e) { setErr(msg(e)); } finally { setBusy(false); }
  }
  return (
    <div className="stack">
      <Panel title="Import a mod" aside={<Pill tone="warn">Experimental</Pill>}>
        <p className="muted" style={{ margin: "0 0 12px", maxWidth: "74ch" }}>
          Supported: <strong>.zip</strong> packages, mod folders, and single files. Packages may include a <span className="mono">modforge.json</span> describing the mod; anything it says is shown as declared by the author and never trusted.
          Not supported yet: .rar, .7z, .oiv and installers. Nothing in a package is ever run. Importing only copies the mod into ModForge's library; the game is not changed until you install.
        </p>
        <div className={`drop-zone ${over ? "over" : ""}`} style={{ marginBottom: 12 }}>
          {over ? "Drop to inspect it. Nothing is installed by dropping." : "Drag a .zip package, mod folder or file here, or choose one below."}
        </div>
        <div className="row" style={{ flexWrap: "wrap" }}>
          <Button variant="primary" disabled={busy} onClick={() => choose("zip")}><Icon name="file" size={15} />Choose package (.zip)</Button>
          <Button disabled={busy} onClick={() => choose("folder")}><Icon name="folder" size={15} />Choose mod folder</Button>
          <Button disabled={busy} onClick={() => choose("file")}><Icon name="file" size={15} />Choose single file</Button>
        </div>
        {err && <div style={{ marginTop: 12 }}><ErrorBanner message={err} /></div>}
      </Panel>
      {report && sugg && !imported && <SuggestionPanel s={sugg} gameName={ctx.game.name} gameId={ctx.game.id} onWizard={() => setWizard(true)} />}
      {report && !imported && (
        <Panel title="Package inspection" aside={<Button variant="primary" disabled={busy} onClick={() => doImport()}>{busy ? "Importing…" : "Import to library"}</Button>}>
          <ReportView r={report} />
          {busy && p && <div style={{ marginTop: 12 }}><Bar done={p.doneBytes} total={p.totalBytes} /></div>}
        </Panel>
      )}
      {imported && (
        <Panel title={`${imported.name} is in your library`}>
          <div className="row" style={{ flexWrap: "wrap" }}>
            <Button variant="primary" disabled={!enabled} onClick={() => setInstalling(true)}>Preview install</Button>
            <Button onClick={go}>Open Mod Library</Button>
          </div>
          {!enabled && <div className="banner warn" style={{ marginTop: 12 }}>Installing is not supported for {ctx.game.name} yet. The mod stays in your library.</div>}
        </Panel>
      )}
      {wizard && sugg && report && <PlacementWizard roots={sugg.wizardRoots} files={report.files.map((f) => f.rel)} busy={busy} onClose={() => setWizard(false)} onImport={(p) => void doImport(p)} />}
      <Panel title="Game support">
        <div className="stack" style={{ gap: 8 }}>{(adapters.data ?? []).map((a: AdapterInfo) => (
          <div key={a.gameId} className="row-between" style={{ alignItems: "flex-start", gap: 12 }}>
            <div style={{ minWidth: 0 }}><strong>{a.name}</strong><div className="faint small">{a.reason}</div></div>
            {a.status === "experimental" ? <Pill tone="warn">Experimental</Pill> : <Pill>Unavailable</Pill>}
          </div>))}</div>
        <div className="faint small" style={{ marginTop: 10 }}>Each game has its own adapter. A game only gets install rules once its mod layout has been verified, so Enhanced and Red Dead Redemption 2 are kept out of installs rather than guessed.</div>
      </Panel>
      {installing && imported && <InstallDialog modId={imported.id} installationId={id} onClose={() => setInstalling(false)} onDone={() => undefined} />}
    </div>
  );
}

export function Library({ ctx, refresh, installedOnly }: { ctx: StudioContext; refresh: () => Promise<void>; installedOnly: boolean }) {
  const { notify } = useApp();
  const id = ctx.installation.id;
  const { data, error, reload } = useLoad(studio.modList);
  const [q, setQ] = useState("");
  const [filter, setFilter] = useState<"all" | "installed" | "library">("all");
  const [sort, setSort] = useState<"name" | "imported" | "size">("name");
  const [dlg, setDlg] = useState<{ kind: "install" | "uninstall" | "details"; mod: ModRecord } | null>(null);
  const [details, setDetails] = useState<ModDetails | null>(null);
  const reinstall = useRef<ModRecord | null>(null);
  const enabled = ctx.capabilities.find((c) => c.id === "mod_install")?.support === "experimental";

  const rows = useMemo(() => {
    let r = (data ?? []).filter((m) => m.gameId === ctx.game.id);
    if (installedOnly) r = r.filter((m) => m.installed);
    else if (filter !== "all") r = r.filter((m) => (filter === "installed") === m.installed);
    if (q.trim()) r = r.filter((m) => m.name.toLowerCase().includes(q.trim().toLowerCase()));
    return [...r].sort((a, b) => sort === "name" ? a.name.localeCompare(b.name) : sort === "size" ? b.totalBytes - a.totalBytes : b.importedAt.localeCompare(a.importedAt));
  }, [data, q, filter, sort, installedOnly, ctx.game.id]);

  async function showDetails(m: ModRecord) {
    setDetails(null); setDlg({ kind: "details", mod: m });
    try { setDetails(await installer.details(m.id, id)); } catch (e) { notify("error", msg(e)); setDlg(null); }
  }
  async function done() {
    await reload(); await refresh();
    // "Reinstall": the uninstall just finished, so go straight to the normal install preview for the same mod.
    const m = reinstall.current;
    if (m) { reinstall.current = null; setDlg({ kind: "install", mod: m }); }
  }
  async function remove(m: ModRecord) { try { await studio.modRemove(m.id); await reload(); } catch (e) { notify("error", msg(e)); } }

  return (
    <div className="stack">
      {error && <ErrorBanner message={error} />}
      <Panel title={installedOnly ? "Installed mods" : "Mod library"}>
        {installedOnly && <p className="faint small" style={{ margin: "0 0 12px", maxWidth: "74ch" }}>ModForge enables a mod by installing it and disables it by uninstalling it, which puts back any original files. The mod stays in your library either way, so nothing is lost.</p>}
        <div className="row" style={{ flexWrap: "wrap", marginBottom: 12 }}>
          <input className="input" placeholder="Search mods" aria-label="Search mods" value={q} onChange={(e) => setQ(e.target.value)} style={{ maxWidth: 240 }} />
          {!installedOnly && <select className="select" aria-label="Filter" value={filter} onChange={(e) => setFilter(e.target.value as typeof filter)} style={{ maxWidth: 190 }}>
            <option value="all">All</option><option value="installed">Installed</option><option value="library">Imported, not installed</option></select>}
          <select className="select" aria-label="Sort" value={sort} onChange={(e) => setSort(e.target.value as typeof sort)} style={{ maxWidth: 190 }}>
            <option value="name">Sort: name</option><option value="imported">Sort: newest</option><option value="size">Sort: size</option></select>
        </div>
        {rows.length === 0 ? <Empty title={installedOnly ? "No installed mods" : "No mods"}>{installedOnly ? "Mods you install appear here." : "Import a mod in the Installer tab. Imported mods are copies in ModForge's library; the game is not touched."}</Empty> : (
          <div className="list">{rows.map((m) => (
            <div className="list-row row-between" key={m.id} style={{ alignItems: "flex-start" }}>
              <div style={{ minWidth: 0 }}>
                <div className="row" style={{ flexWrap: "wrap" }}><span style={{ fontWeight: 600 }}>{m.name}</span>{m.version && <span className="muted">v{m.version}</span>}{m.installed ? <Pill tone="ok">Installed</Pill> : <Pill>Imported</Pill>}</div>
                <div className="faint small">{plural(m.fileCount, "file")}, {bytes(m.totalBytes)}. Imported {when(m.importedAt)}.{m.installedAt && ` Installed ${when(m.installedAt)}.`}</div>
              </div>
              <div className="row" style={{ flexWrap: "wrap" }}>
                <Button small variant="quiet" onClick={() => showDetails(m)}>Details</Button>
                {m.installed ? <><Button small onClick={() => setDlg({ kind: "uninstall", mod: m })} title="Removes the mod from the game and restores the original files. It stays in your library, so you can install (enable) it again.">Uninstall</Button>
                  <Button small variant="quiet" disabled={!enabled} onClick={() => { reinstall.current = m; setDlg({ kind: "uninstall", mod: m }); }} title="Uninstall, then install the same version again from your library">Reinstall</Button></>
                  : <Button small disabled={!enabled} onClick={() => setDlg({ kind: "install", mod: m })}>Install</Button>}
                {!installedOnly && <Button small variant="quiet" disabled={m.installed} title={m.installed ? "Uninstall first" : "Removes ModForge's library copy only"} onClick={() => remove(m)}>Remove</Button>}
              </div>
            </div>))}
          </div>)}
      </Panel>
      {dlg?.kind === "install" && <InstallDialog modId={dlg.mod.id} installationId={id} onClose={() => setDlg(null)} onDone={done} />}
      {dlg?.kind === "uninstall" && <UninstallDialog modId={dlg.mod.id} name={dlg.mod.name} onClose={() => { reinstall.current = null; setDlg(null); }} onDone={done} />}
      {dlg?.kind === "details" && (
        <Dialog title={dlg.mod.name} onClose={() => setDlg(null)} actions={<Button onClick={() => setDlg(null)}>Close</Button>}>
          {!details ? <div className="muted">Loading…</div> : (
            <div className="stack" style={{ gap: 12 }}>
              {details.package ? (
                <div className="kv"><span>Source</span><span>{details.package.sourceKind}: <span className="mono-sm">{details.package.sourcePath}</span></span>
                  {details.package.author && <><span>Author</span><span>{details.package.author} <span className="faint">(declared, unverified)</span></span></>}
                  {details.package.description && <><span>Description</span><span>{details.package.description}</span></>}
                  {details.package.instructions && <><span>Instructions</span><span>{details.package.instructions}</span></>}
                  <span>Package hash</span><span className="mono-sm">{details.package.packageBlake3.slice(0, 24)}…</span></div>
              ) : <div className="muted">Imported before package details were recorded. No author, description or requirements are known.</div>}
              {details.neededBy.length > 0 && <div className="banner warn">Needed by installed mods: {details.neededBy.join(", ")}.</div>}
              {details.installedFileCount > 0 && <section><h3 style={{ margin: "0 0 6px" }}>Installed files ({details.installedFileCount})</h3>
                <table className="files"><tbody>{details.installedFiles.slice(0, 30).map((f) => <tr key={f.rel}><td className="mono" style={{ textAlign: "left", color: "var(--text)" }}>{f.rel}</td><td>{bytes(f.size)}</td></tr>)}</tbody></table>
                {details.installedFileCount > 30 && <div className="faint small">And {details.installedFileCount - 30} more.</div>}</section>}
              <section><h3 style={{ margin: "0 0 6px" }}>Compatibility</h3><CompatList items={details.compat.items} /></section>
              <section><h3 style={{ margin: "0 0 6px" }}>Requirements</h3><DepList deps={details.depStatus} /></section>
            </div>)}
        </Dialog>
      )}
    </div>
  );
}

export function Updates({ ctx }: { ctx: StudioContext }) {
  const { notify } = useApp();
  const id = ctx.installation.id;
  const offers = useLoad(() => installer.updates(id));
  const log = useLoad(installer.updateLog);
  const mods = useLoad(studio.modList);
  const [pv, setPv] = useState<UpdatePreview | null>(null);
  const [kind, setKind] = useState<"update" | "restore_previous">("update");
  const [ack, setAck] = useState(false);
  const [busy, setBusy] = useState(false);
  const { p, track } = useProgress();
  const installed = (mods.data ?? []).filter((m) => m.installed && m.gameId === ctx.game.id);
  const [prev, setPrev] = useState<{ cur: ModRecord; versions: ModRecord[] } | null>(null);

  async function preview(from: string, to: string, k: "update" | "restore_previous") {
    setAck(false); setKind(k);
    try { setPv(await installer.updatePreview(from, to)); } catch (e) { notify("error", msg(e)); }
  }
  async function apply() {
    if (!pv) return;
    setBusy(true);
    try {
      const r = await track(() => installer.updateApply(id, pv.fromId, pv.toId, kind));
      notify(r.outcome === "completed" ? "ok" : "error", r.message);
    } catch (e) { notify("error", msg(e)); } finally { setBusy(false); setPv(null); void offers.reload(); void log.reload(); void mods.reload(); }
  }
  async function showPrev(m: ModRecord) { try { setPrev({ cur: m, versions: await installer.versions(m.id) }); } catch (e) { notify("error", msg(e)); } }

  return (
    <div className="stack">
      <Panel title="Update Manager">
        <p className="muted" style={{ margin: "0 0 12px", maxWidth: "72ch" }}>Updates come from newer versions you have imported (from a package you chose). ModForge does not search the internet or download anything by itself. Game updates are separate and are not handled here.</p>
        {offers.error && <ErrorBanner message={offers.error} />}
        {(offers.data ?? []).length === 0 ? <Empty title="No updates waiting">Import a newer version of an installed mod and it appears here.</Empty> : (
          <div className="list">{offers.data!.map((o: UpdateOffer) => (
            <div className="list-row row-between" key={o.installedId}><div><strong>{o.name}</strong> <span className="muted">{o.fromVersion ?? "?"} → {o.toVersion ?? "?"}</span></div>
              <Button small variant="primary" onClick={() => preview(o.installedId, o.toId, "update")}>Review update</Button></div>))}</div>)}
      </Panel>
      <Panel title="Roll back to a previous version">
        {installed.length === 0 ? <div className="muted">No installed mods.</div> : <div className="list">{installed.map((m) => (
          <div className="list-row row-between" key={m.id}><div><strong>{m.name}</strong> <span className="muted">{m.version ?? ""}</span></div><Button small variant="quiet" onClick={() => showPrev(m)}>Previous versions</Button></div>))}</div>}
      </Panel>
      <Panel title="Update history">
        {(log.data ?? []).length === 0 ? <div className="muted">No updates yet.</div> : <div className="list">{log.data!.map((u) => (
          <div className="list-row" key={u.id}><div className="row"><strong>{u.name}</strong><span className="muted">{u.fromVersion ?? "?"} → {u.toVersion ?? "?"}</span><Pill tone={u.state === "completed" ? "ok" : u.state === "rolled_back" ? "warn" : "bad"}>{u.state === "rolled_back" ? "Rolled back" : u.state === "completed" ? (u.kind === "update" ? "Updated" : "Restored") : "Failed"}</Pill></div>
            <div className="faint small">{when(u.at)}. {u.detail}</div></div>))}</div>}
      </Panel>
      {prev && (
        <Dialog title={`Previous versions of ${prev.cur.name}`} onClose={() => setPrev(null)} actions={<Button onClick={() => setPrev(null)}>Close</Button>}>
          {prev.versions.length === 0 ? <div className="muted">No other versions are in your library. Import the older package to go back to it.</div> : <div className="list">{prev.versions.map((v) => (
            <div className="list-row row-between" key={v.id}><span>{v.version ?? "unknown version"}</span><Button small onClick={() => { setPrev(null); void preview(prev.cur.id, v.id, "restore_previous"); }}>Review</Button></div>))}</div>}
        </Dialog>)}
      {pv && (
        <Dialog title={`${kind === "update" ? "Update" : "Restore"} ${pv.name}: ${pv.fromVersion ?? "?"} → ${pv.toVersion ?? "?"}`} onClose={busy ? () => undefined : () => setPv(null)}
          actions={<><Button variant="quiet" disabled={busy} onClick={() => setPv(null)}>Cancel</Button><Button variant="primary" disabled={!pv.canUpdate || !ack || busy} onClick={apply}>{busy ? "Working…" : kind === "update" ? "Update" : "Restore"}</Button></>}>
          <div className="stack" style={{ gap: 12 }}>
            {pv.blockers.length > 0 && <div className="banner">{pv.blockers.map((b) => <div key={b}>{b}</div>)}</div>}
            <div><strong>{pv.added.length}</strong> added, <strong>{pv.changed.length}</strong> changed, <strong>{pv.removed.length}</strong> removed, {pv.unchanged} unchanged.</div>
            <div className="banner warn">The current version is uninstalled (originals restored), then the new one is installed with its own backup. If the new version cannot be installed, the current one is put back automatically and the result is logged.</div>
            <CompatList items={pv.compat.items} /><DepList deps={pv.deps} />
            <table className="files"><tbody>{[["New", pv.added], ["Changed", pv.changed], ["Removed", pv.removed]].flatMap(([l, a]) => (a as string[]).map((f) => <tr key={l + f}><td style={{ width: 80 }}>{l as string}</td><td className="mono" style={{ textAlign: "left", color: "var(--text)" }}>{f}</td></tr>))}</tbody></table>
            <label className="row" style={{ cursor: "pointer" }}><input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} /><span>I have reviewed this and want to continue.</span></label>
            {busy && p && <Bar done={p.doneBytes} total={p.totalBytes} />}
          </div>
        </Dialog>)}
    </div>
  );
}

export function CompatChecker({ ctx }: { ctx: StudioContext }) {
  const { data } = useLoad(studio.modList);
  const mods = (data ?? []).filter((m) => m.gameId === ctx.game.id);
  const [sel, setSel] = useState("");
  const [res, setRes] = useState<{ compat: Compat; deps: DepStatus[] } | null>(null);
  const [err, setErr] = useState<string | null>(null);
  async function pick(id: string) {
    setSel(id); setRes(null); setErr(null);
    if (!id) return;
    try { const d = await installer.details(id, ctx.installation.id); setRes({ compat: d.compat, deps: d.depStatus }); } catch (e) { setErr(msg(e)); }
  }
  return (
    <Panel title="Compatibility Checker">
      <p className="muted" style={{ margin: "0 0 12px" }}>Checks a mod against {ctx.game.name} and its requirements. Declared package metadata can only add restrictions, never remove them.</p>
      <select className="select" aria-label="Mod" value={sel} onChange={(e) => pick(e.target.value)} style={{ maxWidth: 420 }}>
        <option value="">Choose a mod…</option>{mods.map((m) => <option key={m.id} value={m.id}>{m.name} {m.version ?? ""}</option>)}
      </select>
      {err && <div style={{ marginTop: 12 }}><ErrorBanner message={err} /></div>}
      {res && <div className="stack" style={{ marginTop: 14, gap: 14 }}><Pill tone={res.compat.verdict === "compatible" ? "ok" : res.compat.verdict === "blocked" ? "bad" : "warn"}>{res.compat.verdict === "compatible" ? "Compatible" : res.compat.verdict === "blocked" ? "Blocked" : "Compatible with warnings"}</Pill><CompatList items={res.compat.items} /><DepList deps={res.deps} /></div>}
    </Panel>
  );
}

export function Conflicts({ ctx }: { ctx: StudioContext }) {
  const { data, error, reload } = useLoad(() => installer.conflicts(ctx.installation.id));
  return (
    <Panel title="Conflict Manager" aside={<Button small variant="quiet" onClick={() => void reload()}>Scan again</Button>}>
      <p className="muted" style={{ margin: "0 0 12px", maxWidth: "72ch" }}>Finds mods that replace the same files, duplicate content, several installed versions, and missing requirements. ModForge reports and explains; it never picks a winner for you.</p>
      {error && <ErrorBanner message={error} />}
      {data && data.length === 0 ? <div className="banner ok">No conflicts found.</div> : <div className="list">{(data ?? []).map((c) => <ConflictCard key={c.id} c={c} />)}</div>}
    </Panel>
  );
}

export function InstallHistory() {
  const { data, error, reload } = useLoad(() => studio.operations(200));
  const rows = (data ?? []).filter((o) => o.kind.startsWith("mod_"));
  const tone = { succeeded: "ok", failed: "bad", interrupted: "warn", rolled_back: "plain", running: "warn" } as const;
  return (
    <Panel title="Installation history" aside={<Button small variant="quiet" onClick={() => void reload()}>Refresh</Button>}>
      {error && <ErrorBanner message={error} />}
      {rows.length === 0 ? <Empty title="Nothing yet">Imports, installs, uninstalls and repairs are recorded here.</Empty> : <div className="list">{rows.map((o) => (
        <div className="list-row" key={o.id}><div className="row" style={{ flexWrap: "wrap" }}><strong>{opLabel[o.kind] ?? o.kind}</strong><Pill tone={tone[o.status]}>{o.status.replace("_", " ")}</Pill></div>
          <div className="muted">{o.summary}</div><div className="faint small">{plural(o.filesAffected, "file")}. {when(o.startedAt)}. Recovery: {o.recovery}.</div></div>))}</div>}
    </Panel>
  );
}

function SuggestionPanel({ s, gameName, gameId, onWizard }: { s: Suggestion; gameName: string; gameId: string; onWizard: () => void }) {
  const tone = s.layout === "recognised" ? "ok" : s.layout === "partly" ? "warn" : "plain";
  const label = s.layout === "recognised" ? "Layout recognised" : s.layout === "partly" ? "Layout partly recognised" : "Layout not recognised";
  return (
    <Panel title="Suggested placement" aside={<Pill tone={tone}>{label}</Pill>}>
      <div className="stack" style={{ gap: 10 }}>
        {s.detected.length > 0 ? s.detected.map((d) => (
          <div key={d.gameId + d.basis} className="row" style={{ flexWrap: "wrap" }}>
            <Pill tone={d.gameId === gameId ? "ok" : "plain"}>{d.name}</Pill><span className="faint small">{d.basis === "declared" ? "Declared by the author" : "Matches this game's layout"}. {d.note}</span>
          </div>)) : <div className="muted">ModForge could not tell which game this is for from the package. It will be installed for {gameName} only if you choose to.</div>}
        <div className="muted">{s.recognised} file(s) match this game's folder layout and would go into the <span className="mono">mods</span> folder; {s.unrecognised} would not be placed by the installer.</div>
        {s.placements.length > 0 && <table className="files"><tbody>{s.placements.slice(0, 12).map((p) => (
          <tr key={p.rel}><td className="mono" style={{ textAlign: "left", color: "var(--text)" }}>{p.rel}</td><td style={{ textAlign: "left" }}>{p.target ? <span className="mono-sm">{p.target}</span> : <span className="faint">No rule for this file</span>}</td></tr>))}</tbody></table>}
        {s.placements.length > 12 && <div className="faint small">Showing 12 of {s.placements.length}.</div>}
        {s.outsideModsFolder.length > 0 && <div className="banner warn">Plugins or scripts that belong in the game folder itself (not tracked or removed by ModForge): {s.outsideModsFolder.join(", ")}</div>}
        {s.notes.map((n, i) => <div key={i} className="banner">{n}</div>)}
        {s.needsWizard && <div><Button onClick={onWizard}>Place files manually…</Button><span className="faint small" style={{ marginLeft: 10 }}>Pick the folder inside the mods folder these files belong in.</span></div>}
      </div>
    </Panel>
  );
}

/** Manual installation wizard for packages whose layout is not recognised. It only chooses a folder inside ModForge's library copy; the game is untouched until the usual install preview. */
function PlacementWizard({ roots, files, busy, onClose, onImport }: { roots: string[]; files: string[]; busy: boolean; onClose: () => void; onImport: (prefix: string) => void }) {
  const [root, setRoot] = useState(roots[0] ?? "");
  const [sub, setSub] = useState("");
  const [ack, setAck] = useState(false);
  const clean = sub.split(/[\\/]+/).map((s) => s.trim()).filter(Boolean).join("/");
  const prefix = [root, clean].filter(Boolean).join("/");
  const bad = /[:*?"<>|]|\.\./.test(clean);
  return (
    <Dialog title="Place files manually" onClose={busy ? () => undefined : onClose}
      actions={<><Button variant="quiet" disabled={busy} onClick={onClose}>Cancel</Button><Button variant="primary" disabled={busy || bad || !prefix || !ack} onClick={() => onImport(prefix)}>{busy ? "Importing…" : "Import with this placement"}</Button></>}>
      <div className="stack" style={{ gap: 12 }}>
        <div className="muted">Every file in the package is placed under one folder inside the game's mods folder. You will still see the full install preview, with conflicts and backups, before anything is written to the game.</div>
        <div className="row" style={{ flexWrap: "wrap", alignItems: "flex-end" }}>
          <div className="field"><label htmlFor="wz-root">Start in</label>
            <select id="wz-root" className="select" value={root} onChange={(e) => setRoot(e.target.value)}>{roots.map((r) => <option key={r} value={r}>{r}/</option>)}</select></div>
          <div className="field" style={{ flex: "1 1 220px" }}><label htmlFor="wz-sub">Then folder (optional)</label>
            <input id="wz-sub" className="input" placeholder="for example x64/dlcpacks/mypack" value={sub} onChange={(e) => setSub(e.target.value)} /></div>
        </div>
        {bad && <div className="banner warn">That folder name is not allowed. Use plain folder names separated by slashes.</div>}
        <div><div className="faint small">Where the first files would end up</div>
          <table className="files"><tbody>{files.slice(0, 6).map((f) => <tr key={f}><td className="mono" style={{ textAlign: "left", color: "var(--text)" }}>mods/{prefix}/{f}</td></tr>)}</tbody></table>
          {files.length > 6 && <div className="faint small">And {files.length - 6} more.</div>}</div>
        <label className="row" style={{ cursor: "pointer" }}><input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} /><span>I know where these files belong. ModForge cannot check that the mod will work from here.</span></label>
      </div>
    </Dialog>
  );
}
