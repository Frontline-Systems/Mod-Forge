import { customTheme, rgbOf, validHex } from "../lib/themes";
import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { api, type AppInfo, type Settings } from "../lib/api";

interface Toast { id: number; tone: "ok" | "error"; text: string }

interface Ctx {
  info: AppInfo;
  settings: Settings;
  setSetting: (key: string, value: string) => Promise<void>;
  refreshInfo: () => Promise<void>;
  notify: (tone: Toast["tone"], text: string) => void;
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

  useEffect(() => {
    const el = document.documentElement;
    el.dataset.theme = settings.theme;
    el.dataset.density = settings.density;
    el.dataset.reduceMotion = settings.reduce_motion;
    el.dataset.bg = settings.bg_style;
    el.dataset.glow = settings.accent_glow;
    el.dataset.transitions = settings.page_transitions;
    el.dataset.headers = settings.animate_headers;
    const vars = ["--bg", "--surface", "--ember", "--ember-hot", "--accent-rgb"];
    if (settings.theme === "custom" && validHex(settings.custom_accent) && validHex(settings.custom_bg)) {
      const c = customTheme(settings.custom_accent, settings.custom_bg);
      el.style.setProperty("--bg", c.bg); el.style.setProperty("--surface", c.surface);
      el.style.setProperty("--ember", c.accent); el.style.setProperty("--ember-hot", c.hot); el.style.setProperty("--accent-rgb", rgbOf(c.accent));
    } else vars.forEach((v) => el.style.removeProperty(v));
  }, [settings.theme, settings.density, settings.reduce_motion, settings.bg_style, settings.accent_glow, settings.page_transitions, settings.animate_headers, settings.custom_accent, settings.custom_bg]);

  const value = useMemo(() => ({ info, settings, setSetting, refreshInfo, notify }), [info, settings, setSetting, refreshInfo, notify]);
  return (
    <AppCtx.Provider value={value}>
      {children}
      <div className="toasts" role="status" aria-live="polite">
        {toasts.map((t) => <div key={t.id} className={`toast ${t.tone}`}>{t.text}</div>)}
      </div>
    </AppCtx.Provider>
  );
}
