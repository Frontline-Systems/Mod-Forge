import { useMemo, useState } from "react";
import { installer, studio, type Operation, type RevertReport, type StudioContext } from "../../lib/api";
import { opLabel, plural, when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { Button, Dialog, Empty, ErrorBanner, Panel, Pill } from "../../components/ui";
import { msg } from "../studio/shared";
import { CAT_LABEL, opCategory, type HistoryCat } from "./logic";

const tone = { succeeded: "ok", failed: "bad", interrupted: "warn", rolled_back: "plain", running: "warn" } as const;
const label = { succeeded: "Succeeded", failed: "Failed", interrupted: "Interrupted", rolled_back: "Rolled back", running: "Running" } as const;

interface Item { key: string; at: string; cat: HistoryCat | "failed"; cats: HistoryCat[]; title: string; pill?: { text: string; tone: "ok" | "bad" | "warn" | "plain" }; text: string; op?: Operation }

/** One timeline of everything ModForge did to mods for this game: operation journal, update log, repair log and profile switches. */
export function ModHistory({ ctx }: { ctx: StudioContext }) {
  const { notify } = useApp();
  const game = ctx.game.id;
  const ops = useLoad(() => studio.operations(300));
  const upd = useLoad(installer.updateLog);
  const rep = useLoad(installer.repairLog);
  const prof = useLoad(() => installer.profiles(ctx.installation.id));
  const [cat, setCat] = useState<HistoryCat | "failed" | "all">("all");
  const [target, setTarget] = useState<Operation | null>(null);
  const [files, setFiles] = useState<{ op: Operation; total: number; files: { rel: string; size: number; state: string; hadBackup: boolean }[] } | null>(null);
  const [busy, setBusy] = useState(false);
  const [done, setDone] = useState<RevertReport | null>(null);

  const needsRecovery = (o: Operation) =>
    o.kind !== "mod_import" && o.kind !== "mod_uninstall" && (o.status === "interrupted" || (o.status === "failed" && o.recovery.includes("incomplete")));

  const items = useMemo<Item[]>(() => {
    const out: Item[] = [];
    for (const o of ops.data ?? []) {
      const c = opCategory(o.kind);
      if (!c || o.gameId !== game) continue;
      const cats: HistoryCat[] = [c];
      if (o.status === "rolled_back" || o.recovery.toLowerCase().includes("recover")) cats.push("recovery");
      out.push({ key: o.id, at: o.startedAt, cat: c, cats, title: opLabel[o.kind] ?? o.kind, pill: { text: label[o.status], tone: tone[o.status] }, text: o.summary, op: o });
    }
    for (const u of (upd.data ?? []).filter((x) => x.gameId === game)) {
      out.push({ key: "u" + u.id, at: u.at, cat: "update", cats: u.kind === "restore_previous" ? ["update", "recovery"] : ["update"], title: u.kind === "restore_previous" ? `Restored previous version of ${u.name}` : `Updated ${u.name}`, pill: { text: u.state, tone: u.state === "completed" ? "ok" : "warn" }, text: `${u.fromVersion ?? "?"} to ${u.toVersion ?? "?"}. ${u.detail}` });
    }
    for (const r of rep.data ?? []) {
      out.push({ key: "r" + r.id, at: r.at, cat: "repair", cats: ["repair"], title: `Repair: ${r.kind}`, pill: { text: r.outcome, tone: r.outcome === "ok" || r.outcome === "completed" ? "ok" : "warn" }, text: r.detail });
    }
    for (const p of prof.data ?? []) {
      if (p.lastAppliedAt) out.push({ key: "p" + p.id, at: p.lastAppliedAt, cat: "profile", cats: ["profile"], title: `Switched to profile "${p.name}"`, text: `${plural(p.mods.length, "mod")} in the profile.` });
    }
    return out.sort((a, b) => b.at.localeCompare(a.at));
  }, [ops.data, upd.data, rep.data, prof.data, game]);

  const failedOps = items.filter((i) => i.op && (i.op.status === "failed" || i.op.status === "interrupted"));
  const shown = items.filter((i) => cat === "all" ? true : cat === "failed" ? failedOps.includes(i) : i.cats.includes(cat));
  const pending = items.filter((i) => i.op && needsRecovery(i.op));
  const reloadAll = async () => { await Promise.all([ops.reload(), upd.reload(), rep.reload(), prof.reload()]); };

  async function recover() {
    if (!target) return;
    setBusy(true);
    try { setDone(await studio.recover(target.id)); setTarget(null); await reloadAll(); }
    catch (e) { notify("error", msg(e)); setTarget(null); } finally { setBusy(false); }
  }
  async function inspect(o: Operation) {
    try { const r = await studio.operationFiles(o.id); setFiles({ op: o, ...r }); } catch (e) { notify("error", msg(e)); }
  }

  return (
    <div className="stack">
      {(ops.error || upd.error || rep.error) && <ErrorBanner message={ops.error ?? upd.error ?? rep.error ?? ""} />}
      {pending.length > 0 && <div className="banner warn"><strong>{plural(pending.length, "operation")} did not finish.</strong> The files ModForge wrote for them are recorded. Use Recover on each to undo them safely.</div>}
      {done && <div className={`banner ${done.failed.length ? "warn" : "ok"}`}>Recovery finished: {done.removed} removed, {done.restored} restored{done.leftAlone.length ? `, ${done.leftAlone.length} changed since and left alone` : ""}{done.failed.length ? `. Problems: ${done.failed.join("; ")}` : ""}.</div>}
      <Panel title={`Installation history: ${ctx.game.name}`} aside={<Button small variant="quiet" onClick={() => void reloadAll()}>Refresh</Button>}>
        <div className="row" style={{ flexWrap: "wrap", gap: 6, marginBottom: 12 }}>
          {([["all", "All"], ...(Object.entries(CAT_LABEL) as [HistoryCat, string][]), ["failed", "Failed operations"]] as [HistoryCat | "failed" | "all", string][]).map(([id, text]) => (
            <Button key={id} small variant={cat === id ? "primary" : "quiet"} onClick={() => setCat(id)}>{text}</Button>))}
        </div>
        {shown.length === 0 ? <Empty title="Nothing here">Installs, uninstalls, updates, repairs, workspace changes, profile switches and recoveries for this game are recorded and listed here.</Empty> : (
          <div className="list">{shown.map((i) => (
            <div className="list-row row-between" key={i.key} style={{ alignItems: "flex-start" }}>
              <div style={{ minWidth: 0 }}>
                <div className="row" style={{ flexWrap: "wrap" }}><span style={{ fontWeight: 600 }}>{i.title}</span>{i.pill && <Pill tone={i.pill.tone}>{i.pill.text}</Pill>}</div>
                <div className="muted">{i.text}</div>
                <div className="faint small">
                  {i.op && <>{plural(i.op.filesAffected, "file")} affected. </>}{when(i.at)}.
                  {i.op?.backupId && <> Safety backup <span className="mono">{i.op.backupId.slice(0, 8)}</span>.</>}
                  {i.op && <> Recovery: {i.op.recovery}.</>}
                </div>
              </div>
              <div className="row">
                {i.op && i.op.filesAffected > 0 && <Button small variant="quiet" onClick={() => inspect(i.op!)}>Files</Button>}
                {i.op && needsRecovery(i.op) && <Button small onClick={() => setTarget(i.op!)}>Recover</Button>}
              </div>
            </div>))}</div>)}
      </Panel>
      {files && (
        <Dialog title={`Files: ${files.op.summary}`} onClose={() => setFiles(null)} actions={<Button variant="primary" onClick={() => setFiles(null)}>Close</Button>}>
          {files.files.length === 0 ? <div className="muted">No files are recorded as still in place for this operation. They may have been removed by an uninstall or recovery.</div> : (
            <>
              <table className="files"><tbody>{files.files.map((f) => <tr key={f.rel}><td className="mono" style={{ textAlign: "left", color: "var(--text)" }}>{f.rel}</td><td>{f.state}{f.hadBackup ? ", original backed up" : ""}</td></tr>)}</tbody></table>
              {files.total > files.files.length && <div className="faint small">Showing {files.files.length} of {files.total}.</div>}
            </>)}
          <div className="faint small" style={{ marginTop: 8 }}>Lists files ModForge recorded as written by this operation and still in place.</div>
        </Dialog>
      )}
      {target && (
        <Dialog title="Recover this operation" onClose={busy ? () => undefined : () => setTarget(null)}
          actions={<><Button variant="quiet" disabled={busy} onClick={() => setTarget(null)}>Cancel</Button><Button variant="primary" disabled={busy} onClick={recover}>{busy ? "Recovering…" : "Roll back"}</Button></>}>
          <p className="muted" style={{ marginTop: 0 }}>{target.summary}</p>
          <p>ModForge will undo only the files it recorded for this operation. Files you changed since are left alone, and any original that was replaced is put back from its safety backup.</p>
        </Dialog>
      )}
    </div>
  );
}
