import { useState } from "react";
import { pickFile, pickFolder, studio, type InstallPlan, type ModRecord, type RevertReport, type StudioContext, type UninstallPlan } from "../../lib/api";
import { bytes, plural, when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { Icon } from "../../components/Icon";
import { Button, Dialog, Empty, ErrorBanner, Panel, Pill, Progress as Bar } from "../../components/ui";
import { msg, phaseText, useProgress } from "./shared";

type Dlg = { kind: "install"; mod: ModRecord; plan: InstallPlan } | { kind: "uninstall"; mod: ModRecord; plan: UninstallPlan } | null;

const uninstallText = { remove: "Will be removed", "restore-original": "Original will be restored", "leave-modified": "Changed since install. Left alone", "already-gone": "Already gone" };

export function Mods({ ctx }: { ctx: StudioContext }) {
  const id = ctx.installation.id;
  const game = ctx.game.id;
  const { notify } = useApp();
  const { data, error, reload } = useLoad(studio.modList);
  const [dlg, setDlg] = useState<Dlg>(null);
  const [ack, setAck] = useState(false);
  const [busy, setBusy] = useState(false);
  const [report, setReport] = useState<{ title: string; r: RevertReport } | null>(null);
  const { p, track } = useProgress();
  const cap = ctx.capabilities.find((c) => c.id === "mod_install");
  const enabled = cap?.support === "experimental";
  const mine = (data ?? []).filter((m) => m.gameId === game);
  const noFolder = !ctx.modsFolder?.exists;

  async function doImport(kind: "folder" | "file") {
    try {
      const src = await (kind === "folder" ? pickFolder() : pickFile());
      if (!src) return;
      setBusy(true);
      const m = await track(() => studio.modImport(id, src));
      notify("ok", `Imported ${m.name} (${plural(m.fileCount, "file")}).`);
      await reload();
    } catch (e) { notify("error", msg(e)); } finally { setBusy(false); }
  }
  async function open(kind: "install" | "uninstall", mod: ModRecord) {
    setAck(false); setReport(null);
    try {
      if (kind === "install") setDlg({ kind, mod, plan: await studio.installPlan(mod.id, id) });
      else setDlg({ kind, mod, plan: await studio.uninstallPlan(mod.id) });
    } catch (e) { notify("error", msg(e)); }
  }
  async function confirm() {
    if (!dlg) return;
    setBusy(true);
    try {
      if (dlg.kind === "install") {
        const r = await track(() => studio.installExecute(dlg.plan.id));
        notify("ok", `${dlg.mod.name} installed: ${r.created} created, ${r.replaced} replaced.`);
      } else {
        const r = await studio.uninstallExecute(dlg.plan.id);
        setReport({ title: `${dlg.mod.name} uninstalled`, r });
      }
      setDlg(null);
    } catch (e) { notify("error", msg(e)); setDlg(null); } finally { setBusy(false); await reload(); }
  }
  async function remove(m: ModRecord) {
    try { await studio.modRemove(m.id); await reload(); } catch (e) { notify("error", msg(e)); }
  }

  if (!enabled) return <Panel title="Mods"><Empty title="Not available for this game">{cap?.note ?? "Not supported."}</Empty></Panel>;

  const ip = dlg?.kind === "install" ? dlg.plan : null;
  const up = dlg?.kind === "uninstall" ? dlg.plan : null;

  return (
    <div className="stack">
      <Panel title="Mod library" aside={<Pill tone="warn">Experimental</Pill>}>
        <p className="muted" style={{ margin: "0 0 12px", maxWidth: "72ch" }}>
          A mod is a folder, or a single file, laid out the way it should appear inside the mods folder (for example <span className="mono">update/x64/dlcpacks/…</span>). An optional <span className="mono">modforge.json</span> with a name and version is read when present.
          Zip and OIV packages are not supported yet.
        </p>
        <div className="row">
          <Button variant="primary" disabled={busy} onClick={() => doImport("folder")}><Icon name="folder" size={15} />Import mod folder</Button>
          <Button disabled={busy} onClick={() => doImport("file")}><Icon name="file" size={15} />Import single file</Button>
        </div>
        {noFolder && <div className="banner warn" style={{ marginTop: 12 }}>The mods folder does not exist yet. Prepare it in the Mods folder tab before installing mods.</div>}
        {busy && !dlg && p && <div style={{ marginTop: 12 }}><Bar done={p.doneBytes} total={p.totalBytes} /></div>}
        {error && <div style={{ marginTop: 12 }}><ErrorBanner message={error} /></div>}
      </Panel>

      {report && (
        <div className={`banner ${report.r.failed.length ? "warn" : "ok"}`}>
          <strong>{report.title}.</strong> {report.r.removed} removed, {report.r.restored} original{report.r.restored === 1 ? "" : "s"} restored{report.r.missing ? `, ${report.r.missing} already gone` : ""}.
          {report.r.leftAlone.length > 0 && <> {plural(report.r.leftAlone.length, "file")} changed since install and {report.r.leftAlone.length === 1 ? "was" : "were"} left alone.</>}
          {report.r.failed.length > 0 && <> Problems: {report.r.failed.join("; ")}</>}
        </div>
      )}

      <Panel title="Your mods">
        {mine.length === 0 ? (
          <Empty title="No mods yet">Imported mods for {ctx.game.name} appear here. Importing copies the mod into ModForge's library and changes nothing in the game.</Empty>
        ) : (
          <div className="list">
            {mine.map((m) => (
              <div className="list-row row-between" key={m.id} style={{ alignItems: "flex-start" }}>
                <div style={{ minWidth: 0 }}>
                  <div className="row"><span style={{ fontWeight: 600 }}>{m.name}</span>{m.version && <span className="muted">v{m.version}</span>}
                    {m.installed ? <Pill tone="ok">Installed</Pill> : <Pill>In library</Pill>}</div>
                  <div className="faint small">{plural(m.fileCount, "file")}, {bytes(m.totalBytes)}. Imported {when(m.importedAt)}.{m.installedAt && ` Installed ${when(m.installedAt)}.`}</div>
                  {m.installRoot && <div className="mono-sm">{m.installRoot}</div>}
                </div>
                <div className="row">
                  {m.installed ? <Button small onClick={() => open("uninstall", m)}>Uninstall</Button>
                    : <Button small disabled={noFolder} onClick={() => open("install", m)}>Install</Button>}
                  <Button small variant="quiet" disabled={m.installed} title={m.installed ? "Uninstall first" : "Removes ModForge's library copy only"} onClick={() => remove(m)}>Remove</Button>
                </div>
              </div>
            ))}
          </div>
        )}
      </Panel>

      {dlg && (
        <Dialog
          title={dlg.kind === "install" ? `Install ${dlg.mod.name}` : `Uninstall ${dlg.mod.name}`}
          onClose={busy ? () => undefined : () => setDlg(null)}
          actions={<>
            <Button variant="quiet" disabled={busy} onClick={() => setDlg(null)}>Cancel</Button>
            {ip && ip.create + ip.replace > 0 && <Button variant="primary" disabled={!ack || busy || ip.blocked > 0 || !!ip.blockedReason} onClick={confirm}>{busy ? "Installing…" : "Install"}</Button>}
            {up && <Button variant="primary" disabled={!ack || busy} onClick={confirm}>{busy ? "Working…" : "Uninstall"}</Button>}
          </>}
        >
          {ip && (
            <div className="stack" style={{ gap: 12 }}>
              <div><strong>{ip.create}</strong> created, <strong>{ip.replace}</strong> replaced, {ip.same} already identical, <strong>{ip.blocked}</strong> blocked ({bytes(ip.bytes)} to write).</div>
              {ip.blockedReason && <div className="banner">{ip.blockedReason}</div>}
              {ip.blocked > 0 && <div className="banner">Some files conflict with another mod or cannot be written. Resolve them before installing. Nothing was changed.</div>}
              {ip.replace > 0 && <div className="banner warn">{plural(ip.replace, "existing file")} will be replaced. ModForge first saves their current versions in a safety backup and checks it, so uninstalling puts them back.</div>}
              {ip.warnings.map((w) => <div className="banner warn" key={w}>{w}</div>)}
              <table className="files"><tbody>
                {ip.items.map((i) => (
                  <tr key={i.rel}><td style={{ width: 80 }}><Pill tone={i.action === "blocked" ? "bad" : i.action === "replace" ? "warn" : i.action === "create" ? "ok" : "plain"}>{i.action === "create" ? "New" : i.action === "replace" ? "Replace" : i.action === "blocked" ? "Blocked" : "Same"}</Pill></td>
                    <td className="mono" style={{ textAlign: "left", color: "var(--text)" }}>{i.rel}{i.reason && i.action === "blocked" && <div className="faint">{i.reason}</div>}</td></tr>
                ))}
              </tbody></table>
              {ip.more > 0 && <div className="faint small">And {ip.more} more files not shown.</div>}
              {ip.create + ip.replace === 0 && ip.blocked === 0 && <div className="banner ok">Everything in this mod is already in the mods folder. Nothing to install.</div>}
              {ip.create + ip.replace > 0 && ip.blocked === 0 && <label className="row" style={{ cursor: "pointer" }}><input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} /><span>I have reviewed this and want to install this mod.</span></label>}
              {busy && p && <div><div className="row-between small muted" style={{ marginBottom: 6 }}><span>{phaseText[p.phase]}</span><span>{p.doneFiles} of {p.totalFiles}</span></div><Bar done={p.doneBytes} total={p.totalBytes} /></div>}
            </div>
          )}
          {up && (
            <div className="stack" style={{ gap: 12 }}>
              <div className="muted">Only files ModForge installed for this mod are touched, and only while they still match what ModForge wrote. Anything you changed is left exactly as it is.</div>
              <table className="files"><tbody>
                {up.items.map((i) => <tr key={i.rel}><td className="mono" style={{ textAlign: "left", color: "var(--text)" }}>{i.rel}</td><td>{uninstallText[i.action]}</td></tr>)}
              </tbody></table>
              <label className="row" style={{ cursor: "pointer" }}><input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} /><span>I have reviewed this and want to uninstall this mod.</span></label>
            </div>
          )}
        </Dialog>
      )}
    </div>
  );
}
