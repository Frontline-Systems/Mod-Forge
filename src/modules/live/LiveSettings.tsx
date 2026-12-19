import { useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { Link } from "react-router-dom";
import { Button, PageHead, Panel, Pill, Segmented, Switch } from "../../components/ui";
import { useApp } from "../../app/AppContext";
import { LiveMenu, menuClass, menuStyle, useMenuController } from "./LiveMenu";
import { useLivePrefs } from "./usePrefs";
import { liveGame, type LiveStatus } from "../../lib/api";
import {
  ACTIONS, DEFAULT_BINDS, GAME_ADAPTERS, LAYOUTS, MENU_THEMES, PAD_BUTTONS, findConflicts, keyLabel, parsePrefs, serialisePrefs, themeById,
  type ActionId, type Corner, type LayoutId, type Prefs,
} from "./model";

type Tab = "preview" | "look" | "controls" | "games" | "install";
const TABS: { id: Tab; label: string }[] = [
  { id: "preview", label: "Interactive preview" }, { id: "look", label: "Layout & theme" }, { id: "controls", label: "Controls" },
  { id: "games", label: "Game preferences" }, { id: "install", label: "Installation & diagnostics" },
];
type Update = (f: (p: Prefs) => Prefs) => void;

const Field = ({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) => (
  <div className="row-between" style={{ gap: 16, padding: "8px 0", alignItems: "center" }}>
    <div style={{ minWidth: 0 }}><div>{label}</div>{hint && <div className="faint small">{hint}</div>}</div><div>{children}</div>
  </div>
);

function Slide({ value, min, max, onChange, unit = "%" }: { value: number; min: number; max: number; onChange: (n: number) => void; unit?: string }) {
  return <span className="row" style={{ gap: 10 }}><input type="range" min={min} max={max} value={value} onChange={(e) => onChange(Number(e.target.value))} style={{ width: 170 }} /><b style={{ minWidth: 48, textAlign: "right" }}>{value}{unit}</b></span>;
}

export function LiveSettings() {
  const { prefs, update, reset, replace } = useLivePrefs();
  const [tab, setTab] = useState<Tab>("preview");
  return (
    <div className="page">
      <PageHead title="In-Game Menu" lede="Design and configure ModForge Live. The menu below is a simulation: no game function exists yet, and nothing here changes a game." />
      <div className="banner warn" style={{ marginBottom: 14 }}>
        <strong>Simulated preview.</strong> Menu items that would act on the game are disabled until the ModForge ASI Loader and Native Game API are built and verified. Layout, theme, controls and the other menu settings are real, and are saved.
      </div>
      <div className="tabs" role="tablist" style={{ flexWrap: "wrap" }}>
        {TABS.map((t) => <button key={t.id} role="tab" className="tab" aria-selected={tab === t.id} onClick={() => setTab(t.id)}>{t.label}</button>)}
      </div>
      {tab === "preview" && <Preview prefs={prefs} update={update} />}
      {tab === "look" && <Look prefs={prefs} update={update} />}
      {tab === "controls" && <Controls prefs={prefs} update={update} reset={() => update((p) => ({ ...p, binds: DEFAULT_BINDS, openMode: "toggle", navSpeed: 3 }))} />}
      {tab === "games" && <Games prefs={prefs} update={update} />}
      {tab === "install" && <Install prefs={prefs} update={update} reset={reset} replace={replace} />}
    </div>
  );
}

// ------------------------------------------------------------------ stage
function Stage({ prefs, update, active, height }: { prefs: Prefs; update: Update; active: boolean; height?: number }) {
  const game = GAME_ADAPTERS.find((g) => g.id === prefs.gameId)!;
  const ctl = useMenuController(prefs, update, active && game.support === "preview");
  const [visible, setVisible] = useState(true);
  const openKey = prefs.binds.open.keyboard;
  useEffect(() => {
    if (!active) return;
    const dn = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      if (t && ["INPUT", "TEXTAREA", "SELECT"].includes(t.tagName)) return;
      if (e.code !== openKey || e.repeat) return;
      e.preventDefault();
      setVisible((v) => (prefs.openMode === "hold" ? true : !v));
    };
    const up = (e: KeyboardEvent) => { if (e.code === openKey && prefs.openMode === "hold") setVisible(false); };
    window.addEventListener("keydown", dn); window.addEventListener("keyup", up);
    return () => { window.removeEventListener("keydown", dn); window.removeEventListener("keyup", up); };
  }, [active, openKey, prefs.openMode]);
  const jx = { left: "flex-start", center: "center", right: "flex-end" }[prefs.posX];
  const ay = { top: "flex-start", middle: "center", bottom: "flex-end" }[prefs.posY];
  const origin = `${prefs.posX} ${prefs.posY === "middle" ? "center" : prefs.posY}`;
  const corner: Record<Corner, CSSProperties> = { "top-left": { top: 14, left: 14 }, "top-right": { top: 14, right: 14 }, "bottom-left": { bottom: 40, left: 14 }, "bottom-right": { bottom: 40, right: 14 } };
  return (
    <div>
      <div className="lv-stage" style={{ minHeight: height ?? 740 }}>
        <div className="slot" style={{ justifyContent: jx, alignItems: ay, padding: 16, transform: `translate(${prefs.offsetX * 0.6}px, ${prefs.offsetY * 0.6}px)` }}>
          {game.support !== "preview" ? (
            <div className="banner" style={{ maxWidth: 380, alignSelf: "center" }}><strong>{game.name}: not available yet.</strong><div className="small" style={{ marginTop: 4 }}>{game.note}</div></div>
          ) : visible && (
            <div className={menuClass(prefs)} style={{ ...menuStyle(prefs), transform: `scale(${prefs.size / 100})`, transformOrigin: origin }}>
              <LiveMenu layout={prefs.layout} prefs={prefs} nav={ctl.nav} onRoot={ctl.clickRoot} onItem={ctl.clickItem} onNavZone={ctl.clickNavZone} />
            </div>
          )}
        </div>
        {ctl.toast && <div className={menuClass(prefs)} style={{ position: "absolute", zIndex: 4, ...corner[prefs.notifyPos] }}><div className="toast" style={{ position: "static" }}>{ctl.toast}</div></div>}
        <div className="label">Simulated game view. This is not a screenshot of any game.</div>
      </div>
      <div className="row-between" style={{ marginTop: 8, flexWrap: "wrap", gap: 8 }}>
        <span className="faint small">Keys: {keyLabel(prefs.binds.up.keyboard)} {keyLabel(prefs.binds.down.keyboard)} move, {keyLabel(prefs.binds.select.keyboard)} select, {keyLabel(prefs.binds.back.keyboard)} back, {keyLabel(prefs.binds.layout.keyboard)} next layout, {keyLabel(openKey)} {prefs.openMode === "hold" ? "hold to show" : "show / hide"}. {ctl.pad ? "Controller connected." : "No controller detected: connect one and press a button."}</span>
        {!visible && <Button small onClick={() => setVisible(true)}>Show menu</Button>}
      </div>
      {ctl.focused && (
        <div className="faint small" style={{ marginTop: 6 }}><strong>{ctl.focused.section} › {ctl.focused.label}.</strong> {ctl.focused.covers ? `Will cover: ${ctl.focused.covers} ` : ""}Disabled in this preview.</div>
      )}
    </div>
  );
}

function ThemeChips({ prefs, update }: { prefs: Prefs; update: Update }) {
  return (
    <div className="row" style={{ flexWrap: "wrap", gap: 8 }}>{MENU_THEMES.map((t) => (
      <button key={t.id} className={`swatch ${prefs.theme === t.id && !prefs.accent ? "on" : ""}`} title={t.name + (t.seasonal ? " (seasonal)" : "")} aria-label={t.name} aria-pressed={prefs.theme === t.id}
        style={{ background: `linear-gradient(135deg, ${t.accent} 55%, ${t.bg} 55%)` }} onClick={() => update((p) => ({ ...p, theme: t.id, accent: null, background: null }))} />
    ))}</div>
  );
}

// ------------------------------------------------------------------ preview tab
function Preview({ prefs, update }: { prefs: Prefs; update: Update }) {
  const [all, setAll] = useState(false);
  return (
    <div className="stack">
      <div style={{ display: "grid", gridTemplateColumns: "minmax(0,1fr) 300px", gap: 18, alignItems: "start" }}>
        <div>{all ? <Compare prefs={prefs} /> : <Stage prefs={prefs} update={update} active />}</div>
        <div className="stack">
          <Panel title="Layout">
            <Segmented label="Layout" value={prefs.layout} options={LAYOUTS.map((l) => ({ value: l.id, label: l.id }))} onChange={(v) => update((p) => ({ ...p, layout: v as LayoutId }))} />
            <div className="faint small" style={{ marginTop: 8 }}><strong>{prefs.layout} — {LAYOUTS.find((l) => l.id === prefs.layout)!.name}.</strong> {LAYOUTS.find((l) => l.id === prefs.layout)!.blurb} Switching keeps your place and needs no restart.</div>
          </Panel>
          <Panel title="Colour theme"><ThemeChips prefs={prefs} update={update} /><div className="faint small" style={{ marginTop: 8 }}>{themeById(prefs.theme).name}. Independent of the layout.</div></Panel>
          <Panel title="Preview options">
            <Field label="Show A, B and C together"><Switch label="Show all layouts" checked={all} onChange={setAll} /></Field>
            <Field label="Emergency Response installed" hint="Simulates the optional expansion. The menu works without it."><Switch label="Simulate Emergency Response" checked={prefs.emergencyInstalled} onChange={(v) => update((p) => ({ ...p, emergencyInstalled: v }))} /></Field>
            <Field label="Game"><select className="select" aria-label="Game" value={prefs.gameId} onChange={(e) => update((p) => ({ ...p, gameId: e.target.value }))}>{GAME_ADAPTERS.map((g) => <option key={g.id} value={g.id}>{g.name}</option>)}</select></Field>
          </Panel>
        </div>
      </div>
    </div>
  );
}

/** The three layouts side by side, like the design sheet. Each has its own state; the shared prefs apply to all. */
function Compare({ prefs }: { prefs: Prefs }) {
  return (
    <div className="lv-compare">{LAYOUTS.map((l) => <Cell key={l.id} layout={l.id} prefs={prefs} />)}</div>
  );
}
function Cell({ layout, prefs }: { layout: LayoutId; prefs: Prefs }) {
  const p = useMemo(() => ({ ...prefs, layout }), [prefs, layout]);
  const ctl = useMenuController(p, () => undefined, false);
  const meta = LAYOUTS.find((l) => l.id === layout)!;
  return (
    <div className="cell">
      <div className="cap">{layout} — {meta.name}</div>
      <div className={menuClass(p)} style={{ ...menuStyle(p), transform: `scale(${Math.min(1, 440 / (layout === "A" ? 350 : layout === "B" ? 490 : 520)) * prefs.size / 100})`, transformOrigin: "top center" }}>
        <LiveMenu layout={layout} prefs={p} nav={ctl.nav} onRoot={ctl.clickRoot} onItem={ctl.clickItem} onNavZone={ctl.clickNavZone} />
      </div>
    </div>
  );
}

// ------------------------------------------------------------------ layout & theme tab
function Look({ prefs, update }: { prefs: Prefs; update: Update }) {
  const t = themeById(prefs.theme);
  const set = <K extends keyof Prefs>(k: K, v: Prefs[K]) => update((p) => ({ ...p, [k]: v }));
  return (
    <div style={{ display: "grid", gridTemplateColumns: "minmax(0,1fr) minmax(0,1fr)", gap: 18, alignItems: "start" }}>
      <div className="stack">
        <Panel title="Layout">
          <div className="stack" style={{ gap: 8 }}>{LAYOUTS.map((l) => (
            <button key={l.id} className="list-row row-between" style={{ textAlign: "left", cursor: "pointer", border: `1px solid ${prefs.layout === l.id ? "var(--ember-hot)" : "var(--line)"}`, borderRadius: 8, background: "transparent", color: "inherit" }} onClick={() => set("layout", l.id)} aria-pressed={prefs.layout === l.id}>
              <div><strong>{l.id} — {l.name}</strong>{l.id === "B" && <> <Pill tone="ok">Default</Pill></>}<div className="faint small">{l.blurb}</div></div>
              {prefs.layout === l.id && <Pill tone="ok">Selected</Pill>}
            </button>))}</div>
        </Panel>
        <Panel title="Colours">
          <Field label="Theme" hint="Seasonal themes: Halloween and Christmas."><ThemeChips prefs={prefs} update={update} /></Field>
          <Field label="Accent colour" hint="Overrides the theme's accent."><span className="row"><input type="color" aria-label="Accent colour" value={prefs.accent ?? t.accent} onChange={(e) => set("accent", e.target.value)} />{prefs.accent && <Button small variant="quiet" onClick={() => set("accent", null)}>Use theme</Button>}</span></Field>
          <Field label="Background colour"><span className="row"><input type="color" aria-label="Background colour" value={prefs.background ?? t.bg} onChange={(e) => set("background", e.target.value)} />{prefs.background && <Button small variant="quiet" onClick={() => set("background", null)}>Use theme</Button>}</span></Field>
          <Field label="Transparency" hint="How opaque the panel is."><Slide value={prefs.transparency} min={40} max={100} onChange={(n) => set("transparency", n)} /></Field>
        </Panel>
        <Panel title="Size, position and text">
          <Field label="Menu size"><Slide value={prefs.size} min={70} max={130} onChange={(n) => set("size", n)} /></Field>
          <Field label="Screen position">
            <div style={{ display: "grid", gridTemplateColumns: "repeat(3, 28px)", gap: 4 }}>{(["top", "middle", "bottom"] as const).flatMap((y) => (["left", "center", "right"] as const).map((x) => (
              <button key={x + y} aria-label={`${y} ${x}`} aria-pressed={prefs.posX === x && prefs.posY === y} className="swatch" style={{ borderRadius: 4, background: prefs.posX === x && prefs.posY === y ? "var(--ember-hot)" : "var(--surface-2, #2a2a2e)" }} onClick={() => update((p) => ({ ...p, posX: x, posY: y }))} />)))}</div>
          </Field>
          <Field label="Fine-tune position" hint="Pixels at 1080p, from the chosen position."><span className="row" style={{ gap: 12, flexWrap: "wrap" }}><Slide value={prefs.offsetX} min={-600} max={600} onChange={(n) => set("offsetX", n)} unit="px" /><Slide value={prefs.offsetY} min={-400} max={400} onChange={(n) => set("offsetY", n)} unit="px" /><Button small variant="quiet" onClick={() => update((p) => ({ ...p, posX: "left", posY: "top", offsetX: 0, offsetY: 0 }))}>Top left</Button></span></Field>
          <Field label="Font size"><Slide value={prefs.fontScale} min={85} max={140} onChange={(n) => set("fontScale", n)} /></Field>
          <Field label="Notification position"><select className="select" aria-label="Notification position" value={prefs.notifyPos} onChange={(e) => set("notifyPos", e.target.value as Corner)}>
            <option value="top-left">Top left</option><option value="top-right">Top right</option><option value="bottom-left">Bottom left</option><option value="bottom-right">Bottom right</option></select></Field>
          <Field label="Animations"><Switch label="Animations" checked={prefs.animations} onChange={(v) => set("animations", v)} /></Field>
          <Field label="Interface sounds" hint="A short click in this preview."><Switch label="Interface sounds" checked={prefs.sounds} onChange={(v) => set("sounds", v)} /></Field>
        </Panel>
      </div>
      <div style={{ position: "sticky", top: 12 }}><Stage prefs={prefs} update={update} active={false} height={600} /></div>
    </div>
  );
}

// ------------------------------------------------------------------ controls tab
function Controls({ prefs, update, reset }: { prefs: Prefs; update: Update; reset: () => void }) {
  const [listen, setListen] = useState<ActionId | null>(null);
  const conflicts = findConflicts(prefs.binds);
  const flagged = (a: ActionId, d: "keyboard" | "controller") => conflicts.some((c) => c.device === d && c.actions.includes(a));
  const listenRef = useRef(listen);
  listenRef.current = listen;
  useEffect(() => {
    if (!listen) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault(); e.stopPropagation();
      const a = listenRef.current;
      if (!a) return;
      update((p) => ({ ...p, binds: { ...p.binds, [a]: { ...p.binds[a], keyboard: e.code } } }));
      setListen(null);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [listen, update]);
  const setPad = (a: ActionId, v: string) => update((p) => ({ ...p, binds: { ...p.binds, [a]: { ...p.binds[a], controller: v } } }));
  const padOptions = [...PAD_BUTTONS, "LB+RB", "LB+DPadRight", "View+Menu"];
  return (
    <div className="stack">
      {conflicts.length > 0 && (
        <div className="banner warn"><strong>Input conflicts.</strong> {conflicts.map((c, i) => <div key={i}>{c.device === "keyboard" ? keyLabel(c.input) : c.input} is used for {c.actions.map((a) => ACTIONS.find((x) => x.id === a)!.label).join(" and ")} on the {c.device}.</div>)}
          <div className="small" style={{ marginTop: 4 }}>A conflicted input fires the first action only. Change one of them.</div></div>
      )}
      <Panel title="Keybinds" aside={<Button small variant="quiet" onClick={reset}>Reset controls</Button>}>
        <table className="fx"><thead><tr><th>Action</th><th>Keyboard</th><th>Controller</th></tr></thead><tbody>
          {ACTIONS.map((a) => (
            <tr key={a.id}><td>{a.label}</td>
              <td><Button small className="bind" variant={listen === a.id ? "primary" : "default"} onClick={() => setListen(listen === a.id ? null : a.id)}>{listen === a.id ? "Press a key…" : keyLabel(prefs.binds[a.id].keyboard)}</Button>{flagged(a.id, "keyboard") && <> <Pill tone="warn">Conflict</Pill></>}</td>
              <td><select className="select" aria-label={`${a.label} controller button`} value={prefs.binds[a.id].controller} onChange={(e) => setPad(a.id, e.target.value)}>
                {!padOptions.includes(prefs.binds[a.id].controller) && <option value={prefs.binds[a.id].controller}>{prefs.binds[a.id].controller}</option>}
                {padOptions.map((b) => <option key={b} value={b}>{b}</option>)}</select>{flagged(a.id, "controller") && <> <Pill tone="warn">Conflict</Pill></>}</td></tr>))}
        </tbody></table>
        <div className="faint small" style={{ marginTop: 8 }}>Keys are saved by physical key position. Controller buttons use the standard layout (A, B, X, Y, bumpers, triggers, D-pad). The preview responds to these now; the in-game menu will read the same bindings.</div>
      </Panel>
      <Panel title="Behaviour and accessibility">
        <Field label="Opening the menu"><Segmented label="Open mode" value={prefs.openMode} options={[{ value: "toggle", label: "Toggle" }, { value: "hold", label: "Hold to open" }]} onChange={(v) => update((p) => ({ ...p, openMode: v }))} /></Field>
        <Field label="Navigation speed" hint="How fast a held direction repeats."><Slide value={prefs.navSpeed} min={1} max={5} unit="" onChange={(n) => update((p) => ({ ...p, navSpeed: n }))} /></Field>
        <Field label="High contrast"><Switch label="High contrast" checked={prefs.highContrast} onChange={(v) => update((p) => ({ ...p, highContrast: v }))} /></Field>
        <Field label="Reduce motion" hint="Turns menu animations off."><Switch label="Reduce motion" checked={prefs.reduceMotion} onChange={(v) => update((p) => ({ ...p, reduceMotion: v }))} /></Field>
        <Field label="Text size" hint="Also on Layout & theme."><Slide value={prefs.fontScale} min={85} max={140} onChange={(n) => update((p) => ({ ...p, fontScale: n }))} /></Field>
      </Panel>
    </div>
  );
}

// ------------------------------------------------------------------ games tab
function Games({ prefs, update }: { prefs: Prefs; update: Update }) {
  return (
    <div className="stack">
      <Panel title="Game adapters">
        <p className="muted" style={{ margin: "0 0 12px", maxWidth: "76ch" }}>Each game gets its own compatibility adapter that decides which menu features exist. An adapter only claims a feature list once it has been written and verified for that game, so only GTA V Legacy has a simulated menu so far.</p>
        <div className="list">{GAME_ADAPTERS.map((g) => (
          <div key={g.id} className="list-row row-between" style={{ alignItems: "flex-start" }}>
            <div style={{ minWidth: 0 }}><div className="row"><strong>{g.name}</strong>{g.support === "preview" ? <Pill tone="warn">Simulated preview</Pill> : <Pill>Planned</Pill>}{prefs.gameId === g.id && <Pill tone="ok">Previewing</Pill>}</div><div className="faint small">{g.note}</div></div>
            <Button small onClick={() => update((p) => ({ ...p, gameId: g.id }))} disabled={prefs.gameId === g.id}>Preview</Button>
          </div>))}</div>
      </Panel>
      <Panel title="Optional expansion: Emergency Response">
        <Field label="Show Emergency Response in the menu" hint="Simulated. When the real expansion is installed, its options will appear automatically. The standard menu works without it."><Switch label="Emergency Response installed (simulated)" checked={prefs.emergencyInstalled} onChange={(v) => update((p) => ({ ...p, emergencyInstalled: v }))} /></Field>
      </Panel>
    </div>
  );
}

// ------------------------------------------------------------------ installation & diagnostics tab
function Install({ prefs, update, reset, replace }: { prefs: Prefs; update: Update; reset: () => void; replace: (p: Prefs) => void }) {
  const { settings } = useApp();
  const [live, setLive] = useState<LiveStatus | null>(null);
  useEffect(() => { let off = false; const f = () => liveGame.status().then((s) => { if (!off) setLive(s); }).catch(() => undefined); f(); const t = window.setInterval(f, 3000); return () => { off = true; window.clearInterval(t); }; }, []);
  const st = live?.status ?? null;
  const fresh = !!st && Date.now() / 1000 - st.updatedAt < 10;
  const text = serialisePrefs(prefs);
  const [paste, setPaste] = useState("");
  const [msg, setMsg] = useState<string | null>(null);
  const stored = ((settings as Record<string, string>).live_prefs ?? "").length;
  const parts: { name: string; status: string; tone: "ok" | "warn" | "plain" }[] = [
    { name: "ModForge In-Game Menu", status: fresh ? `Running in the game (${st!.overlay})` : "Built into the runtime (v0.4.25). Not verified in a game yet", tone: fresh && st!.overlay === "ok" ? "ok" : "warn" },
    { name: "ModForge ASI Loader", status: "Experimental. Installed with the runtime from Runtime Centre", tone: "warn" },
    { name: "ModForge Core Runtime", status: "Installable from Runtime Centre. Writes are off", tone: "ok" },
    { name: "Native Game API", status: "Planned", tone: "plain" },
    { name: "Script Framework", status: "Planned", tone: "plain" },
    { name: "Emergency Response", status: "Optional expansion, planned", tone: "plain" },
  ];
  return (
    <div className="stack">
      <Panel title="Menu installation">
        <table className="fx"><thead><tr><th>Component</th><th>Status</th></tr></thead><tbody>{parts.map((p) => <tr key={p.name}><td>{p.name}</td><td><Pill tone={p.tone}>{p.status}</Pill></td></tr>)}</tbody></table>
        <div className="row" style={{ marginTop: 12, flexWrap: "wrap" }}>
          <Link to="/runtime" style={{ color: "var(--ember-hot)" }}>Open Runtime Centre</Link>
        </div>
        <div className="faint small" style={{ marginTop: 8 }}>The menu is part of the runtime. Install and update both from Runtime Centre with one button; the Runtime Centre also shows which version is actually running inside GTA V.</div>
      </Panel>
      <Panel title="In-game menu">
        {live?.recovery && (
          <div className="banner bad" role="alert" style={{ marginBottom: 12 }}>
            <strong>The in-game menu switched itself off ({live.recovery.reason}).</strong> {live.recovery.detail}
            <div className="row" style={{ marginTop: 8 }}><Button variant="primary" onClick={() => liveGame.clearRecovery().then(() => liveGame.status().then(setLive)).catch(() => undefined)}>Re-enable the in-game menu</Button></div>
          </div>
        )}
        {live?.display.mode === "fullscreen" && <div className="banner warn" role="status" style={{ marginBottom: 12 }}>GTA V is set to exclusive fullscreen. Switch it to Borderless: a window drawn over exclusive fullscreen can blank or minimise the game.</div>}
        <p className="muted" style={{ margin: "0 0 12px", maxWidth: "76ch" }}>The in-game menu is drawn as a separate window over GTA V Legacy, so the game must run in <strong>borderless windowed</strong> mode (Windows cannot draw over exclusive fullscreen). It needs the ModForge Runtime, and it is untested in a real game until you run the checks in docs/LIVE_INGAME.md. Every game function stays disabled.</p>
        <Field label="Show the menu in the game" hint="Off hides it completely. Takes effect within a second."><Switch label="Show the menu in the game" checked={prefs.ingameEnabled} onChange={(v) => update((p) => ({ ...p, ingameEnabled: v }))} /></Field>
        <Field label="Keyboard focus while open" hint="Poll (recommended): the menu never takes focus, so the game keeps rendering; until native access exists the game also still sees the menu keys. Focus: the menu takes focus so the game does not get the keys, but a borderless game may pause or blank, like Alt-Tab."><Segmented label="Input mode" value={prefs.inputMode} options={[{ value: "poll", label: "Poll (recommended)" }, { value: "focus", label: "Focus" }]} onChange={(v) => update((p) => ({ ...p, inputMode: v, focusChosen: v === "focus" }))} /></Field>
        <Field label="Synchronisation" hint="Changes made in the game (layout, section) arrive here within a few seconds. Last change wins."><Pill tone={live?.prefsFile ? "ok" : "plain"}>{live?.prefsFile ? "Preferences file in place" : "Created when you next change a setting"}</Pill></Field>
        <dl className="kv" style={{ marginTop: 10 }}>
          <dt>Last report from the game</dt><dd>{st ? (fresh ? "Running now" : `Not running (last seen ${new Date(st.updatedAt * 1000).toLocaleString()})`) : "None yet. Start GTA V with the ModForge Loader and Runtime."}</dd>
          {st && <><dt>Overlay</dt><dd>{st.overlay}{st.error ? `: ${st.error}` : ""}</dd><dt>Game window found</dt><dd>{st.gameWindow ? "Yes" : "No"}</dd><dt>Controller</dt><dd>{st.controller ? "Detected" : "Not detected"}</dd><dt>Frames drawn</dt><dd>{st.renders} (average {st.avgRenderMs.toFixed(2)} ms, slowest {st.maxRenderMs.toFixed(2)} ms)</dd><dt>Display mode (GTA V settings)</dt><dd>{live?.display.mode ?? "unknown"}</dd><dt>Overlay build</dt><dd>{st.overlayBuild ?? "not reported (older runtime)"}</dd><dt>Slow loop passes</dt><dd>{st.loopOverruns}</dd></>}
        </dl>
      </Panel>
      <Panel title="Diagnostics">
        <dl className="kv"><dt>Preferences version</dt><dd>{prefs.v}</dd><dt>Saved size</dt><dd>{stored} characters of 8000</dd><dt>Layout / theme</dt><dd>{prefs.layout} / {themeById(prefs.theme).name}</dd><dt>Game previewed</dt><dd>{GAME_ADAPTERS.find((g) => g.id === prefs.gameId)?.name}</dd></dl>
        <div className="row" style={{ marginTop: 10, flexWrap: "wrap" }}>
          <Button small onClick={() => { void navigator.clipboard?.writeText(text).then(() => setMsg("Preferences copied.")).catch(() => setMsg("Copy was blocked. Select the text below instead.")); }}>Copy preferences</Button>
          <Button small variant="quiet" onClick={() => { reset(); setMsg("Preferences reset to defaults."); }}>Reset to defaults</Button>
        </div>
        <textarea className="input" readOnly value={text} rows={3} aria-label="Preferences" style={{ width: "100%", marginTop: 10, fontFamily: "var(--mono, monospace)", fontSize: 12 }} />
        <div className="field" style={{ marginTop: 10 }}><label htmlFor="lv-import">Import preferences</label>
          <textarea id="lv-import" className="input" rows={3} value={paste} onChange={(e) => setPaste(e.target.value)} placeholder="Paste preferences copied from another ModForge" style={{ width: "100%" }} /></div>
        <Button small disabled={!paste.trim()} onClick={() => { const p = parsePrefs(paste); replace(p); setMsg("Imported. Anything missing or invalid was replaced with a default."); setPaste(""); }}>Import</Button>
        {msg && <div className="muted small" style={{ marginTop: 8 }}>{msg}</div>}
      </Panel>
    </div>
  );
}
