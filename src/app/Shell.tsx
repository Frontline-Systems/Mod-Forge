import { useMemo, useState, type FormEvent } from "react";
import { Link, Outlet, useLocation, useNavigate, useSearchParams } from "react-router-dom";
import { SECTIONS } from "../modules/settings/sections";
import { inDesktopShell } from "../lib/api";
import { Icon } from "../components/Icon";
import type { IconName } from "../components/Icon";
import { useApp } from "./AppContext";
import { SeasonFX } from "./SeasonFX";

async function win(action: "minimize" | "toggleMaximize" | "close") {
  if (!inDesktopShell()) return;
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  const w = getCurrentWindow();
  if (action === "minimize") await w.minimize(); else if (action === "close") await w.close(); else await w.toggleMaximize();
}

interface NavItem { label: string; to?: string; icon: IconName; note?: string; match: (path: string, search: string) => boolean }
const at = (p: string) => (path: string) => path.startsWith(p);
const NAV: { title: string | null; items: NavItem[] }[] = [
  { title: null, items: [
    { label: "Overview", to: "/overview", icon: "home", match: at("/overview") },
    { label: "Games", to: "/library", icon: "gamepad", match: at("/library") },
    { label: "Save Studio", to: "/saves", icon: "grid", match: at("/saves") },
    { label: "Downloads", to: "/downloads", icon: "tray", match: at("/downloads") },
  ] },
  { title: null, items: [
    { label: "Game File Studio", to: "/studio", icon: "studio", match: at("/studio") },
    { label: "Mod Installer", to: "/installer", icon: "plus", match: at("/installer") },
    { label: "Installed Mods", to: "/installer", icon: "layers", match: () => false },
    { label: "Repair Centre", to: "/repair", icon: "wrench", match: at("/repair") },
    { label: "Runtime Centre", to: "/runtime", icon: "terminal", match: at("/runtime") },
    { label: "ModForge Live", to: "/live", icon: "gamepad", match: at("/live") },
    { label: "Backups", to: "/backups", icon: "backups", match: at("/backups") },
  ] },
  { title: null, items: [
    { label: "FiveM Centre", icon: "terminal", note: "Soon", match: () => false },
    { label: "Audio Studio", icon: "sliders", note: "Soon", match: () => false },
    { label: "ModForge Store", icon: "tray", note: "Soon", match: () => false },
  ] },
  { title: null, items: [
    { label: "Settings", to: "/settings", icon: "gear", match: (p) => p.startsWith("/settings") },
    { label: "Logs & Diagnostics", to: "/settings?s=advanced", icon: "info", match: () => false },
    { label: "About ModForge", to: "/settings?s=about", icon: "info", match: () => false },
  ] },
];

function TopBar() {
  const nav = useNavigate();
  const loc = useLocation();
  const { crumb } = useApp();
  const [q, setQ] = useState("");
  const title = NAV.flatMap((g) => g.items).find((i) => i.match(loc.pathname, loc.search))?.label ?? "ModForge";
  const submit = (e: FormEvent) => { e.preventDefault(); nav(q.trim() ? `/library?q=${encodeURIComponent(q.trim())}` : "/library"); };
  return (
    <header className="topbar" data-tauri-drag-region>
      <div className="tb-nav">
        <button className="tb-btn" aria-label="Back" title="Back" onClick={() => nav(-1)}><Icon name="up" size={16} /></button>
        <button className="tb-btn" aria-label="Forward" title="Forward" onClick={() => nav(1)}><Icon name="up" size={16} /></button>
      </div>
      <div className="topbar-title" data-tauri-drag-region>{title}{crumb && <><span className="crumb-sep">›</span><span className="crumb">{crumb}</span></>}</div>
      <form className="topbar-search" onSubmit={submit} role="search">
        <Icon name="search" size={16} /><input aria-label="Search games" placeholder="Search your games…" value={q} onChange={(e) => setQ(e.target.value)} />
      </form>
      <div className="topbar-right" data-tauri-drag-region>
        <button className="tb-btn" aria-label="Notifications" title="Notification settings" onClick={() => nav("/settings?s=notifications")}><Icon name="bell" size={18} /></button>
        <button className="tb-btn" aria-label="Profiles" title="Profiles" onClick={() => nav("/profiles")}><Icon name="profiles" size={18} /></button>
        <button className="tb-btn" aria-label="Settings" title="Settings" onClick={() => nav("/settings")}><Icon name="gear" size={18} /></button>
        <span className="tb-sep" />
        <button className="tb-btn win" aria-label="Minimise" onClick={() => void win("minimize")}><svg width="12" height="12" viewBox="0 0 12 12"><path d="M1 6h10" stroke="currentColor" strokeWidth="1.3" /></svg></button>
        <button className="tb-btn win" aria-label="Maximise" onClick={() => void win("toggleMaximize")}><svg width="12" height="12" viewBox="0 0 12 12"><rect x="1.5" y="1.5" width="9" height="9" fill="none" stroke="currentColor" strokeWidth="1.3" /></svg></button>
        <button className="tb-btn win close" aria-label="Close" onClick={() => void win("close")}><svg width="12" height="12" viewBox="0 0 12 12"><path d="M1.5 1.5l9 9M10.5 1.5l-9 9" stroke="currentColor" strokeWidth="1.3" /></svg></button>
      </div>
    </header>
  );
}

