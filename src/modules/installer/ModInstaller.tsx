import { useMemo, useState } from "react";
import { installer, pickFile, pickFolder, studio, type Compat, type DepStatus, type ModDetails, type ModRecord, type PackageReport, type StudioContext, type UpdateOffer, type UpdatePreview } from "../../lib/api";
import { bytes, opLabel, plural, when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { Icon } from "../../components/Icon";
import { Button, Dialog, Empty, ErrorBanner, Panel, Pill, Progress as Bar } from "../../components/ui";
import { msg, useProgress } from "../studio/shared";
import { CompatList, ConflictCard, DepList, InstallDialog, InstallationFrame, UninstallDialog } from "./shared";

type Tab = "installer" | "library" | "installed" | "updates" | "compat" | "conflicts" | "history";
const tabs: { id: Tab; label: string }[] = [
  { id: "installer", label: "Installer" }, { id: "library", label: "Mod Library" }, { id: "installed", label: "Installed Mods" },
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

  async function choose(kind: "zip" | "folder" | "file") {
    setErr(null); setReport(null); setImported(null);
    try {
      const s = await (kind === "folder" ? pickFolder() : pickFile());
      if (!s) return;
      setSrc(s); setBusy(true);
      setReport(await installer.inspect(s));
    } catch (e) { setErr(msg(e)); setSrc(null); } finally { setBusy(false); }
  }
  async function doImport() {
    if (!src) return;
    setBusy(true);
    try { const r = await track(() => installer.importPackage(id, src)); setImported(r.record); notify("ok", `Imported ${r.record.name} into your library.`); }
    catch (e) { setErr(msg(e)); } finally { setBusy(false); }
  }
  return (
    <div className="stack">
      <Panel title="Import a mod" aside={<Pill tone="warn">Experimental</Pill>}>
        <p className="muted" style={{ margin: "0 0 12px", maxWidth: "74ch" }}>
          Supported: <strong>.zip</strong> packages, mod folders, and single files. Packages may include a <span className="mono">modforge.json</span> describing the mod; anything it says is shown as declared by the author and never trusted.
          Not supported yet: .rar, .7z, .oiv and installers. Nothing in a package is ever run. Importing only copies the mod into ModForge's library; the game is not changed until you install.
        </p>
        <div className="row" style={{ flexWrap: "wrap" }}>
          <Button variant="primary" disabled={busy} onClick={() => choose("zip")}><Icon name="file" size={15} />Choose package (.zip)</Button>
          <Button disabled={busy} onClick={() => choose("folder")}><Icon name="folder" size={15} />Choose mod folder</Button>
          <Button disabled={busy} onClick={() => choose("file")}><Icon name="file" size={15} />Choose single file</Button>
        </div>
        {err && <div style={{ marginTop: 12 }}><ErrorBanner message={err} /></div>}
      </Panel>
      {report && !imported && (
        <Panel title="Package inspection" aside={<Button variant="primary" disabled={busy} onClick={doImport}>{busy ? "Importing…" : "Import to library"}</Button>}>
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
  async function done() { await reload(); await refresh(); }
  async function remove(m: ModRecord) { try { await studio.modRemove(m.id); await reload(); } catch (e) { notify("error", msg(e)); } }

  return (
    <div className="stack">
      {error && <ErrorBanner message={error} />}
      <Panel title={installedOnly ? "Installed mods" : "Mod library"}>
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
                {m.installed ? <Button small onClick={() => setDlg({ kind: "uninstall", mod: m })} title="Removes the mod from the game. It stays in your library, so you can install it again.">Uninstall</Button>
                  : <Button small disabled={!enabled} onClick={() => setDlg({ kind: "install", mod: m })}>Install</Button>}
                {!installedOnly && <Button small variant="quiet" disabled={m.installed} title={m.installed ? "Uninstall first" : "Removes ModForge's library copy only"} onClick={() => remove(m)}>Remove</Button>}
              </div>
            </div>))}
          </div>)}
      </Panel>
      {dlg?.kind === "install" && <InstallDialog modId={dlg.mod.id} installationId={id} onClose={() => setDlg(null)} onDone={done} />}
      {dlg?.kind === "uninstall" && <UninstallDialog modId={dlg.mod.id} name={dlg.mod.name} onClose={() => setDlg(null)} onDone={done} />}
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
