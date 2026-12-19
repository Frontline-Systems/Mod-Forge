import { useEffect, useRef, useState, type CSSProperties } from "react";
import "./live.css";
import { LiveIcon, LiveLogo } from "./icons";
import {
  ACTIONS, cyclePref, itemsOf, isHex, keyLabel, onColor, prefValue, rootSections, sectionById, SIMULATED_SAVED_VEHICLES, themeById, PAD_BUTTONS,
  type ActionId, type LayoutId, type Prefs,
} from "./model";
import { fit, initialState, step, type NavAction, type NavState } from "./nav";

export function menuStyle(p: Prefs): CSSProperties {
  const t = themeById(p.theme);
  const accent = isHex(p.accent) ? p.accent : t.accent;
  const bg = isHex(p.background) ? p.background : t.bg;
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(bg.slice(i, i + 2), 16));
  return {
    "--lv-accent": accent, "--lv-hot": t.hot, "--lv-on": onColor(accent), "--lv-panel": `rgba(${r},${g},${b},${p.transparency / 100})`,
    "--lv-font": p.fontScale / 100,
  } as CSSProperties;
}
export const menuClass = (p: Prefs, layout: LayoutId = p.layout) => `lv lv-${layout} ${p.animations && !p.reduceMotion ? "anim" : ""} ${p.highContrast ? "hc" : ""}`;

interface MenuProps { layout: LayoutId; prefs: Prefs; nav: NavState; onRoot: (i: number) => void; onItem: (i: number) => void; onNavZone: (i: number) => void }

function Head({ co = true }: { co?: boolean }) {
  return <div className="head"><LiveLogo /><span className="name">MODFORGE LIVE</span>{co && <span className="co">Frontline Systems</span>}</div>;
}

/** Draws one layout from the shared navigation state. No layout has logic of its own. */
export function LiveMenu({ layout, prefs, nav, onRoot, onItem, onNavZone }: MenuProps) {
  const roots = rootSections(layout, prefs);
  const sec = sectionById(nav.section);
  const items = itemsOf(sec, layout);
  const itemRow = (i: number, key: string) => {
    const m = items[i];
    return (
      <div key={key} role="button" tabIndex={-1} className={`row ${nav.itemCursor === i && (layout !== "B" || nav.zone === "items") ? "sel" : ""}`} onClick={() => onItem(i)} title="Simulated: game functions are disabled in this preview">
        <span className="ico"><LiveIcon name={m.icon ?? "dot"} size={m.icon ? 20 : 16} /></span>
        <span className="lbl">{m.label}</span>
        {m.pref ? <span className="val">{prefValue(prefs, m.pref)}</span> : <LiveIcon name="chevron" size={16} />}
      </div>
    );
  };

  if (layout === "A") {
    const root = nav.page === "root";
    return (
      <div className="panel" role="menu" aria-label="ModForge Live, compact">
        <Head co={false} />
        {!root && <div className="crumb" onClick={() => onNavZone(-1)}><LiveIcon name="back" size={14} />{sec.title}</div>}
        <div className="list">
          {root ? roots.map((s, i) => (
            <div key={s.id} role="button" tabIndex={-1} className={`row ${nav.rootCursor === i ? "sel" : ""}`} onClick={() => onRoot(i)}>
              <span className="ico"><LiveIcon name={s.icon} /></span><span className="lbl">{s.label}</span><LiveIcon name="chevron" size={16} />
            </div>)) : items.map((_, i) => itemRow(i, items[i].id))}
        </div>
        <div className="keys"><span><kbd>↑</kbd><kbd>↓</kbd>Navigate</span><span><kbd>Enter</kbd>Select</span><span><kbd>{keyLabel(prefs.binds.back.keyboard)}</kbd>Back</span></div>
      </div>
    );
  }

  if (layout === "B") {
    return (
      <div className="panel" role="menu" aria-label="ModForge Live, control panel">
        <Head />
        <div className="body">
          <div className="rail">{roots.map((s, i) => (
            <button key={s.id} className={`navbtn ${nav.rootCursor === i ? "on" : ""} ${nav.zone === "nav" && nav.rootCursor === i ? "focus" : ""}`} title={s.title} aria-label={s.title} onClick={() => onNavZone(i)}>
              <LiveIcon name={s.icon} size={22} />
            </button>))}</div>
          <div className="content">
            <div className="title"><LiveIcon name={sec.icon} size={26} />{sec.title}</div>
            <div className="rows">{items.map((_, i) => itemRow(i, items[i].id))}</div>
            {sec.id === "vehicles" && (
              <>
                <div className="sub"><span>Saved vehicles ({SIMULATED_SAVED_VEHICLES.length})</span><small>simulated</small></div>
                <div className="rows">{SIMULATED_SAVED_VEHICLES.map((n) => (
                  <div key={n} className="row" title="Simulated sample row, not read from any game"><span className="ico"><LiveIcon name="car" size={18} /></span><span className="lbl">{n}</span><span className="bm"><LiveIcon name="bookmark" size={16} /></span></div>))}</div>
              </>
            )}
          </div>
        </div>
      </div>
    );
  }

  const root = nav.page === "root";
  return (
    <div className="panel" role="menu" aria-label="ModForge Live, controller">
      <Head />
      {root ? (
        <div className="tiles">{[...roots, ...(roots.length % 2 ? [null] : [])].map((s, i) => s ? (
          <div key={s.id} role="button" tabIndex={-1} className={`tile ${nav.rootCursor === i ? "sel" : ""}`} onClick={() => onRoot(i)}><LiveIcon name={s.icon} size={28} />{s.tile}</div>
        ) : <div key="empty" className="tile empty" />)}</div>
      ) : (
        <div className="list">{items.map((_, i) => itemRow(i, items[i].id))}</div>
      )}
      <div className="pad"><span><i>A</i>Select</span><span><i>B</i>Back</span></div>
    </div>
  );
}

