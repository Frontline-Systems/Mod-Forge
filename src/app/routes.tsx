import { lazy, type ComponentType, type ReactNode } from "react";
import { Overview } from "../modules/overview/Overview";
import { Planned } from "../modules/planned/Planned";

/**
 * Every page. Pages other than Overview are loaded when first opened, so a module costs nothing until it is used.
 * Adding a module: one entry here, one in nav.ts, and a folder under src/modules.
 */
const page = (load: () => Promise<Record<string, unknown>>, name: string) => {
  const C = lazy(async () => ({ default: (await load())[name] as ComponentType }));
  return <C />;
};

export const routes: { path: string; element: ReactNode }[] = [
  { path: "/overview", element: <Overview /> },
  { path: "/library", element: page(() => import("../modules/games/Games"), "Games") },
  { path: "/saves", element: page(() => import("../modules/savestudio/SaveStudio"), "SaveStudio") },
  { path: "/mods/:section?", element: page(() => import("../modules/mods/ModsCentre"), "ModsCentre") },
  { path: "/studio", element: page(() => import("../modules/studio/Studio"), "Studio") },
  { path: "/repair", element: page(() => import("../modules/installer/RepairCentre"), "RepairCentre") },
  { path: "/backups", element: page(() => import("../modules/backups/Backups"), "Backups") },
  { path: "/updates", element: page(() => import("../modules/updates/Updates"), "Updates") },
  { path: "/settings", element: page(() => import("../modules/settings/Settings"), "Settings") },
  { path: "/help", element: page(() => import("../modules/help/Help"), "Help") },
  { path: "/runtime", element: page(() => import("../modules/runtime/RuntimeCentre"), "RuntimeCentre") },
  { path: "/live", element: page(() => import("../modules/live/LiveSettings"), "LiveSettings") },
  ...(["discover", "graphics", "performance", "hardware", "downloads"] as const).map((id) => ({ path: `/${id}`, element: <Planned id={id} key={id} /> })),
];
