import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { useApp } from "../../app/AppContext";
import { useUpdates } from "../../app/UpdatesContext";
import { Icon } from "../../components/Icon";
import { Button, ErrorBanner, Panel, Pill } from "../../components/ui";
import { api, manage, platform, studio, type Activity, type BackupRecord, type CardGame, type Integration, type Operation, type SupportLevel } from "../../lib/api";
import { pick, useArtwork } from "../../lib/artwork";
import { bytes, originLabel, plural, when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { artHue } from "../games/shared";
import { Banner } from "./Banner";
import { latestBackup, todos } from "./logic";

interface Data { activity: Activity[]; games: CardGame[]; backups: BackupRecord[]; ops: Operation[]; integrations: Integration[]; backupRoot: string }
async function load(): Promise<Data> {
  const [ov, games, backups, ops, integrations] = await Promise.all([api.overview(), manage.overview(), api.backupList(), studio.operations(50), platform.integrations()]);
  return { activity: ov.recentActivity, backupRoot: ov.backupRoot, games, backups, ops, integrations };
}

const short = (n: string) => n.replace("Grand Theft Auto", "GTA");
const COLS: [string, string][] = [["saves.manage", "Saves"], ["saves.edit", "Save editing"], ["graphics", "Graphics"], ["mods", "Mods"], ["repair", "Repair"], ["performance", "Performance"]];
const LEVEL: Record<SupportLevel, string> = { supported: "Supported", experimental: "Experimental", "read-only": "View only", unavailable: "Not yet" };

/** Drawn behind a game that has no downloaded artwork, so the page never looks broken or borrows another game's picture. */
function Fallback({ id }: { id: string }) {
  const h = artHue[id] ?? 220;
  return (
    <svg className="spot-img" viewBox="0 0 1200 420" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
      <defs><linearGradient id={`fb-${id}`} x1="0" x2="1" y1="1" y2="0"><stop offset="0" stopColor={`hsl(${h} 30% 9%)`} /><stop offset="1" stopColor={`hsl(${h} 58% 30%)`} /></linearGradient></defs>
      <rect width="1200" height="420" fill={`url(#fb-${id})`} />
      {[0, 1, 2, 3].map((k) => <path key={k} transform={`translate(${560 + k * 120} ${-30 + k * 26}) scale(${11 - k})`} d="M2 34 13 2l11 17L35 2l11 32h-8.5L33 17l-9 15-9-15-4.5 17z" fill={`hsl(${h} 70% 55%)`} opacity={0.05 + k * 0.025} />)}
    </svg>
  );
}

export function Overview() {
  const nav = useNavigate();
  const { notify, settings } = useApp();
  const { phase } = useUpdates();
  const { art } = useArtwork();
  const { data, error, reload } = useLoad(load);
  const [at, setAt] = useState(0);
  const [scanning, setScanning] = useState(false);

  async function scan() {
    setScanning(true);
    try {
      const r = await api.scanGames();
      notify("ok", r.found === 0 ? "Scan finished. No supported games were found. You can add one by choosing its folder." : `Scan finished. ${plural(r.found, "installation")} found, ${r.new} new.`);
      await reload();
    } catch (e) { notify("error", e instanceof Error ? e.message : String(e)); } finally { setScanning(false); }
  }

  if (error) return <div className="page"><ErrorBanner message={error} /><div style={{ marginTop: 14 }}><Button onClick={() => void reload()}>Try again</Button></div></div>;
  if (!data) return <div role="status" aria-label="Loading"><div className="skel spot-skel" /><div className="page"><div className="skel" /></div></div>;

  const mine = data.games.flatMap((g) => g.installations.map((i) => ({ g, i })));
  const sel = mine[Math.min(at, mine.length - 1)];
  const hero = sel && pick(art, sel.g.id, ["hero", "banner", "cover"]);
  const heroes = mine.map((m) => pick(art, m.g.id, ["hero", "banner", "cover"])).filter(Boolean) as string[];
  const follow = settings.banner_mode === "spotlight";
  const list = todos(data.games, data.ops, data.backups, phase.s === "available" ? phase.release.version : null);
  const last = latestBackup(data.backups);
  const size = data.backups.reduce((a, b) => a + b.totalBytes, 0);

  return (
    <div className="ov">
      <section className="spot" aria-label={sel ? "Your games" : "Get started"}>
        {follow && sel ? (hero ? <img key={hero} className="spot-img" src={hero} alt="" draggable={false} /> : <Fallback id={sel.g.id} />) : <Banner heroes={heroes} />}
        <div className="spot-shade" />
        {sel ? (
          <div className="spot-body">
            <h1>{short(sel.g.name)}</h1>
            <p className="spot-meta">
              <span className={sel.i.valid ? "ok" : "warn"}><Icon name={sel.i.valid ? "check" : "warn"} size={15} />{sel.i.valid ? "Installed" : "Folder needs attention"}</span>
              <span>{sel.i.source === "manual" ? "Added by you" : `Found through ${originLabel[sel.i.origin] ?? sel.i.origin}`}</span>
              <span>{plural(sel.i.installedMods, "mod")} from ModForge</span>
            </p>
            <div className="row"><Button variant="primary" onClick={() => nav(`/library?open=${sel.i.id}`)}>Manage game</Button><Button className="glass" onClick={scan} disabled={scanning}>{scanning ? "Scanning…" : "Scan for games"}</Button></div>
          </div>
        ) : (
          <div className="spot-body">
            <h1>Find your games</h1>
            <p className="spot-lede">ModForge reads your Steam, Epic and Rockstar install records and looks in the usual folders. Scanning never changes a file.</p>
            <div className="row"><Button variant="primary" onClick={scan} disabled={scanning}>{scanning ? "Scanning…" : "Scan for games"}</Button><Button className="glass" onClick={() => nav("/library")}>Choose a folder</Button></div>
          </div>)}
        {mine.length > 1 && (
          <div className="spot-strip" role="tablist" aria-label="Choose a game">{mine.map((m, k) => {
            const pic = pick(art, m.g.id, ["banner", "hero", "cover"]);
            return <button key={m.i.id} role="tab" aria-selected={m === sel} onClick={() => setAt(k)}>{pic ? <img src={pic} alt="" /> : <Fallback id={m.g.id} />}<span>{short(m.g.name)}</span></button>;
          })}</div>)}
      </section>

      <div className="page">
        <div className="cols wide-left">
          <Panel title="Needs your attention">
            {list.length === 0 ? <p className="allclear"><Icon name="check" size={18} />Nothing needs you right now.</p> : (
              <div className="todo">{list.map((t) => (
                <div key={t.id} data-tone={t.tone}><Icon name={t.tone === "info" ? "info" : "warn"} size={18} /><div><b>{t.title}</b><p>{t.text}</p></div><Button small onClick={() => nav(t.to)}>{t.action}</Button></div>))}</div>)}
          </Panel>
          <Panel title="Backups" aside={<Button small variant="quiet" onClick={() => nav("/backups")}>Open</Button>}>
            {last ? <><p className="figure">{when(last.createdAt)}</p><p className="muted" style={{ margin: 0 }}>{last.label}, {last.verified ? "verified" : "not verified"}</p></> : <p className="muted" style={{ margin: 0 }}>You have not made a backup yet.</p>}
            {data.backups.length > 0 && <p className="faint small" style={{ margin: "10px 0 0" }}>{plural(data.backups.length, "copy", "copies")} kept, {bytes(size)}</p>}
          </Panel>
        </div>

        <div style={{ marginTop: 18 }}>
          <Panel title="What works for each game">
            <div className="tablewrap"><table className="matrix"><thead><tr><th scope="col">Game</th>{COLS.map(([, l]) => <th scope="col" key={l}>{l}</th>)}</tr></thead>
              <tbody>{data.integrations.map((g) => <tr key={g.id}><th scope="row">{short(g.name)}</th>{COLS.map(([k]) => { const f = g.features[k]; return <td key={k} data-level={f.level} title={f.note}>{LEVEL[f.level]}</td>; })}</tr>)}</tbody></table></div>
            <p className="faint small" style={{ margin: "12px 0 0" }}>Experimental means it passes automated tests but has not been confirmed on the real game. Point at a cell for details.</p>
          </Panel>
        </div>

        <div style={{ marginTop: 18 }}>
          <Panel title="Recent activity" aside={<Button small variant="quiet" onClick={() => nav("/settings?s=advanced")}>Logs</Button>}>
            {data.activity.length === 0 ? <p className="muted" style={{ margin: 0 }}>Scans, installs and backups will be listed here.</p> : (
              <div className="feed">{data.activity.map((a) => <div key={a.id}><time>{when(a.ts)}</time><span>{a.message}</span>{a.level !== "info" && <Pill tone={a.level === "error" ? "bad" : "warn"}>{a.level === "error" ? "Error" : "Warning"}</Pill>}</div>)}</div>)}
          </Panel>
        </div>
      </div>
    </div>
  );
}
