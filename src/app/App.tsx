import { useEffect, useState } from "react";
import { HashRouter, Navigate, Route, Routes } from "react-router-dom";
import { api, inDesktopShell, type AppInfo, type Settings } from "../lib/api";
import { AppProvider } from "./AppContext";
import { ArtworkProvider } from "../lib/artwork";
import { Shell } from "./Shell";
import { modules } from "./modules";

type Boot = { state: "loading" } | { state: "error"; message: string } | { state: "ready"; info: AppInfo; settings: Settings };

function Notice({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <div style={{ height: "100%", display: "grid", placeItems: "center", padding: 32 }}>
      <div style={{ maxWidth: 520 }}>
        <div className="wordmark" style={{ padding: 0, marginBottom: 18 }}>MODFORGE</div>
        <h1 className="title" style={{ fontSize: 22 }}>{title}</h1>
        <p className="lede">{children}</p>
      </div>
    </div>
  );
}

export function App() {
  const [boot, setBoot] = useState<Boot>({ state: "loading" });

  useEffect(() => {
    if (!inDesktopShell()) {
      setBoot({ state: "error", message: "desktop-shell" });
      return;
    }
    Promise.all([api.appInfo(), api.getSettings()])
      .then(([info, settings]) => setBoot({ state: "ready", info, settings }))
      .catch((e) => setBoot({ state: "error", message: e instanceof Error ? e.message : String(e) }));
  }, []);

  if (boot.state === "loading") return null;
  if (boot.state === "error") {
    return boot.message === "desktop-shell" ? (
      <Notice title="Open ModForge as a desktop app">
        This page only works inside the ModForge desktop window, because all game and file features run in the native
        side. Start it with <span className="mono">npm run tauri dev</span>.
      </Notice>
    ) : (
      <Notice title="ModForge could not load its data">{boot.message}</Notice>
    );
  }

  const start = boot.settings.start_page === "library" ? "/library" : "/overview";
  return (
    <AppProvider info={boot.info} initial={boot.settings}>
      <ArtworkProvider>
      <HashRouter>
        <Routes>
          <Route element={<Shell />}>
            <Route index element={<Navigate to={start} replace />} />
            {modules.map((m) => <Route key={m.id} path={m.path} element={m.element} />)}
            {/* Old mod-management routes keep working. */}
            <Route path="/installer" element={<Navigate to="/mods/my-mods" replace />} />
            <Route path="*" element={<Navigate to="/overview" replace />} />
          </Route>
        </Routes>
      </HashRouter>
      </ArtworkProvider>
    </AppProvider>
  );
}
