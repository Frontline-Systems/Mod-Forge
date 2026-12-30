import { useEffect, useState, type ReactNode } from "react";
import { HashRouter, Navigate, Route, Routes } from "react-router-dom";
import { api, inDesktopShell, type AppInfo, type Settings } from "../lib/api";
import { ArtworkProvider } from "../lib/artwork";
import { Mark } from "../components/Mark";
import { AppProvider } from "./AppContext";
import { UpdatesProvider } from "./UpdatesContext";
import { Shell } from "./Shell";
import { routes } from "./routes";

type Boot = { state: "loading" } | { state: "error"; message: string } | { state: "ready"; info: AppInfo; settings: Settings };

function Notice({ title, children }: { title: string; children: ReactNode }) {
  return <div className="boot"><Mark size={44} /><h1 className="title">{title}</h1><p className="lede">{children}</p></div>;
}

export function App() {
  const [boot, setBoot] = useState<Boot>({ state: "loading" });

  useEffect(() => {
    if (!inDesktopShell()) { setBoot({ state: "error", message: "desktop-shell" }); return; }
    Promise.all([api.appInfo(), api.getSettings()])
      .then(([info, settings]) => setBoot({ state: "ready", info, settings }))
      .catch((e) => setBoot({ state: "error", message: e instanceof Error ? e.message : String(e) }));
  }, []);

  if (boot.state === "loading") return <div className="boot" role="status" aria-label="Starting ModForge"><Mark size={44} /></div>;
  if (boot.state === "error") {
    return boot.message === "desktop-shell"
      ? <Notice title="Open ModForge as a desktop app">Every game and file feature runs in the desktop app, so this page does nothing in a browser. Start it with <span className="mono">npm run tauri dev</span>.</Notice>
      : <Notice title="ModForge could not load its data">{boot.message}</Notice>;
  }

  return (
    <AppProvider info={boot.info} initial={boot.settings}>
      <ArtworkProvider>
        <HashRouter>
          <UpdatesProvider>
            <Routes>
              <Route element={<Shell />}>
                <Route index element={<Navigate to={boot.settings.start_page === "library" ? "/library" : "/overview"} replace />} />
                {routes.map((r) => <Route key={r.path} path={r.path} element={r.element} />)}
                {/* Addresses used by 0.4. */}
                <Route path="/installer" element={<Navigate to="/mods/my-mods" replace />} />
                <Route path="/profiles" element={<Navigate to="/mods/profiles" replace />} />
                <Route path="*" element={<Navigate to="/overview" replace />} />
              </Route>
            </Routes>
          </UpdatesProvider>
        </HashRouter>
      </ArtworkProvider>
    </AppProvider>
  );
}
