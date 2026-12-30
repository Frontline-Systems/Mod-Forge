import { Component, Suspense, useCallback, useEffect, useMemo, useState, type CSSProperties, type ReactNode } from "react";
import { Outlet, useLocation, useNavigate, useSearchParams } from "react-router-dom";
import { Icon } from "../components/Icon";
import { Mark } from "../components/Mark";
import { Button } from "../components/ui";
import { inDesktopShell } from "../lib/api";
import { SECTIONS } from "../modules/settings/sections";
import { useApp } from "./AppContext";
import { Palette } from "./Palette";
import { SeasonFX } from "./SeasonFX";
import { Sidebar } from "./Sidebar";
import { useUpdates } from "./UpdatesContext";
import { activeItem, readPrefs, stageLabel } from "./nav";

async function win(action: "minimize" | "toggleMaximize" | "close") {
  if (!inDesktopShell()) return;
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  await getCurrentWindow()[action]();
}

function TitleBar({ onSearch }: { onSearch: () => void }) {
  const nav = useNavigate();
  const { pathname } = useLocation();
  const { crumb } = useApp();
  const { phase } = useUpdates();
  const it = activeItem(pathname);
  const note = it && stageLabel(it);
  return (
    <header className="titlebar" data-tauri-drag-region>
      <button className="tbtn" aria-label="Back" title="Back" onClick={() => nav(-1)}><Icon name="left" size={16} /></button>
      <button className="tbtn" aria-label="Forward" title="Forward" onClick={() => nav(1)}><Icon name="right" size={16} /></button>
      <div className="crumbline" data-tauri-drag-region>
        <strong>{it?.label ?? "ModForge"}</strong>{crumb && <span>{crumb}</span>}
        {note && <em className="stage" data-stage={it!.stage}>{note}</em>}
      </div>
      <button className="searchbtn" onClick={onSearch}><Icon name="search" size={15} />Go to…<kbd>Ctrl K</kbd></button>
      {phase.s === "available" && <button className="upbtn" onClick={() => nav("/updates")}><Icon name="downloads" size={15} />Update to {phase.release.version}</button>}
      <div className="winbtns">
        <button aria-label="Minimise" onClick={() => void win("minimize")}><svg width="11" height="11" viewBox="0 0 12 12"><path d="M1 6h10" stroke="currentColor" strokeWidth="1.2" /></svg></button>
        <button aria-label="Maximise" onClick={() => void win("toggleMaximize")}><svg width="11" height="11" viewBox="0 0 12 12"><rect x="1.5" y="1.5" width="9" height="9" fill="none" stroke="currentColor" strokeWidth="1.2" /></svg></button>
        <button aria-label="Close" className="close" onClick={() => void win("close")}><svg width="11" height="11" viewBox="0 0 12 12"><path d="M1.5 1.5l9 9M10.5 1.5l-9 9" stroke="currentColor" strokeWidth="1.2" /></svg></button>
      </div>
    </header>
  );
}

/** While Settings is open its sections replace the main menu, until the user leaves Settings. */
function SettingsNav() {
  const nav = useNavigate();
  const loc = useLocation();
  const [params, setParams] = useSearchParams();
  const [q, setQ] = useState("");
  const current = params.get("s") ?? "general";
  const shown = useMemo(() => SECTIONS.filter((x) => `${x.label} ${x.words}`.toLowerCase().includes(q.trim().toLowerCase())), [q]);
  return (
    <div className="nav-scroll">
      <button className="nav-item back" onClick={() => (loc.key === "default" ? nav("/overview") : nav(-1))}><span className="nav-ico"><Icon name="left" size={17} /></span>Back to ModForge</button>
      <input className="input nav-find" aria-label="Search settings" placeholder="Search settings" value={q} onChange={(e) => setQ(e.target.value)} />
      {shown.map((x) => <button key={x.id} className="nav-item" aria-current={current === x.id ? "page" : undefined} onClick={() => setParams({ s: x.id }, { replace: true })}><span className="nav-ico"><Icon name={x.icon} size={18} /></span><span className="nav-label">{x.label}</span></button>)}
      {shown.length === 0 && <p className="faint small" style={{ padding: "4px 12px" }}>No settings match.</p>}
    </div>
  );
}

