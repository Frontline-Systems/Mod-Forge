import { NavLink, Outlet } from "react-router-dom";
import { Icon } from "../components/Icon";
import { groupTitles, modules, type ModuleDef } from "./modules";
import { useApp } from "./AppContext";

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
      <main className="main">
        <Outlet />
      </main>
    </div>
  );
}
