import { useState } from "react";
import { studio, type Operation, type RevertReport } from "../../lib/api";
import { opLabel, plural, when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { Button, Dialog, Empty, ErrorBanner, Panel, Pill } from "../../components/ui";
import { msg } from "./shared";

const tone = { succeeded: "ok", failed: "bad", interrupted: "warn", rolled_back: "plain", running: "warn" } as const;
const label = { succeeded: "Succeeded", failed: "Failed", interrupted: "Interrupted", rolled_back: "Rolled back", running: "Running" } as const;

export function History() {
  const { notify } = useApp();
  const { data, error, reload } = useLoad(() => studio.operations(100));
  const [target, setTarget] = useState<Operation | null>(null);
  const [busy, setBusy] = useState(false);
  const [done, setDone] = useState<RevertReport | null>(null);

  const needsRecovery = (o: Operation) =>
    o.kind !== "mod_import" && o.kind !== "mod_uninstall" && (o.status === "interrupted" || (o.status === "failed" && o.recovery.includes("incomplete")));

  async function recover() {
    if (!target) return;
    setBusy(true);
    try { setDone(await studio.recover(target.id)); setTarget(null); await reload(); }
    catch (e) { notify("error", msg(e)); setTarget(null); } finally { setBusy(false); }
  }

  const pending = (data ?? []).filter(needsRecovery);

  return (
    <div className="stack">
      {error && <ErrorBanner message={error} />}
      {pending.length > 0 && <div className="banner warn"><strong>{plural(pending.length, "operation")} did not finish.</strong> The files ModForge wrote for them are recorded. Use Recover on each to undo them safely.</div>}
      {done && <div className={`banner ${done.failed.length ? "warn" : "ok"}`}>Recovery finished: {done.removed} removed, {done.restored} restored{done.leftAlone.length ? `, ${done.leftAlone.length} changed since and left alone` : ""}{done.failed.length ? `. Problems: ${done.failed.join("; ")}` : ""}.</div>}
      <Panel title="Operation history" aside={<Button small variant="quiet" onClick={() => void reload()}>Refresh</Button>}>
        {!data || data.length === 0 ? (
          <Empty title="No operations yet">Preparing a mods folder, importing, installing and uninstalling mods are recorded here with their outcome and recovery status.</Empty>
        ) : (
          <div className="list">
            {data.map((o) => (
              <div className="list-row row-between" key={o.id} style={{ alignItems: "flex-start" }}>
                <div style={{ minWidth: 0 }}>
                  <div className="row" style={{ flexWrap: "wrap" }}>
                    <span style={{ fontWeight: 600 }}>{opLabel[o.kind] ?? o.kind}</span>
                    <Pill tone={tone[o.status]}>{label[o.status]}</Pill>
                    <span className="faint small">{o.gameId === "gta5-legacy" ? "GTA V Legacy" : o.gameId}</span>
                  </div>
                  <div className="muted">{o.summary}</div>
                  <div className="faint small">
                    {plural(o.filesAffected, "file")} affected. {when(o.startedAt)}.
                    {o.backupId && <> Safety backup <span className="mono">{o.backupId.slice(0, 8)}</span>.</>}
                    {" "}Recovery: {o.recovery}.
                  </div>
                </div>
                {needsRecovery(o) && <Button small onClick={() => setTarget(o)}>Recover</Button>}
              </div>
            ))}
          </div>
        )}
      </Panel>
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
