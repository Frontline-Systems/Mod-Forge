import type { ReactNode } from "react";
import type { IconName } from "../components/Icon";
import { Overview } from "../modules/overview/Overview";
import { Games } from "../modules/games/Games";
import { Downloads } from "../modules/downloads/Downloads";
import { Profiles } from "../modules/profiles/Profiles";
import { Studio } from "../modules/studio/Studio";
import { SaveStudio } from "../modules/savestudio/SaveStudio";
import { ModInstaller } from "../modules/installer/ModInstaller";
import { RepairCentre } from "../modules/installer/RepairCentre";
import { RuntimeCentre } from "../modules/runtime/RuntimeCentre";
import { LiveSettings } from "../modules/live/LiveSettings";
import { Backups } from "../modules/backups/Backups";
import { Settings } from "../modules/settings/Settings";

/**
 * The module registry drives both the sidebar and the routes. A future module
 * (Save Studio, Repair Centre, ...) is one entry here plus its folder under
 * src/modules; the shell itself does not change.
 */
export interface ModuleDef {
  id: string;
  label: string;
  path: string;
  icon: IconName;
  group: "main" | "tools" | "system";
  /** Shown beside the label when a module is only a foundation. */
  note?: string;
  /** Routable but not shown in the sidebar. */
  hidden?: boolean;
  element: ReactNode;
}

export const modules: ModuleDef[] = [
  { id: "overview", label: "Overview", path: "/overview", icon: "home", group: "main", element: <Overview /> },
  { id: "library", label: "Games", path: "/library", icon: "gamepad", group: "main", element: <Games /> },
  { id: "saves", label: "Save Studio", path: "/saves", icon: "grid", group: "main", element: <SaveStudio /> },
  { id: "downloads", label: "Downloads", path: "/downloads", icon: "tray", group: "main", note: "Foundation", element: <Downloads /> },
  { id: "settings", label: "Settings", path: "/settings", icon: "gear", group: "system", element: <Settings /> },
  // Still routable (and used by the game dashboard) but no longer in the sidebar: Games is the hub.
  { id: "studio", label: "Game File Studio", path: "/studio", icon: "studio", group: "tools", hidden: true, element: <Studio /> },
  { id: "installer", label: "Mod Installer", path: "/installer", icon: "plus", group: "tools", hidden: true, element: <ModInstaller /> },
  { id: "runtime", label: "Runtime Centre", path: "/runtime", icon: "terminal", group: "tools", hidden: true, element: <RuntimeCentre /> },
  { id: "live", label: "In-Game Menu", path: "/live", icon: "gamepad", group: "tools", hidden: true, element: <LiveSettings /> },
  { id: "repair", label: "Repair Centre", path: "/repair", icon: "refresh", group: "tools", hidden: true, element: <RepairCentre /> },
  { id: "backups", label: "Backups", path: "/backups", icon: "backups", group: "tools", hidden: true, element: <Backups /> },
  { id: "profiles", label: "Profiles", path: "/profiles", icon: "profiles", group: "tools", hidden: true, element: <Profiles /> },
];

export const groupTitles: Record<ModuleDef["group"], string | null> = { main: null, tools: "Tools", system: null };
