import { useMemo } from "react";
import { Art } from "../games/shared";
import { bytes, when } from "../../lib/format";
import { PC_GAMES, SupportPill, artName, backupsFor, gameTitle, profileOf, slotOf, suggestSave, useStudio } from "./ctx";

/** The same game + save selector on every workspace. Selection is remembered between sessions and across workspaces. */
export function SelectorBar({ showCapability = "read" }: { showCapability?: "read" | "edit" }) {
  const { saves, caps, backups, selected, select, pending } = useStudio();
  const cur = saves.find((s) => s.id === selected && !s.missing) ?? null;
  const gameId = cur?.gameId ?? "";
  const live = useMemo(() => saves.filter((s) => !s.missing), [saves]);
  const forGame = (g: string) => live.filter((s) => s.gameId === g);
  const suggested = suggestSave(live, gameId || undefined);
  const cap = caps.find((c) => c.gameId === gameId)?.capabilities.find((c) => c.id === showCapability);
  const bks = cur ? backupsFor(backups, cur.id) : [];
  const n = cur ? pending[cur.id]?.length ?? 0 : 0;

  const changeGame = (g: string) => { const first = suggestSave(live, g); select(first?.id ?? null); };
  const slot = cur ? slotOf(cur.name) : null;
  const edition = PC_GAMES.find((g) => g.id === gameId)?.edition;

  return (
    <section className="ss2-panel wk-sel" aria-label="Game and save selection">
      <div className="wk-sel-art">{cur ? <Art gameId={cur.gameId} name={artName(cur.gameId)} /> : <span className="faint small">No save</span>}</div>
      <div className="wk-sel-pick">
        <label>Game
          <select className="select" value={gameId} onChange={(e) => changeGame(e.target.value)} aria-label="Game">
            <option value="">Choose a game…</option>
            {PC_GAMES.map((g) => <option key={g.id} value={g.id} disabled={forGame(g.id).length === 0}>{gameTitle(g.id)}{forGame(g.id).length === 0 ? " (no saves found)" : ""}</option>)}
          </select></label>
        <label>Save
          <select className="select" value={cur?.id ?? ""} onChange={(e) => select(e.target.value || null)} aria-label="Save" disabled={!gameId}>
            <option value="">{gameId ? "Choose a save…" : "Choose a game first"}</option>
            {forGame(gameId).map((s) => <option key={s.id} value={s.id}>{s.name}{profileOf(s.path) ? ` — ${profileOf(s.path)}` : ""}</option>)}
          </select></label>
        {!cur && suggested && <button type="button" className="ss2-link" onClick={() => select(suggested.id)} title="Most recently modified recognised save. Nothing is selected for you.">Use suggested: {suggested.name} ({gameTitle(suggested.gameId)})</button>}
        {!cur && !suggested && <span className="faint small">No saves found yet. Scan from the overview, or import a save.</span>}
      </div>
      {cur && (
        <dl className="wk-sel-info">
          <div><dt>Game</dt><dd>{gameTitle(cur.gameId)}</dd></div>
          <div><dt>Edition</dt><dd>{edition === "PC" ? "PC" : edition}</dd></div>
          <div><dt>Profile folder</dt><dd className="mono">{profileOf(cur.path) || "—"}</dd></div>
          <div><dt>Slot</dt><dd>{slot ? `${slot} (from file name)` : "—"}</dd></div>
          <div><dt>Save file</dt><dd className="mono">{cur.name}</dd></div>
          <div><dt>Modified</dt><dd>{cur.modified ? when(new Date(cur.modified * 1000).toISOString()) : "—"}</dd></div>
          <div><dt>Size</dt><dd>{bytes(cur.size)}</dd></div>
          <div><dt>{showCapability === "edit" ? "Editing" : "Reading"}</dt><dd>{cap ? <SupportPill s={cap.support} /> : "—"}</dd></div>
          <div><dt>Backups</dt><dd>{bks.length ? `${bks.length} (latest ${when(bks[0].createdAt)})` : "None yet"}</dd></div>
          <div><dt>Staged changes</dt><dd>{n}</dd></div>
        </dl>
      )}
    </section>
  );
}
