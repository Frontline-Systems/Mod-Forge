import { useMemo } from "react";
import { saves as api } from "../../lib/api";
import { bytes, plural, when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { Button, Empty, Pill } from "../../components/ui";
import { Icon } from "../../components/Icon";
import { Art } from "../games/shared";
import { PC_GAMES, artName, gameTitle, integrity, useStudio } from "./ctx";

export function Overview() {
  const { saves, locations, backups, caps, go, scan, scanning, select } = useStudio();
  const { data } = useLoad(api.overview);
  const live = saves.filter((s) => !s.missing);
  const detected = PC_GAMES.filter((g) => locations.some((l) => l.gameId === g.id && l.exists));
  const warnings = useMemo(() => {
    const w: { id: string; text: string }[] = [];
    for (const s of saves) {
      const i = integrity(s);
      if (i.tone !== "ok") w.push({ id: s.id, text: `${s.name} (${gameTitle(s.gameId)}): ${i.label.toLowerCase()}` });
    }
    const seen = new Map<string, string>();
    for (const s of live) { const d = seen.get(s.blake3); if (d) w.push({ id: s.id, text: `${s.name} is an exact duplicate of ${d}` }); else seen.set(s.blake3, s.name); }
    return w;
  }, [saves, live]);
  const recent = [...live].sort((a, b) => (b.modified ?? 0) - (a.modified ?? 0)).slice(0, 5);
  const mine = new Set(saves.map((s) => s.id));
  const total = backups.filter((b) => mine.has(b.saveId) && b.backup.kind === "backup");
  const activity = (data?.recentActivity ?? []).slice(0, 6);

  return (
    <div className="ss-page">
      <div className="ss-hero">
        <div>
          <h2>Welcome to Save Studio</h2>
          <p>Find, inspect, back up and compare your PC game saves. Nothing is overwritten without a verified backup first, and nothing here edits a save until its format is validated.</p>
          <div className="row" style={{ marginTop: 14 }}>
            <Button variant="primary" disabled={scanning} onClick={() => scan()}>{scanning ? "Scanning…" : "Scan for Saves"}</Button>
            <Button onClick={() => go("import-export")}>Import Save</Button>
          </div>
        </div>
        <div className="ss-hero-mark" aria-hidden="true"><Icon name="layers" size={64} /></div>
      </div>

      <div className="ss-stats">
        <div><b>{live.length}</b><span>Managed saves</span></div>
        <div><b>{detected.length}</b><span>PC games detected</span></div>
        <div><b>{total.length}</b><span>Available backups</span></div>
        <div className={warnings.length ? "warn" : ""}><b>{warnings.length}</b><span>Integrity warnings</span></div>
      </div>

      <div className="ss-actions">
        {([
          ["Scan for Saves", "search", () => scan()], ["Import Save", "tray", () => go("import-export")], ["Open Save Editor", "sliders", () => go("editor")],
          ["Create Backup", "backups", () => go("backups")], ["Restore Save", "clock", () => go("restore")], ["Compare Saves", "refresh", () => go("compare")],
        ] as const).map(([l, i, f]) => <button key={l} type="button" className="ss-action" onClick={f}><Icon name={i} size={18} />{l}</button>)}
      </div>

      <div className="ss-cols">
        <section>
          <h3 className="ss-h">Recently accessed saves</h3>
          {recent.length === 0 ? <Empty title="No saves tracked yet">Scan for saves, or import a save file.</Empty> : (
            <ul className="ss-list">{recent.map((s) => (
              <li key={s.id}><button type="button" onClick={() => { select(s.id); go("explorer"); }}>
                <span><b className="mono">{s.name}</b><small>{gameTitle(s.gameId)}</small></span>
                <small>{s.modified ? when(new Date(s.modified * 1000).toISOString()) : "—"} · {bytes(s.size)}</small>
              </button></li>
            ))}</ul>
          )}
          <h3 className="ss-h">Recent editing activity</h3>
          {activity.length === 0 ? <p className="muted small">Nothing yet. Editing is not available for any game in this build, so this lists scans, imports, exports, backups and restores.</p> : (
            <ul className="ss-list plain">{activity.map((e) => <li key={e.id}><span>{e.detail}</span><small>{when(e.at)}</small></li>)}</ul>
          )}
        </section>
        <section>
          <h3 className="ss-h">Detected PC games</h3>
          <div className="ss-games">{PC_GAMES.map((g) => {
            const found = locations.filter((l) => l.gameId === g.id && l.exists);
            const n = saves.filter((s) => s.gameId === g.id && !s.missing).length;
            return (
              <button key={g.id} type="button" className="ss-game-mini" onClick={() => go("library")}>
                <div className="ss-thumb"><Art gameId={g.id} name={artName(g.id)} /></div>
                <span><b>{g.name}{g.edition === "PC" ? "" : ` ${g.edition}`}</b><small>{found.length ? plural(n, "save") : "Save folder not found"}</small></span>
              </button>
            );
          })}</div>
          <h3 className="ss-h">Integrity warnings</h3>
          {warnings.length === 0 ? <p className="muted small">No warnings. This only reports what ModForge can check: that the file is there and matches the expected layout.</p> : (
            <ul className="ss-list plain">{warnings.slice(0, 6).map((w) => <li key={w.id + w.text}><span>{w.text}</span><Pill tone="warn">Check</Pill></li>)}</ul>
          )}
        </section>
      </div>

      <h3 className="ss-h">Supported game information</h3>
      <table className="fx">
        <thead><tr><th>Game</th><th>Detect</th><th>Inspect</th><th>Back up and restore</th><th>Edit</th></tr></thead>
        <tbody>{caps.map((g) => {
          const c = (id: string) => g.capabilities.find((x) => x.id === id)?.support;
          const t = (s?: string) => (s === "experimental" ? "Experimental" : s === "read-only" ? "Read-only" : "Not yet");
          return <tr key={g.gameId}><td>{g.name} {g.edition === "PC" ? "" : g.edition}</td><td>{t(c("detect"))}</td><td>{t(c("metadata"))}</td><td>{t(c("backup"))}</td><td>{t(c("edit"))}</td></tr>;
        })}</tbody>
      </table>
      <p className="faint small" style={{ marginTop: 8 }}>Save Studio is for single-player PC saves. Formats come from community descriptions and are not yet confirmed against the games.</p>
    </div>
  );
}
