import { useState, type FormEvent } from "react";
import { NavLink, Outlet, useLocation, useNavigate } from "react-router-dom";
import { inDesktopShell } from "../lib/api";
import { Icon } from "../components/Icon";
import { groupTitles, modules, type ModuleDef } from "./modules";
import { useApp } from "./AppContext";

async function win(action: "minimize" | "toggleMaximize" | "close") {
  if (!inDesktopShell()) return;
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  const w = getCurrentWindow();
  if (action === "minimize") await w.minimize(); else if (action === "close") await w.close(); else await w.toggleMaximize();
}

function TopBar() {
  const nav = useNavigate();
  const loc = useLocation();
  const [q, setQ] = useState("");
  const title = modules.find((m) => loc.pathname.startsWith(m.path))?.label ?? "ModForge";
  const submit = (e: FormEvent) => { e.preventDefault(); nav(q.trim() ? `/library?q=${encodeURIComponent(q.trim())}` : "/library"); };
  return (
    <header className="topbar" data-tauri-drag-region>
      <div className="topbar-title" data-tauri-drag-region>{title}</div>
      <form className="topbar-search" onSubmit={submit} role="search">
        <Icon name="search" size={16} /><input aria-label="Search games" placeholder="Search your games…" value={q} onChange={(e) => setQ(e.target.value)} />
      </form>
      <div className="topbar-right" data-tauri-drag-region>
        <button className="tb-btn" aria-label="Settings" title="Settings" onClick={() => nav("/settings")}><Icon name="gear" size={18} /></button>
        <span className="tb-sep" />
        <button className="tb-btn win" aria-label="Minimise" onClick={() => void win("minimize")}><svg width="12" height="12" viewBox="0 0 12 12"><path d="M1 6h10" stroke="currentColor" strokeWidth="1.3" /></svg></button>
        <button className="tb-btn win" aria-label="Maximise" onClick={() => void win("toggleMaximize")}><svg width="12" height="12" viewBox="0 0 12 12"><rect x="1.5" y="1.5" width="9" height="9" fill="none" stroke="currentColor" strokeWidth="1.3" /></svg></button>
        <button className="tb-btn win close" aria-label="Close" onClick={() => void win("close")}><svg width="12" height="12" viewBox="0 0 12 12"><path d="M1.5 1.5l9 9M10.5 1.5l-9 9" stroke="currentColor" strokeWidth="1.3" /></svg></button>
      </div>
    </header>
  );
}

export function Shell() {
  const { info } = useApp();
  const groups = (["main", "tools", "system"] as ModuleDef["group"][]).map((g) => ({ g, items: modules.filter((m) => m.group === g && !m.hidden) })).filter((x) => x.items.length > 0);
  return (
    <div className="shell">
      <nav className="rail" aria-label="Main">
        <div className="brand">
          <svg className="brand-mark" viewBox="0 0 48 36" aria-hidden="true">
            <defs><linearGradient id="mfg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stopColor="#ff4a3d" /><stop offset="1" stopColor="#a30f16" /></linearGradient></defs>
            <path fill="url(#mfg)" d="M2 34 13 2l11 17L35 2l11 32h-8.5L33 17l-9 15-9-15-4.5 17z" />
          </svg>
          <div className="wordmark">MODFORGE</div>
          <div className="tagline">Build. Mod. Play.</div>
        </div>
        {groups.map(({ g, items }) => (
          <div className="nav-group" key={g} style={g === "system" ? { marginTop: "auto" } : undefined}>
            {groupTitles[g] && <div className="nav-title">{groupTitles[g]}</div>}
            {items.map((m) => (
              <NavLink key={m.id} to={m.path} className={({ isActive }) => `nav-link ${isActive ? "active" : ""}`}>
                <Icon name={m.icon} />
                <span>{m.label}</span>
                {m.note && <span className="nav-note">{m.note}</span>}
              </NavLink>
            ))}
          </div>
        ))}
        <div className="rail-foot"><strong>ModForge Alpha {info.version}</strong><div>Fully free</div></div>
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
