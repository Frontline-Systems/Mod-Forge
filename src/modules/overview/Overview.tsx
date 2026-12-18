import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { api, manage, saves as savesApi, type BackupRecord, type CardGame, type CardInstall, type Overview as OverviewData, type SaveRecord } from "../../lib/api";
import { bytes, plural, when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { Icon, type IconName } from "../../components/Icon";
import { ErrorBanner, Pill } from "../../components/ui";
import { Art } from "../games/shared";
import { pick, useArtwork } from "../../lib/artwork";

type Data = { ov: OverviewData; games: CardGame[]; saves: SaveRecord[]; backups: BackupRecord[] };

async function load(): Promise<Data> {
  const [ov, games, saves, backups] = await Promise.all([api.overview(), manage.overview(), savesApi.list().catch(() => []), api.backupList().catch(() => [])]);
  return { ov, games, saves, backups };
}

function Stat({ icon, value, label }: { icon: IconName; value: string; label: string }) {
  return (
    <div className="ov2-stat">
      <span className="ov2-stat-icon"><Icon name={icon} size={30} /></span>
      <div><div className="ov2-stat-label">{label}</div><div className="ov2-stat-value">{value}</div></div>
    </div>
  );
}

function Head({ icon, title, sub, link, onLink }: { icon: IconName; title: string; sub?: string; link?: string; onLink?: () => void }) {
  return (
    <div className="ov2-head">
      <span className="ov2-head-icon"><Icon name={icon} size={30} /></span>
      <div style={{ flex: 1 }}><h2>{title}</h2>{sub && <p>{sub}</p>}</div>
      {link && <button className="ov2-link" onClick={onLink}>{link} →</button>}
    </div>
  );
}

function Tile({ icon, title, sub, onClick }: { icon: IconName; title: string; sub: string; onClick: () => void }) {
  return (
    <button className="ov2-tile" onClick={onClick}>
      <span className="ov2-tile-icon"><Icon name={icon} size={26} /></span>
      <span><strong>{title}</strong><small>{sub}</small></span>
    </button>
  );
}

const iconFor = (msg: string): IconName => /backup/i.test(msg) ? "backups" : /scan|found/i.test(msg) ? "search" : /restor|repair/i.test(msg) ? "wrench" : /install|mod/i.test(msg) ? "layers" : /save/i.test(msg) ? "file" : "check";

export function Overview() {
  const nav = useNavigate();
  const { notify } = useApp();
  const { art } = useArtwork();
  const { data, error, reload } = useLoad<Data>(load);
  const [scanning, setScanning] = useState(false);

  async function scan() {
    setScanning(true);
    try {
      const r = await api.scanGames();
      notify("ok", r.found === 0 ? "Scan finished. No supported games were found automatically." : `Scan finished. ${plural(r.found, "installation")} found, ${r.new} new.`);
      await reload();
    } catch (e) { notify("error", e instanceof Error ? e.message : String(e)); } finally { setScanning(false); }
  }

  if (error) return <div className="page"><ErrorBanner message={error} /></div>;
  if (!data) return <div className="page" />;
  const { ov, games, saves, backups } = data;
  const installs: CardInstall[] = games.flatMap((g) => g.installations);
  const valid = installs.filter((i) => i.valid).length;
  const attention = installs.length - valid;
  const mods = installs.reduce((n, i) => n + i.installedMods, 0);
  const liveSaves = saves.filter((s) => !s.missing);
  const warnSaves = saves.filter((s) => s.missing || s.identified !== "matches").length;
  const backupBytes = backups.reduce((a, b) => a + b.totalBytes, 0);
  const cards = games.flatMap((g) => (g.installations.length ? g.installations.map((i) => ({ g, i })) : [])).slice(0, 4);
  const heroes = games.filter((g) => g.installations.length).map((g) => pick(art, g.id, ["hero", "banner", "cover"])).filter(Boolean).slice(0, 3) as string[];

  return (
    <div className="page ov2">
      <div className="ov2-main">
        <section className="ov2-hero">
          <div className="ov2-hero-art" aria-hidden="true">{heroes.map((src) => <img key={src} src={src} alt="" />)}</div>
          <div className="ov2-hero-text">
            <svg className="ov2-hero-logo" viewBox="0 0 48 36" aria-hidden="true">
              <defs><linearGradient id="mfg2" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stopColor="#ff4a3d" /><stop offset="1" stopColor="#a30f16" /></linearGradient></defs>
              <path fill="url(#mfg2)" d="M2 34 13 2l11 17L35 2l11 32h-8.5L33 17l-9 15-9-15-4.5 17z" />
            </svg>
            <div>
              <div className="ov2-welcome">Welcome to</div>
              <h1>MOD<span>FORGE</span></h1>
              <div className="ov2-tag">Build. Mod. Play.</div>
              <p>The all-in-one PC gaming and modding platform.</p>
            </div>
          </div>
        </section>

        <section className="ov2-stats">
          <Stat icon="gamepad" label="Games" value={String(valid)} />
          <Stat icon="layers" label="Installed Mods" value={String(mods)} />
          <Stat icon="file" label="Managed Saves" value={String(liveSaves.length)} />
          <Stat icon="backups" label="Backups" value={String(ov.stats.backups)} />
          <Stat icon="wrench" label="Repairs" value={String(ov.recentActivity.filter((a) => /repair|restor/i.test(a.message)).length)} />
          <Stat icon="downloads" label="Downloads" value="0" />
        </section>

        <section className="ov2-quick">
          <div className="ov2-quick-title"><Icon name="plus" size={26} /><div><strong>Quick Actions</strong><small>Common tasks and tools</small></div></div>
          <button className="ov2-qa primary" onClick={() => nav("/library")}><Icon name="plus" size={16} />Add Game</button>
          <button className="ov2-qa" onClick={scan} disabled={scanning}><Icon name="search" size={16} />{scanning ? "Scanning…" : "Scan for Games"}</button>
          <button className="ov2-qa" onClick={() => nav("/installer")}><Icon name="layers" size={16} />Install Mod</button>
          <button className="ov2-qa" onClick={() => nav("/repair")}><Icon name="wrench" size={16} />Repair Game</button>
          <button className="ov2-qa" onClick={() => nav("/saves")}><Icon name="file" size={16} />Open Save Studio</button>
        </section>

        <section className="ov2-panel">
          <Head icon="gamepad" title="My Games Library" sub="Your installed games, mods and saves at a glance." link="View All Games" onLink={() => nav("/library")} />
          {cards.length === 0 ? <p className="muted">No games recorded yet. Use Scan for Games or Add Game.</p> : (
            <div className="ov2-games">{cards.map(({ g, i }) => {
              const n = liveSaves.filter((s) => s.gameId === g.id).length;
              return (
                <article className="ov2-game" key={g.id + i.id}>
                  <Art gameId={g.id} name={g.name.replace("Grand Theft Auto", "GTA")} />
                  <div className="ov2-game-body">
                    <div>{i.valid ? <Pill tone="ok">Installed</Pill> : <Pill tone="bad">{i.folderExists ? "Folder invalid" : "Folder missing"}</Pill>}</div>
                    <div className="ov2-game-meta">{plural(i.installedMods, "Mod")} · {plural(n, "Save")}</div>
                    <button className="ov2-manage" onClick={() => nav("/library")}>Manage Game →</button>
                  </div>
                </article>
              );
            })}</div>
          )}
        </section>

        <div className="ov2-two">
          <section className="ov2-panel">
            <Head icon="clock" title="Recent Activity" sub="Your latest actions in ModForge." link="View All" onLink={() => nav("/settings?s=advanced")} />
            {ov.recentActivity.length === 0 ? <p className="muted small">Nothing yet. Scans, backups and installs will appear here.</p> : (
              <div className="ov2-act">{ov.recentActivity.slice(0, 6).map((a) => (
                <div key={a.id}><span className="ov2-act-icon"><Icon name={iconFor(a.message)} size={16} /></span><span className="ov2-act-text">{a.message}</span><small>{when(a.ts)}</small></div>
              ))}</div>
            )}
          </section>
          <section className="ov2-panel">
            <Head icon="layers" title="Mod Management" sub="Install, manage and organise your mods." />
            <div className="ov2-tiles">
              <Tile icon="layers" title="Installed Mods" sub={`${plural(mods, "mod")} installed`} onClick={() => nav("/installer")} />
              <Tile icon="downloads" title="Mod Installer" sub="Install mods safely" onClick={() => nav("/installer")} />
              <div className="ov2-tile soon" title="Not available yet"><span className="ov2-tile-icon"><Icon name="refresh" size={26} /></span><span><strong>Mod Updates</strong><small>Coming soon</small></span></div>
              <Tile icon="gamepad" title="Mod Library" sub="Mods by game" onClick={() => nav("/library")} />
            </div>
          </section>
        </div>
      </div>

      <aside className="ov2-side">
        <section className="ov2-panel">
          <Head icon="check" title="System Status" sub={attention || warnSaves ? "Some items need attention." : "Everything ModForge can check looks fine."} />
          <div className="ov2-status">
            <div><span>Game folders</span>{installs.length === 0 ? <Pill>None recorded</Pill> : attention ? <Pill tone="warn">{attention} need attention</Pill> : <Pill tone="ok">All valid</Pill>}</div>
            <div><span>Backups</span>{ov.stats.backups === 0 ? <Pill>None yet</Pill> : ov.stats.lastBackupVerified ? <Pill tone="ok">Last one verified</Pill> : <Pill tone="bad">Needs checking</Pill>}</div>
            <div><span>Save integrity</span>{saves.length === 0 ? <Pill>No saves</Pill> : warnSaves ? <Pill tone="warn">{warnSaves} to check</Pill> : <Pill tone="ok">Consistent</Pill>}</div>
            <div><span>Last backup</span><small>{ov.stats.lastBackupAt ? when(ov.stats.lastBackupAt) : "None yet"}</small></div>
          </div>
        </section>
        <section className="ov2-panel">
          <Head icon="folder" title="Storage Overview" sub="Space used by your ModForge backups." />
          <div className="ov2-storage"><b>{bytes(backupBytes)}</b><span>{plural(backups.length, "backup")}</span></div>
          <p className="faint small" style={{ margin: "6px 0 0" }}>Stored in <span className="mono">{ov.backupRoot}</span></p>
        </section>
        <section className="ov2-panel">
          <Head icon="sliders" title="PC Performance" sub="Live CPU, RAM and GPU monitoring is coming soon." />
          <div className="ov2-gauges">{["CPU", "RAM", "GPU"].map((n) => <div className="ov2-gauge" key={n}><i />{n}<br />Not available</div>)}</div>
        </section>
        <section className="ov2-panel">
          <Head icon="studio" title="Featured Tools" sub="Essential ModForge features." />
          <div className="ov2-feat">
            <Tile icon="file" title="Save Studio" sub="Find, inspect, back up and compare saves" onClick={() => nav("/saves")} />
            <Tile icon="studio" title="Game File Studio" sub="Browse and manage game files safely" onClick={() => nav("/studio")} />
            <Tile icon="wrench" title="Repair Centre" sub="Fix missing or damaged files" onClick={() => nav("/repair")} />
          </div>
        </section>
        <div className="faint small" style={{ textAlign: "center" }}>ModForge Alpha {ov.version}</div>
      </aside>
    </div>
  );
}
