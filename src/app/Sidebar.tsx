import { useEffect, useMemo, useRef, type KeyboardEvent } from "react";
import { Link, useLocation } from "react-router-dom";
import { Icon, type IconName } from "../components/Icon";
import { useApp } from "./AppContext";
import { GROUPS, readPrefs, revealActive, toggleClosed, visibleGroups, type NavGroup, type NavItem, type SidebarPrefs } from "./nav";
import "./sidebar.css";

function Item({ it, p, active }: { it: NavItem; p: SidebarPrefs; active: boolean }) {
  const tip = p.collapsed ? (it.soon ? `${it.label} — coming soon` : it.label) : it.soon ? "Coming soon. Not available yet." : undefined;
  const body = <>
    {(p.icons || p.collapsed) && <span className="sb-ico"><Icon name={it.icon as IconName} size={20} /></span>}
    <span className="sb-label">{it.label}</span>
    {it.soon && <span className="sb-soon">Soon</span>}
  </>;
  if (!it.to) return <div className="sb-item locked" aria-disabled="true" title={tip} aria-label={p.collapsed ? tip : undefined}>{body}</div>;
  return <Link to={it.to} className={`sb-item ${active ? "active" : ""}`} aria-current={active ? "page" : undefined} title={tip} aria-label={p.collapsed ? it.label : undefined}>{body}</Link>;
}

/** The main navigation: three layouts over one model. Everything the user can change applies immediately through data attributes and CSS variables. */
export function Sidebar() {
  const { settings, setSetting } = useApp();
  const loc = useLocation();
  const p = useMemo(() => readPrefs(settings), [settings]);
  const ref = useRef<HTMLDivElement>(null);
  const expandable = p.layout === "expandable" && !p.collapsed;

  // Open the group that holds the page being shown (Expandable layout only), and remember it.
  useEffect(() => {
    if (!expandable) return;
    const next = revealActive(p.closed, loc.pathname, loc.search);
    if (next.length !== p.closed.length) void setSetting("sidebar_groups", next.join(","));
  }, [expandable, loc.pathname, loc.search]); // eslint-disable-line react-hooks/exhaustive-deps

  const groups = visibleGroups(p);
  const main = groups.filter((g) => !g.bottom);
  const bottom = groups.find((g) => g.bottom);
  const row = (it: NavItem) => <Item key={it.id} it={it} p={p} active={it.match(loc.pathname, loc.search)} />;

  function group(g: NavGroup) {
    if (expandable && !g.plain) {
      const open = !p.closed.includes(g.id);
      return (
        <section key={g.id} className="sb-group" data-open={open} data-soon={g.soon ? "true" : undefined}>
          <button type="button" className="sb-head-btn" aria-expanded={open} aria-controls={`sb-${g.id}`} onClick={() => void setSetting("sidebar_groups", toggleClosed(p.closed, g.id).join(","))}>
            {(p.icons || p.collapsed) && g.icon && <span className="sb-ico"><Icon name={g.icon as IconName} size={20} /></span>}
            <span className="sb-label">{g.title}</span>
            <span className="sb-chev" aria-hidden="true"><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round"><path d="M6 9l6 6 6-6" /></svg></span>
          </button>
          <div className="sb-sub" id={`sb-${g.id}`} inert={!open}><div className="sb-sub-in">{g.items.map(row)}</div></div>
        </section>
      );
    }
    const showHead = p.layout === "grouped" && p.headings && !p.collapsed;
    return (
      <section key={g.id} className="sb-group" data-soon={g.soon ? "true" : undefined}>
        {showHead && <h3 className="sb-head">{g.title}</h3>}
        {g.items.map(row)}
      </section>
    );
  }

  // Up and Down move between the visible links; Home and End jump to the ends.
  function keys(e: KeyboardEvent) {
    if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(e.key)) return;
    const els = Array.from((ref.current?.closest(".sb") ?? document).querySelectorAll<HTMLElement>("a.sb-item, button.sb-head-btn, a.set-item, button.set-item")).filter((x) => !x.closest("[inert]"));
    const i = els.indexOf(document.activeElement as HTMLElement);
    if (i < 0) return;
    e.preventDefault();
    els[e.key === "Home" ? 0 : e.key === "End" ? els.length - 1 : Math.max(0, Math.min(els.length - 1, i + (e.key === "ArrowDown" ? 1 : -1)))]?.focus();
  }

  return (
    <div className="sb-body" ref={ref} onKeyDown={keys}>
      <div className="sb-scroll" data-layout={p.layout}>{main.map(group)}</div>
      {bottom && <div className="sb-bottom">{bottom.items.map(row)}</div>}
    </div>
  );
}

export { GROUPS };