// ------------------------------------------------------------------ controller: navigation, keyboard, gamepad, sound
const REPEAT_MS = [420, 280, 180, 110, 70];

function beep(on: boolean) {
  if (!on) return;
  try {
    const Ctx = window.AudioContext ?? (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    const c = new Ctx(); const o = c.createOscillator(); const g = c.createGain();
    o.frequency.value = 660; g.gain.value = 0.03; o.connect(g); g.connect(c.destination); o.start(); o.stop(c.currentTime + 0.04);
    o.onended = () => void c.close();
  } catch { /* no audio available */ }
}

export interface Controller {
  nav: NavState;
  toast: string | null;
  press: (a: NavAction | "layout") => void;
  clickRoot: (i: number) => void;
  clickItem: (i: number) => void;
  clickNavZone: (i: number) => void;
  /** Items from the last pressed row, for the Desktop "focused item" panel. */
  focused: { label: string; covers?: string; section: string } | null;
  pad: boolean;
}

/** One controller for every layout: the same keys, the same gamepad, the same state. Changing the layout keeps the user's place. */
export function useMenuController(prefs: Prefs, update: (f: (p: Prefs) => Prefs) => void, active: boolean): Controller {
  const [nav, setNav] = useState<NavState>(() => initialState(prefs.layout, prefs.lastSection, prefs));
  const [toast, setToast] = useState<string | null>(null);
  const [pad, setPad] = useState(false);
  const ref = useRef({ prefs, nav });
  ref.current = { prefs, nav };
  const timer = useRef<number | undefined>(undefined);

  useEffect(() => { setNav((s) => fit(s, prefs.layout, prefs)); }, [prefs.layout, prefs.emergencyInstalled]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => () => window.clearTimeout(timer.current), []);

  function say(t: string) { setToast(t); window.clearTimeout(timer.current); timer.current = window.setTimeout(() => setToast(null), 2600); }

  function press(a: NavAction | "layout") {
    const { prefs: p, nav: n } = ref.current;
    beep(p.sounds);
    if (a === "layout") { update((x) => cyclePref(x, "layout")); return; }
    const r = step(n, a, p.layout, p);
    setNav(r.state);
    if (r.state.section !== n.section) update((x) => ({ ...x, lastSection: r.state.section }));
    if (r.activated) {
      const { item } = r.activated;
      if (item.pref) { update((x) => cyclePref(x, item.pref!)); return; }
      say(`Simulated: "${item.label}" is disabled until the Native Game API is built and verified.`);
    }
  }

  const bindsFor = (device: "keyboard" | "controller") => {
    const m = new Map<string, ActionId[]>();
    for (const a of ACTIONS) { const v = ref.current.prefs.binds[a.id][device]; if (v) m.set(v, [...(m.get(v) ?? []), a.id]); }
    return m;
  };

  useEffect(() => {
    if (!active) return;
    let last = 0;
    const onKey = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable)) return;
      const acts = bindsFor("keyboard").get(e.code);
      const a = acts?.find((x) => x !== "open");
      if (!a) return;
      const now = performance.now();
      if (e.repeat && now - last < REPEAT_MS[ref.current.prefs.navSpeed - 1]) { e.preventDefault(); return; }
      last = now;
      e.preventDefault();
      press(a === "layout" ? "layout" : (a as NavAction));
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [active]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    if (!active) return;
    let raf = 0;
    const held = new Map<ActionId, { since: number; fired: number }>();
    const loop = () => {
      // Some hosts (a sandboxed preview frame, for one) forbid the Gamepad API and throw. Treat that as "no controller" and stop polling.
      let gp: Gamepad | null = null;
      try { gp = navigator.getGamepads?.().find((g) => g && g.connected) ?? null; } catch { setPad(false); return; }
      setPad((was) => (was !== !!gp ? !!gp : was));
      if (gp) {
        const down = new Set<string>();
        PAD_BUTTONS.forEach((name, i) => { if (gp.buttons[i]?.pressed) down.add(name); });
        const now = performance.now();
        for (const [input, acts] of bindsFor("controller")) {
          const on = input.split("+").every((part) => down.has(part));
          for (const a of acts) {
            if (a === "open") continue;
            const h = held.get(a);
            if (!on) { held.delete(a); continue; }
            const interval = REPEAT_MS[ref.current.prefs.navSpeed - 1];
            const repeats = a === "up" || a === "down" || a === "left" || a === "right";
            if (!h) { held.set(a, { since: now, fired: now }); press(a === "layout" ? "layout" : (a as NavAction)); }
            else if (repeats && now - h.since > 380 && now - h.fired > interval) { h.fired = now; press(a as NavAction); }
          }
        }
      }
      raf = requestAnimationFrame(loop);
    };
    raf = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(raf);
  }, [active]); // eslint-disable-line react-hooks/exhaustive-deps

  const itemsNow = itemsOf(sectionById(nav.section), prefs.layout);
  const cur = itemsNow[nav.itemCursor];
  const focused = (prefs.layout === "B" || nav.page === "section") && cur ? { label: cur.label, covers: cur.covers, section: sectionById(nav.section).title } : null;

  return {
    nav, toast, pad, focused, press,
    clickRoot: (i) => { const roots = rootSections(prefs.layout, prefs); setNav((s) => ({ ...s, rootCursor: i })); const r = step({ ...nav, rootCursor: i }, "select", prefs.layout, prefs); setNav(r.state); update((x) => ({ ...x, lastSection: roots[i].id })); },
    clickItem: (i) => { const n = { ...nav, itemCursor: i, zone: "items" as const }; setNav(n); const r = step(n, "select", prefs.layout, prefs); setNav(r.state); if (r.activated) { const { item } = r.activated; if (item.pref) update((x) => cyclePref(x, item.pref!)); else say(`Simulated: "${item.label}" is disabled until the Native Game API is built and verified.`); } },
    clickNavZone: (i) => {
      if (i < 0) { setNav((s) => ({ ...s, page: "root", itemCursor: 0 })); return; }
      const roots = rootSections(prefs.layout, prefs);
      setNav((s) => ({ ...s, rootCursor: i, section: roots[i].id, itemCursor: 0, zone: "nav" }));
      update((x) => ({ ...x, lastSection: roots[i].id }));
    },
  };
}
