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
        <div className="wordmark">MODFORGE</div>
        <div className="tagline">Build. Mod. Play.</div>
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
        <div className="rail-foot">Alpha {info.version}<div>Fully free</div></div>
      </nav>
      <main className="main">
        <Outlet />
      </main>
    </div>
  );
}
