import { useEffect, useMemo } from "react";
import { saves as api } from "../../lib/api";
import { bytes, plural, when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { Empty } from "../../components/ui";
import { Icon } from "../../components/Icon";
import { Art } from "../games/shared";
import { useApp } from "../../app/AppContext";
import { Scene } from "../overview/Scenes";
import { PC_GAMES, artName, gameTitle, integrity, useStudio } from "./ctx";

const Bolt = () => <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinejoin="round" style={{ color: "var(--ember-hot)" }}><path d="M13 2 4 14h7l-1 8 9-12h-7z" /></svg>;

export function Overview() {
  const { season } = useApp();
  const { saves, locations, backups, caps, go, scan, scanning, select, openedTick } = useStudio();
  const { data: opened, reload: reloadOpened } = useLoad(() => api.recentlyOpened(5));
  useEffect(() => { if (openedTick > 0) void reloadOpened(); }, [openedTick, reloadOpened]);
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
  // Recently accessed = when the user actually opened it in Save Studio, not the file modification date.
  const recent = (opened ?? []).filter((o) => !o.save.missing);
  const mine = new Set(saves.map((s) => s.id));
  const total = backups.filter((b) => mine.has(b.saveId) && b.backup.kind === "backup");
  const activity = (data?.recentActivity ?? []).slice(0, 6);

  const Mini = ({ gameId }: { gameId: string }) => <div className="ss2-thumb"><Art gameId={gameId} name={artName(gameId)} /></div>;
  return (
    <div className="ss-page ss2">
      <section className="ss2-hero">
        <div className="ss2-hero-art" aria-hidden="true"><Scene kind={season ?? "original"} posX={70} /></div>
        <div className="ss2-hero-text">
          <svg className="ss2-logo" viewBox="0 0 64 56" fill="none" strokeLinejoin="round" aria-hidden="true"><path d="M4 52 14 6l18 22L50 6l10 46" stroke="#f2f2f2" strokeWidth="5" /><path d="M16 52 22 30l10 12 10-12 6 22" style={{ stroke: "var(--ember)" }} strokeWidth="5" /></svg>
          <div><div className="ss2-welcome">Welcome to</div><h2>SAVE<span>STUDIO</span></h2><div className="ss2-tag">MANAGE · BACKUP · COMPARE · RESTORE</div></div>
        </div>
      </section>

      <div className="ss2-row">
        <section className="ss2-panel ss2-manage">
          <div className="ss2-manage-ico"><Icon name="layers" size={44} /></div>
          <div style={{ flex: 1 }}>
            <h3>Manage your game saves</h3>
            <p>Find, inspect, back up and compare your PC game saves. Nothing is overwritten without a verified backup first, and nothing here edits a save until its format is validated.</p>
            <div className="row" style={{ marginTop: 14, gap: 10, flexWrap: "wrap" }}>
              <button className="ss2-btn hot" disabled={scanning} onClick={() => scan()}><Icon name="search" size={16} />{scanning ? "Scanning…" : "Scan for Saves"}</button>
              <button className="ss2-btn" onClick={() => go("import-export")}><Icon name="tray" size={16} />Import Save</button>
              <button className="ss2-btn" onClick={() => go("backups")}><Icon name="backups" size={16} />New Backup</button>
            </div>
          </div>
        </section>
        <section className="ss2-panel ss2-quick">
          <h3><Bolt />Quick Actions</h3>
          <div className="ss2-quick-grid">
            {([["Open Editor", "sliders", "editor"], ["Compare", "refresh", "compare"], ["Backup", "backups", "backups"], ["Restore", "clock", "restore"]] as const).map(([l, i, s]) =>
              <button key={l} onClick={() => go(s)}><Icon name={i} size={24} />{l}</button>)}
          </div>
        </section>
      </div>

      <div className="ss2-stats">
        <div className="red"><span><Icon name="gamepad" size={34} /></span><b>{live.length}</b><small>Managed Saves</small></div>
        <div className="blue"><span><svg width="34" height="34" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round"><rect x="3" y="4" width="18" height="12" rx="2" /><path d="M9 20h6M12 16v4" /></svg></span><b>{detected.length}</b><small>PC Games Detected</small></div>
        <div className="green"><span><Icon name="layers" size={34} /></span><b>{total.length}</b><small>Available Backups</small></div>
        <div className="amber"><span><svg width="34" height="34" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinejoin="round"><path d="M12 3 2 20h20z" /><path d="M12 10v5M12 18v.5" strokeLinecap="round" /></svg></span><b>{warnings.length}</b><small>Integrity Warnings</small></div>
      </div>

      <div className="ss2-row two">
        <section className="ss2-panel">
          <div className="ss2-head"><span><Icon name="clock" size={22} /></span><h3>Recently accessed saves</h3><button className="ss2-link" onClick={() => go("saves")}>View All →</button></div>
          {recent.length === 0 ? <Empty title="Nothing opened yet">Saves you open in Save Studio appear here.</Empty> : (
            <ul className="ss2-list">{recent.slice(0, 4).map(({ save: s, openedAt }) => (
              <li key={s.id}><Mini gameId={s.gameId} />
                <span className="ss2-grow"><b className="mono">{s.name}</b><small>{gameTitle(s.gameId)}</small></span>
                <small className="ss2-meta">Opened {when(openedAt)}<br />{bytes(s.size)}</small>
                <button className="ss2-dots" aria-label={`Open ${s.name} in the explorer`} title="Open in Save Explorer" onClick={() => { select(s.id); go("explorer"); }}>···</button>
              </li>))}</ul>)}
        </section>
        <section className="ss2-panel">
          <div className="ss2-head"><span><Icon name="gamepad" size={22} /></span><h3>Detected PC games</h3><button className="ss2-link" onClick={() => go("library")}>Manage Games →</button></div>
          <ul className="ss2-list">{PC_GAMES.map((g) => {
            const found = locations.filter((l) => l.gameId === g.id && l.exists);
            const n = saves.filter((s) => s.gameId === g.id && !s.missing).length;
            return (
              <li key={g.id}><Mini gameId={g.id} /><span className="ss2-grow"><b>{g.name}{g.edition === "PC" ? "" : ` ${g.edition}`}</b><small>{found.length ? plural(n, "save") : "Save folder not found"}</small></span>
                <span className={`ss2-state ${found.length ? "ok" : ""}`} title={found.length ? "Save folder found" : "Save folder not found"}>{found.length ? <Icon name="check" size={14} /> : null}</span></li>);
          })}</ul>
        </section>
      </div>

      <div className="ss2-row two">
        <section className="ss2-panel">
          <div className="ss2-head"><span><Icon name="clock" size={22} /></span><h3>Recent activity</h3></div>
          {activity.length === 0 ? <p className="muted small">Nothing yet. Editing is not available for any game in this build, so this lists scans, imports, exports, backups and restores.</p> : (
            <ul className="ss2-act">{activity.map((e) => <li key={e.id}><span className="ss2-act-ico"><Icon name="check" size={14} /></span><span className="ss2-grow">{e.detail}</span><small>{when(e.at)}</small></li>)}</ul>)}
        </section>
        <section className="ss2-panel">
          <div className="ss2-head"><span className="amber"><Icon name="info" size={22} /></span><h3>Integrity warnings</h3></div>
          {warnings.length === 0 ? <p className="muted small">No warnings. This only reports what ModForge can check: that the file is there and matches the expected layout.</p> : (
            <ul className="ss2-act">{warnings.slice(0, 5).map((w) => <li key={w.id + w.text}><span className="ss2-grow">{w.text}</span><button className="ss2-check" onClick={() => { select(w.id); go("explorer"); }}><Icon name="search" size={14} />Check</button></li>)}</ul>)}
        </section>
      </div>

      <h3 className="ss-h">Supported game information</h3>
      <div className="wk-scroll"><table className="fx">
        <thead><tr><th>Game</th><th>Detect</th><th>Inspect</th><th>Back up and restore</th><th>Edit</th></tr></thead>
        <tbody>{caps.map((g) => {
          const c = (id: string) => g.capabilities.find((x) => x.id === id)?.support;
          const t = (s?: string) => (s === "experimental" ? "Experimental" : s === "read-only" ? "Read-only" : "Not yet");
          return <tr key={g.gameId}><td>{g.name} {g.edition === "PC" ? "" : g.edition}</td><td>{t(c("detect"))}</td><td>{t(c("metadata"))}</td><td>{t(c("backup"))}</td><td>{t(c("edit"))}</td></tr>;
        })}</tbody>
      </table></div>
      <p className="faint small" style={{ marginTop: 8 }}>Save Studio is for single-player PC saves. Formats come from community descriptions and are not yet confirmed against the games.</p>
    </div>
  );
}
