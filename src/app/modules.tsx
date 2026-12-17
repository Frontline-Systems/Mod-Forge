import type { ReactNode } from "react";
import type { IconName } from "../components/Icon";
import { Overview } from "../modules/overview/Overview";
import { Library } from "../modules/library/Library";
import { Downloads } from "../modules/downloads/Downloads";
import { Profiles } from "../modules/profiles/Profiles";
import { Studio } from "../modules/studio/Studio";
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
  element: ReactNode;
}

export const modules: ModuleDef[] = [
  { id: "overview", label: "Overview", path: "/overview", icon: "overview", group: "main", element: <Overview /> },
  { id: "library", label: "Game Library", path: "/library", icon: "library", group: "main", element: <Library /> },
  { id: "downloads", label: "Downloads", path: "/downloads", icon: "downloads", group: "main", note: "Foundation", element: <Downloads /> },
  { id: "profiles", label: "Profiles", path: "/profiles", icon: "profiles", group: "main", note: "Foundation", element: <Profiles /> },
  { id: "studio", label: "Game File Studio", path: "/studio", icon: "studio", group: "tools", element: <Studio /> },
  { id: "backups", label: "Backups", path: "/backups", icon: "backups", group: "tools", element: <Backups /> },
  { id: "settings", label: "Settings", path: "/settings", icon: "settings", group: "system", element: <Settings /> },
];

export const groupTitles: Record<ModuleDef["group"], string | null> = { main: null, tools: "Tools", system: null };
