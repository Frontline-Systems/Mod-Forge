import { activeSeason, readCustomList, resolveTheme, themeVars, withAccent, type CustomTheme, type Season, type ThemeDef } from "../lib/themes";
import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { api, type AppInfo, type Settings } from "../lib/api";

interface Toast { id: number; tone: "ok" | "error"; text: string }

interface Ctx {
  info: AppInfo;
  settings: Settings;
  setSetting: (key: string, value: string) => Promise<void>;
  refreshInfo: () => Promise<void>;
  notify: (tone: Toast["tone"], text: string) => void;
  /** Change several settings together (all validated first). */
  setSettings: (items: [string, string][]) => Promise<void>;
  customThemes: CustomTheme[];
  /** Temporary preview of a theme id; nothing is saved. */
  preview: string | null;
  setPreview: (id: string | null) => void;
  /** The theme actually showing right now (preview, automatic season, or the saved choice). */
  active: ThemeDef;
  season: Season | null;
  /** Optional second breadcrumb level shown in the top bar (e.g. a Save Studio section). */
  crumb: string | null;
  setCrumb: (c: string | null) => void;
}

const AppCtx = createContext<Ctx | null>(null);
export const useApp = () => {
  const c = useContext(AppCtx);
  if (!c) throw new Error("useApp must be used inside AppProvider");
  return c;
};

export function AppProvider({ info: initialInfo, initial, children }: { info: AppInfo; initial: Settings; children: ReactNode }) {
  const [info, setInfo] = useState(initialInfo);
  const [settings, setSettings] = useState(initial);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [preview, setPreview] = useState<string | null>(null);
  const [crumb, setCrumb] = useState<string | null>(null);

  const notify = useCallback((tone: Toast["tone"], text: string) => {
    const id = Date.now() + Math.random();
    setToasts((t) => [...t, { id, tone, text }]);
    setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), tone === "error" ? 9000 : 4500);
  }, []);

  const setSetting = useCallback(async (key: string, value: string) => {
    try {
      setSettings(await api.setSetting(key, value));
    } catch (e) {
      notify("error", e instanceof Error ? e.message : String(e));
    }
  }, [notify]);

  const refreshInfo = useCallback(async () => setInfo(await api.appInfo()), []);

  const setSettingsMany = useCallback(async (items: [string, string][]) => {
    try { setSettings(await api.setSettings(items)); } catch (e) { notify("error", e instanceof Error ? e.message : String(e)); }
  }, [notify]);

  const customThemes = useMemo(() => readCustomList(settings.custom_themes), [settings.custom_themes]);
  const auto = settings.seasonal_auto === "true" ? activeSeason(new Date()) : null;
  const autoId = auto && settings.seasonal_dismissed !== auto.key ? auto.season : null;
  const active = useMemo(() => {
    const t = resolveTheme(preview ?? autoId ?? settings.theme, customThemes);
    // The accent choice applies to the saved theme. Previews, seasons and custom themes show their own colours.
    return preview || autoId || t.kind !== "standard" ? t : { ...t, tokens: withAccent(t.tokens, settings.accent) };
  }, [preview, autoId, settings.theme, settings.accent, customThemes]);
  const season = active.season ?? null;

  useEffect(() => {
    const el = document.documentElement;
    const vars = themeVars(active.tokens, { blackBg: settings.bg_style === "black", glow: settings.accent_glow === "true", gradient: settings.gradient_fx === "true" });
    for (const [k, v] of Object.entries(vars)) el.style.setProperty(k, v);
    el.style.setProperty("--radius", `${settings.card_radius}px`);
    el.style.setProperty("--ui-scale", String(Number(settings.ui_scale) / 100));
    el.dataset.theme = active.id;
    el.dataset.density = settings.density;
    el.dataset.reduceMotion = settings.reduce_motion;
    el.dataset.bg = settings.bg_style;
    el.dataset.glow = settings.accent_glow;
    el.dataset.transitions = settings.page_transitions;
    el.dataset.headers = settings.animate_headers;
    el.dataset.fx = settings.seasonal_fx;
    el.dataset.sidebar = settings.sidebar_collapsed === "true" ? "collapsed" : "full";
    el.dataset.sidebarLabels = settings.sidebar_labels;
    el.dataset.season = season ?? "";
  }, [active, season, settings.bg_style, settings.accent_glow, settings.gradient_fx, settings.card_radius, settings.ui_scale, settings.density, settings.reduce_motion,
    settings.page_transitions, settings.animate_headers, settings.seasonal_fx, settings.sidebar_collapsed, settings.sidebar_labels]);

  // Decorative animation pauses while the window is hidden or minimised.
  useEffect(() => {
    const f = () => { document.documentElement.dataset.active = document.hidden ? "false" : "true"; };
    f(); document.addEventListener("visibilitychange", f);
    return () => document.removeEventListener("visibilitychange", f);
  }, []);

  const value = useMemo(() => ({ info, settings, setSetting, refreshInfo, notify, setSettings: setSettingsMany, customThemes, preview, setPreview, active, season, crumb, setCrumb }), [info, settings, setSetting, refreshInfo, notify, setSettingsMany, customThemes, preview, active, season, crumb]);
  return (
    <AppCtx.Provider value={value}>
      {children}
      <div className="toasts" role="status" aria-live="polite">
        {toasts.map((t) => <div key={t.id} className={`toast ${t.tone}`}>{t.text}</div>)}
      </div>
    </AppCtx.Provider>
  );
}
