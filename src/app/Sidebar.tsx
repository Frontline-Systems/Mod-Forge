import { useEffect, useMemo, useRef, type KeyboardEvent } from "react";
import { Link, useLocation } from "react-router-dom";
import { Icon, type IconName } from "../components/Icon";
import { useApp } from "./AppContext";
import { useUpdates } from "./UpdatesContext";
import { activeItem, readPrefs, revealActive, stageLabel, toggleClosed, visibleGroups, type NavGroup, type NavItem, type SidebarPrefs } from "./nav";

function Item({ it, p, active, badge }: { it: NavItem; p: SidebarPrefs; active: boolean; badge?: string }) {
  const note = stageLabel(it);
  const tip = p.collapsed ? [it.label, badge ?? note].filter(Boolean).join(". ") : note ?? undefined;
  return (
    <Link to={it.to} className="nav-item" data-stage={it.stage} aria-current={active ? "page" : undefined} title={tip} aria-label={p.collapsed ? tip : undefined}>
      {(p.icons || p.collapsed) && <span className="nav-ico"><Icon name={it.icon as IconName} size={18} />{p.collapsed && badge && <i className="nav-dot" />}</span>}
      <span className="nav-label">{it.label}</span>
      {badge ? <span className="nav-badge">{badge}</span> : it.stage === "planned" && <span className="nav-phase">Phase {it.phase}</span>}
    </Link>
  );
}

/** The main navigation: three layouts drawn from one model (nav.ts). */
export function Sidebar() {
  const { settings, setSetting } = useApp();
  const { phase } = useUpdates();
  const path = useLocation().pathname;
  const p = useMemo(() => readPrefs(settings), [settings]);
  const ref = useRef<HTMLDivElement>(null);
  const expandable = p.layout === "expandable" && !p.collapsed;
  const current = activeItem(path)?.id;

  // Expandable layout: open the group that holds the page being shown, and remember it.
  useEffect(() => {
    if (!expandable) return;
    const next = revealActive(p.closed, path);
    if (next !== p.closed) void setSetting("sidebar_groups", next.join(","));
  }, [expandable, path]); // eslint-disable-line react-hooks/exhaustive-deps

  const row = (it: NavItem) => <Item key={it.id} it={it} p={p} active={it.id === current} badge={it.id === "updates" && (phase.s === "available" || phase.s === "restart") ? "New" : undefined} />;

  function group(g: NavGroup) {
    if (expandable) {
      const open = !p.closed.includes(g.id);
      return (
        <section key={g.id} className="nav-group" data-open={open}>
          <button type="button" className="nav-head as-button" aria-expanded={open} aria-controls={`nav-${g.id}`} onClick={() => void setSetting("sidebar_groups", toggleClosed(p.closed, g.id).join(","))}>
            {g.title}<Icon name="right" size={13} />
          </button>
          <div className="nav-sub" id={`nav-${g.id}`} inert={!open}><div>{g.items.map(row)}</div></div>
        </section>
      );
    }
    return (
      <section key={g.id} className="nav-group" aria-label={g.title}>
        {p.layout === "grouped" && p.headings && !p.collapsed && <h2 className="nav-head">{g.title}</h2>}
        {g.items.map(row)}
      </section>
    );
  }

  // Up and Down move between the visible entries; Home and End jump to the ends.
  function keys(e: KeyboardEvent) {
    if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(e.key)) return;
    const els = Array.from(ref.current?.querySelectorAll<HTMLElement>("a, button") ?? []).filter((x) => !x.closest("[inert]"));
    const i = els.indexOf(document.activeElement as HTMLElement);
    if (i < 0) return;
    e.preventDefault();
    els[e.key === "Home" ? 0 : e.key === "End" ? els.length - 1 : Math.max(0, Math.min(els.length - 1, i + (e.key === "ArrowDown" ? 1 : -1)))]?.focus();
  }

  return <div className="nav-scroll" ref={ref} onKeyDown={keys}>{visibleGroups(p).filter((g) => g.items.length).map(group)}</div>;
}