/** While Settings is open its categories replace the main menu, until the user exits Settings. */
function SettingsRail() {
  const nav = useNavigate();
  const loc = useLocation();
  const [params, setParams] = useSearchParams();
  const [q, setQ] = useState("");
  const current = params.get("s") ?? "general";
  const shown = useMemo(() => SECTIONS.filter((x) => !q.trim() || `${x.label} ${x.words}`.toLowerCase().includes(q.trim().toLowerCase())), [q]);
  const exit = () => (loc.key === "default" ? nav("/overview") : nav(-1));
  return (
    <>
      <button className="set-exit" onClick={exit}><Icon name="up" size={16} />Exit Settings</button>
      <div className="set-search"><Icon name="search" size={16} /><input aria-label="Search settings" placeholder="Search settings…" value={q} onChange={(e) => setQ(e.target.value)} /></div>
      <div className="nav-group" style={{ marginTop: 4 }}>
        {shown.map((x) => (
          <button key={x.id} className={`set-item ${current === x.id ? "on" : ""}`} aria-current={current === x.id} onClick={() => setParams({ s: x.id }, { replace: true })}><Icon name={x.icon} size={19} />{x.label}</button>
        ))}
        {shown.length === 0 && <div className="faint small" style={{ padding: 10 }}>No settings match.</div>}
      </div>
      <div style={{ flex: 1 }} />
    </>
  );
}

export function Shell() {
  const inSettings = useLocation().pathname.startsWith("/settings");
  const { info, settings, setSetting, season } = useApp();
  const loc = useLocation();
  return (
    <div className={`shell ${inSettings ? "in-settings" : ""}`}>
      <SeasonFX />
      <nav className={`rail ${inSettings ? "in-settings" : ""}`} aria-label="Main">
        <div className="brand">
          <svg className="brand-mark" viewBox="0 0 48 36" aria-hidden="true">
            <defs><linearGradient id="mfg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" style={{ stopColor: "var(--ember-hot)" }} /><stop offset="1" style={{ stopColor: "var(--ember)" }} /></linearGradient></defs>
            <path fill="url(#mfg)" d="M2 34 13 2l11 17L35 2l11 32h-8.5L33 17l-9 15-9-15-4.5 17z" />
          </svg>
          <div className="wordmark">MODFORGE</div>
          <div className="tagline">BY FRONTLINE SYSTEMS</div>
          {season && <div className="season-badge">{{ halloween: "Halloween Edition", christmas: "Festive Edition", newyear: "New Year Edition" }[season]}</div>}
        </div>
        {inSettings ? <SettingsRail /> : NAV.map((g, gi) => (
          <div className="nav-group" key={gi} style={gi === NAV.length - 1 ? { marginTop: "auto" } : undefined}>
            {g.title && <div className="nav-title">{g.title}</div>}
            {g.items.map((m) => m.to ? (
              <Link key={m.label} to={m.to} className={`nav-link ${m.match(loc.pathname, loc.search) ? "active" : ""}`}>
                <Icon name={m.icon} /><span>{m.label}</span>
              </Link>
            ) : (
              <div key={m.label} className="nav-link locked" aria-disabled="true" title="Not available yet">
                <Icon name={m.icon} /><span>{m.label}</span><span className="nav-note">{m.note}</span>
              </div>
            ))}
          </div>
        ))}
        <div className="rail-foot"><strong>ModForge v{info.version}</strong><div>Fully free</div>
          <button className="rail-collapse" aria-label={settings.sidebar_collapsed === "true" ? "Expand sidebar" : "Collapse sidebar"} title={settings.sidebar_collapsed === "true" ? "Expand sidebar" : "Collapse sidebar"} onClick={() => void setSetting("sidebar_collapsed", String(settings.sidebar_collapsed !== "true"))}><Icon name="up" size={14} /></button></div>
      </nav>
      <div className="mainwrap">
        <TopBar />
        <main className="main">
          <Outlet />
        </main>
      </div>
    </div>
  );
}
