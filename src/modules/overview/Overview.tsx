import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { api, manage, type CardGame, type CardInstall, type Overview as OverviewData } from "../../lib/api";
import { plural, when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { Icon, type IconName } from "../../components/Icon";
import { ErrorBanner, Pill } from "../../components/ui";
import { Art } from "../games/shared";

type Data = { ov: OverviewData; games: CardGame[]; covers: Record<string, string> };

async function load(): Promise<Data> {
  const [ov, games, covers] = await Promise.all([api.overview(), manage.overview(), manage.covers().catch(() => ({} as Record<string, string>))]);
  return { ov, games, covers };
}

function Stat({ icon, value, label, tone }: { icon: IconName; value: string; label: string; tone?: "ok" | "warn" }) {
  return (
    <div className="ov-stat">
      <span className={`ov-stat-icon ${tone ?? ""}`}><Icon name={icon} size={26} /></span>
      <div><div className="ov-stat-value">{value}</div><div className="ov-stat-label">{label}</div></div>
    </div>
  );
}

function Action({ icon, title, sub, onClick, disabled }: { icon: IconName; title: string; sub: string; onClick: () => void; disabled?: boolean }) {
  return (
    <button className="ov-action" onClick={onClick} disabled={disabled}>
      <span className="ov-action-icon"><Icon name={icon} size={20} /></span>
      <span style={{ flex: 1, textAlign: "left" }}><strong>{title}</strong><span className="ov-action-sub">{sub}</span></span>
      <Icon name="up" size={14} />
    </button>
  );
}

export function Overview() {
  const nav = useNavigate();
  const { notify } = useApp();
  const { data, error, reload } = useLoad<Data>(load);
  const [scanning, setScanning] = useState(false);

  async function scan() {
    setScanning(true);
    try {
      const r = await api.scanGames();
      notify("ok", r.found === 0 ? "Scan finished. No supported games were found automatically." : `Scan finished. ${plural(r.found, "installation")} found, ${r.new} new.`);
      await reload();
    } catch (e) {
      notify("error", e instanceof Error ? e.message : String(e));
    } finally {
      setScanning(false);
    }
  }

  if (error) return <div className="page"><ErrorBanner message={error} /></div>;
  if (!data) return <div className="page" />;
  const { ov, games, covers } = data;
  const s = ov.stats;

  const installs: CardInstall[] = games.flatMap((g) => g.installations);
  const valid = installs.filter((i) => i.valid).length;
  const attention = installs.length - valid;
  const mods = installs.reduce((n, i) => n + i.installedMods, 0);
  const shown = games.flatMap((g) => (g.installations.length ? g.installations.map((i) => ({ g, i })) : [{ g, i: null as CardInstall | null }])).slice(0, 3);

  return (
    <div className="page ov">
      <section className="ov-hero">
        <h1>Welcome <span>back!</span></h1>
        <p>Your complete gaming and modding platform.</p>
        <p className="ov-tag">Build. Mod. Play. with <span>ModForge</span>.</p>
        <button className="ov-cta" onClick={() => nav("/library")}>Browse Your Games <Icon name="up" size={14} /></button>
      </section>

      <section className="ov-stats">
        <Stat icon="library" value={String(valid)} label={valid === 1 ? "Game installed" : "Games installed"} />
        <Stat icon="downloads" value={String(mods)} label={mods === 1 ? "Mod installed" : "Mods installed"} />
        <Stat icon="check" value={installs.length === 0 ? "No games yet" : attention ? `${attention} need${attention === 1 ? "s" : ""} attention` : "All folders valid"}
          label="Game folders" tone={installs.length === 0 ? undefined : attention ? "warn" : "ok"} />
        <Stat icon="backups" value={s.lastBackupAt ? when(s.lastBackupAt) : "None yet"} label="Last backup" />
      </section>

      <div className="ov-cols">
        <section className="ov-card">
          <div className="ov-card-head"><h2>Your Games</h2><button className="ov-link" onClick={() => nav("/library")}>View All Games</button></div>
          <div className="ov-games">
            {shown.map(({ g, i }) => (
              <article className="ov-game" key={g.id + (i?.id ?? "x")}>
                <Art gameId={g.id} name={g.name.replace("Grand Theft Auto", "GTA")} src={covers[g.id]} />
                <div className="ov-game-body">
                  <strong>{g.name}</strong>
                  <div className="ov-game-status">
                    {!i ? <Pill>Not recorded</Pill> : i.valid ? <Pill tone="ok">Installed</Pill> : <Pill tone="bad">{i.folderExists ? "Folder invalid" : "Folder missing"}</Pill>}
                    {i && <span className="faint small">{plural(i.installedMods, "mod")}</span>}
                  </div>
                  <div className="row" style={{ gap: 6 }}><button className="btn" onClick={() => nav("/library")}>Locate Folder</button><button className="btn ov-manage" disabled={!i} onClick={() => nav("/library")}>Manage Game</button></div>
                </div>
              </article>
            ))}
          </div>
        </section>

        <section className="ov-card">
          <div className="ov-card-head"><h2>Quick Actions</h2></div>
          <div className="ov-actions">
            <Action icon="refresh" title={scanning ? "Scanning…" : "Scan for Games"} sub="Automatically find installed games" onClick={scan} disabled={scanning} />
            <Action icon="plus" title="Add Game" sub="Manually add a game installation" onClick={() => nav("/library")} />
            <Action icon="downloads" title="Install New Mods" sub="Browse and install mods safely" onClick={() => nav("/installer")} />
            <Action icon="backups" title="Open Repair Centre" sub="Fix and restore your games" onClick={() => nav("/repair")} />
          </div>
        </section>

        <section className="ov-card">
          <div className="ov-card-head"><h2>Recent Activity</h2><button className="ov-link" onClick={() => nav("/settings")}>View All Activity</button></div>
          {ov.recentActivity.length === 0 ? <div className="muted small">Nothing yet. Scans, backups and installs will appear here.</div> : (
            <div className="ov-list">
              {ov.recentActivity.slice(0, 6).map((a) => (
                <div className="ov-row" key={a.id}>
                  <span style={{ minWidth: 0 }}>{a.level !== "info" && <Pill tone={a.level === "error" ? "bad" : "warn"}>{a.level === "error" ? "Error" : "Warning"}</Pill>} {a.message}</span>
                  <span className="faint small" style={{ whiteSpace: "nowrap" }}>{when(a.ts)}</span>
                </div>
              ))}
            </div>)}
        </section>

        <section className="ov-card">
          <div className="ov-card-head"><h2>System Status</h2><button className="ov-link" onClick={() => nav("/settings")}>View Details</button></div>
          <div className="ov-list">
            <div className="ov-row"><span>Database</span><Pill tone="ok">Connected</Pill></div>
            <div className="ov-row"><span>Backups</span>{s.backups === 0 ? <Pill>None yet</Pill> : s.lastBackupVerified ? <Pill tone="ok">Last one verified</Pill> : <Pill tone="bad">Needs checking</Pill>}</div>
            <div className="ov-row"><span>Game folders</span>{installs.length === 0 ? <Pill>None recorded</Pill> : attention ? <Pill tone="warn">{attention} need attention</Pill> : <Pill tone="ok">Valid</Pill>}</div>
            <div className="ov-row"><span>Updates</span><button className="ov-link" onClick={() => nav("/settings")}>Check in Settings</button></div>
          </div>
        </section>
      </div>
      <div className="faint small" style={{ marginTop: 14 }}>ModForge Alpha {ov.version}</div>
    </div>
  );
}
