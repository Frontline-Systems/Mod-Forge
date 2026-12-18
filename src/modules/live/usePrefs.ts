import { useCallback, useEffect, useRef, useState } from "react";
import { useApp } from "../../app/AppContext";
import { DEFAULT_PREFS, parsePrefs, sanitise, serialisePrefs, type Prefs } from "./model";

/**
 * Menu preferences, remembered across sessions in the app's settings table (key live_prefs). One copy is shared by the Desktop
 * pages and the interactive preview, so a change anywhere shows everywhere. Once the in-game menu exists it reads the same copy.
 */
export function useLivePrefs() {
  const { settings, setSetting } = useApp();
  const stored = (settings as Record<string, string>).live_prefs ?? "";
  const [prefs, setPrefs] = useState<Prefs>(() => (stored ? parsePrefs(stored) : DEFAULT_PREFS));
  const timer = useRef<number | undefined>(undefined);
  const latest = useRef(prefs);
  latest.current = prefs;
  const firstLoad = useRef(true);

  // Pick up a value that arrived after the first render (settings load asynchronously).
  useEffect(() => { if (firstLoad.current && stored) { firstLoad.current = false; setPrefs(parsePrefs(stored)); } }, [stored]);

  const save = useCallback(() => { void setSetting("live_prefs", serialisePrefs(latest.current)); }, [setSetting]);
  const update = useCallback((f: (p: Prefs) => Prefs) => {
    setPrefs((p) => sanitise(f(p)));
    firstLoad.current = false;
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(save, 350);
  }, [save]);
  useEffect(() => () => { window.clearTimeout(timer.current); }, []);
  const reset = useCallback(() => { setPrefs(DEFAULT_PREFS); void setSetting("live_prefs", serialisePrefs(DEFAULT_PREFS)); }, [setSetting]);
  return { prefs, update, reset, replace: (p: Prefs) => { setPrefs(p); void setSetting("live_prefs", serialisePrefs(p)); } };
}
