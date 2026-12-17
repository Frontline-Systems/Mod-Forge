import { useState } from "react";
import { api, pickFolder, type GameEntry, type Installation, type Validation } from "../../lib/api";
import { originLabel, plural } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { Icon } from "../../components/Icon";
import { Button, Dialog, Empty, ErrorBanner, PageHead, Pill } from "../../components/ui";

interface Pending { game: GameEntry; path: string; validation: Validation }

export function Library() {
  const { notify } = useApp();
  const { data: games, error, reload } = useLoad(api.listGames);
  const [scanning, setScanning] = useState(false);
  const [pending, setPending] = useState<Pending | null>(null);
  const fail = (e: unknown) => notify("error", e instanceof Error ? e.message : String(e));

  async function scan() {
    setScanning(true);
    try {
      const r = await api.scanGames();
      notify("ok", r.found === 0 ? "Scan finished. Nothing was found automatically. You can locate a folder yourself." : `Scan finished. ${plural(r.found, "installation")} found, ${r.new} new.`);
      await reload();
    } catch (e) { fail(e); } finally { setScanning(false); }
  }

  async function locate(game: GameEntry) {
    try {
      const path = await pickFolder();
      if (!path) return;
      setPending({ game, path, validation: await api.validateGamePath(game.id, path) });
    } catch (e) { fail(e); }
  }

  async function confirmAdd() {
    if (!pending) return;
    try {
      await api.addInstallation(pending.game.id, pending.path);
      notify("ok", `${pending.game.name} folder added.`);
      setPending(null);
      await reload();
    } catch (e) { fail(e); }
  }

  async function remove(i: Installation) {
    try { await api.removeInstallation(i.id); await reload(); } catch (e) { fail(e); }
  }

  return (
    <div className="page">
      <PageHead
        title="Game Library"
        lede="ModForge finds supported games by looking at common install locations and your launchers. It only reads; it never changes game files."
        actions={<Button variant="primary" onClick={scan} disabled={scanning}><Icon name="refresh" size={16} />{scanning ? "Scanning…" : "Scan for games"}</Button>}
      />
      {error && <ErrorBanner message={error} />}
      <div className="list">
        {games?.map((g) => (
          <section className="list-row" key={g.id} style={{ padding: "22px 0" }}>
            <div className="row-between" style={{ alignItems: "flex-start" }}>
              <div>
                <div className="row"><h2 className="section-title" style={{ fontSize: 17 }}>{g.name}</h2>
                  {g.installations.length === 0 ? <Pill>Not recorded</Pill> : g.installations.some((i) => i.validated) ? <Pill tone="ok">Found</Pill> : <Pill tone="warn">Needs attention</Pill>}
                </div>
                <div className="muted">{g.description}</div>
              </div>
              <Button small onClick={() => locate(g)}><Icon name="folder" size={15} />Locate folder</Button>
            </div>
            {g.installations.length === 0 ? (
              <Empty title="No folder recorded">Run a scan, or choose the folder where {g.name} is installed.</Empty>
            ) : (
              <div className="list" style={{ marginTop: 10 }}>
                {g.installations.map((i) => (
                  <div className="list-row row-between" key={i.id}>
                    <div style={{ minWidth: 0 }}>
                      <div className="mono">{i.path}</div>
                      <div className="row small" style={{ gap: 8, marginTop: 4 }}>
                        <Pill tone="plain">{i.source === "manual" ? "Chosen by you" : "Detected"}</Pill>
                        <span className="faint">{originLabel[i.origin] ?? i.origin}</span>
                        {!i.validated && <Pill tone="warn">Folder moved or changed</Pill>}
                      </div>
                    </div>
                    <Button variant="quiet" small title="Removes this entry from ModForge only. Game files are not touched." onClick={() => remove(i)}>Remove entry</Button>
                  </div>
                ))}
              </div>
            )}
          </section>
        ))}
      </div>

      {pending && (
        <Dialog
          title={`Add ${pending.game.name} folder`}
          onClose={() => setPending(null)}
          actions={
            <>
              <Button variant="quiet" onClick={() => setPending(null)}>Cancel</Button>
              <Button onClick={async () => { const g = pending.game; setPending(null); await locate(g); }}>Choose a different folder</Button>
              <Button variant="primary" disabled={!pending.validation.valid} onClick={confirmAdd}>Add folder</Button>
            </>
          }
        >
          <div className="mono muted" style={{ marginBottom: 14 }}>{pending.path}</div>
          <div className="list">
            {pending.validation.checks.map((c) => (
              <div className="list-row row-between" key={c.label} style={{ padding: "8px 0" }}>
                <span>{c.label}</span>
                <span className="row small" style={{ gap: 8 }}>
                  <span className="faint">{c.required ? "Required" : "Optional"}</span>
                  {c.passed ? <Pill tone="ok">Yes</Pill> : <Pill tone={c.required ? "bad" : "warn"}>No</Pill>}
                </span>
              </div>
            ))}
          </div>
          <div className={`banner ${pending.validation.valid ? "ok" : ""}`} style={{ marginTop: 16 }}>
            {pending.validation.valid ? "This looks like a valid installation. ModForge will only record its location." : `This folder does not look like ${pending.game.name}.`}
          </div>
        </Dialog>
      )}
    </div>
  );
}
