import { pickFolder, saves as api } from "../../lib/api";
import { bytes, plural, when } from "../../lib/format";
import { useApp } from "../../app/AppContext";
import { Button, Pill } from "../../components/ui";
import { Art } from "../games/shared";
import { PC_GAMES, artName, backupsFor, msg, useStudio } from "./ctx";

export function Library() {
  const { saves, locations, backups, caps, scan, scanning, go, reload } = useStudio();
  const { notify, setSetting } = useApp();

  async function locate(gameId: string) {
    try {
      const d = await pickFolder(); if (!d) return;
      await setSetting(`ss_dir_${gameId}`, d);
      await api.scan({ gameId, path: d });
      await reload();
    } catch (e) { notify("error", msg(e)); }
  }
  return (
    <div className="ss-page">
      <div className="ss-head"><h2>Game Library</h2><Button disabled={scanning} onClick={() => scan()}>{scanning ? "Scanning…" : "Scan all games"}</Button></div>
      <p className="muted small" style={{ marginTop: -4 }}>PC games only. Editions are kept separate. Scanning reads folders and never changes a file.</p>
      <div className="ss-cards">{PC_GAMES.map((g) => {
        const locs = locations.filter((l) => l.gameId === g.id);
        const there = locs.filter((l) => l.exists);
        const mine = saves.filter((s) => s.gameId === g.id && !s.missing);
        const last = [...mine].sort((a, b) => (b.modified ?? 0) - (a.modified ?? 0))[0];
        const backed = mine.filter((s) => backupsFor(backups, s.id).length > 0).length;
        const cap = caps.find((c) => c.gameId === g.id)?.capabilities.find((c) => c.id === "edit");
        return (
          <article key={g.id} className="ss-card">
            <Art gameId={g.id} name={artName(g.id)} />
            <div className="ss-card-body">
              <h3>{g.name}</h3>
              <div className="row" style={{ gap: 6 }}><Pill tone="plain">{g.edition === "PC" ? "PC" : g.edition + " edition"}</Pill>{there.length === 0 && <Pill tone="warn">Save folder not found</Pill>}</div>
              <dl className="ss-kv">
                <dt>Save location</dt><dd className="mono small">{(there[0] ?? locs[0])?.path ?? "—"}{there[0]?.custom ? " (your folder)" : ""}</dd>
                <dt>Saves</dt><dd>{mine.length}</dd>
                <dt>Last modified</dt><dd>{last?.modified ? when(new Date(last.modified * 1000).toISOString()) : "—"}</dd>
                <dt>Backups</dt><dd>{mine.length === 0 ? "—" : `${backed} of ${plural(mine.length, "save")} backed up`}</dd>
                <dt>Editing</dt><dd>{cap?.support === "not-supported" ? "Not available" : "Experimental"}</dd>
                {mine.length > 0 && <><dt>Size</dt><dd>{bytes(mine.reduce((a, s) => a + s.size, 0))}</dd></>}
              </dl>
              <div className="row"><Button small onClick={() => locate(g.id)}>Locate Saves</Button><Button small onClick={() => scan(g.id)} disabled={scanning}>Scan</Button><Button small variant="primary" onClick={() => go("saves")}>Manage Saves</Button></div>
            </div>
          </article>
        );
      })}</div>
    </div>
  );
}