/** A crash in one page must not take down the whole app. Going to another page clears it. */
class PageGuard extends Component<{ children: ReactNode; at: string }, { error: string | null; at: string }> {
  state = { error: null as string | null, at: this.props.at };
  static getDerivedStateFromError(e: unknown) { return { error: e instanceof Error ? e.message : String(e) }; }
  static getDerivedStateFromProps(p: { at: string }, s: { at: string }) { return p.at !== s.at ? { error: null, at: p.at } : null; }
  render() {
    if (!this.state.error) return this.props.children;
    return <div className="page"><h1 className="title">This page stopped working</h1><p className="lede">The rest of ModForge is unaffected and no files were changed. If it happens again, send a report from Help and Support.</p>
      <div className="logbox" style={{ margin: "18px 0" }}>{this.state.error}</div><Button onClick={() => this.setState({ error: null })}>Try again</Button></div>;
  }
}

export function Shell() {
  const loc = useLocation();
  const inSettings = loc.pathname.startsWith("/settings");
  const { info, settings, setSetting, season } = useApp();
  const { status } = useUpdates();
  const p = readPrefs(settings);
  const slim = p.collapsed && !inSettings;
  const [find, setFind] = useState(false);
  const close = useCallback(() => setFind(false), []);

  useEffect(() => {
    const f = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey) {
        if (e.key.toLowerCase() === "k") { e.preventDefault(); setFind((v) => !v); }
        if (e.key.toLowerCase() === "b") { e.preventDefault(); void setSetting("sidebar_collapsed", String(!p.collapsed)); }
      }
    };
    window.addEventListener("keydown", f);
    return () => window.removeEventListener("keydown", f);
  }, [p.collapsed, setSetting]);

  return (
    <div className="shell" style={{ "--rail-w": `${slim ? 64 : p.width}px` } as CSSProperties}>
      <SeasonFX />
      <nav className="rail" aria-label={inSettings ? "Settings" : "Main"} data-layout={p.layout} data-collapsed={slim} data-spacing={p.spacing} data-anim={p.anim}>
        <div className="brand" data-tauri-drag-region>
          <Mark size={30} />
          <div className="brand-text"><b>ModForge</b><small>{season ? { halloween: "Halloween edition", christmas: "Festive edition", newyear: "New Year edition" }[season] : "Frontline Systems"}</small></div>
        </div>
        {inSettings ? <SettingsNav /> : <Sidebar />}
        <div className="rail-foot">
          <div className="rail-ver"><b>{info.version}</b><small>{status?.rehearsal ? "Update test build" : status?.channel === "development" ? "Development channel" : "Free, no accounts"}</small></div>
          {!inSettings && <button className="tbtn" aria-label={p.collapsed ? "Expand sidebar" : "Collapse sidebar"} title={`${p.collapsed ? "Expand" : "Collapse"} sidebar (Ctrl B)`} onClick={() => void setSetting("sidebar_collapsed", String(!p.collapsed))}><Icon name={p.collapsed ? "right" : "left"} size={16} /></button>}
        </div>
      </nav>
      <div className="stage-area">
        <TitleBar onSearch={() => setFind(true)} />
        <main className="main" key={loc.pathname.split("/")[1]}>
          <PageGuard at={loc.pathname}>
            <Suspense fallback={<div className="page" role="status" aria-label="Loading"><div className="skel head" /><div className="skel" /><div className="skel" /></div>}><Outlet /></Suspense>
          </PageGuard>
        </main>
      </div>
      {find && <Palette onClose={close} />}
    </div>
  );
}
