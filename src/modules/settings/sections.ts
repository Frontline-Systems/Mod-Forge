import type { IconName } from "../../components/Icon";

export type Sec = { id: string; label: string; icon: IconName; words: string };
export const SECTIONS: Sec[] = [
  { id: "general", label: "General", icon: "settings", words: "start page open launch" },
  { id: "appearance", label: "Appearance", icon: "palette", words: "theme density motion dark black" },
  { id: "games", label: "Games & Storage", icon: "folder", words: "artwork images steamgriddb cache data folder" },
  { id: "mods", label: "Mods & Installation", icon: "sliders", words: "mods installer install" },
  { id: "backups", label: "Backups & Recovery", icon: "clock", words: "backup restore location" },
  { id: "savestudio", label: "Save Studio", icon: "saves", words: "saves save studio scan export folder" },
  { id: "privacy", label: "Privacy & Security", icon: "lock", words: "privacy security telemetry network" },
  { id: "ingame", label: "In-Game Tools", icon: "terminal", words: "runtime centre loader modforge live menu" },
  { id: "advanced", label: "Logs and Database", icon: "file", words: "logs diagnostics database" },
  { id: "about", label: "About ModForge", icon: "info", words: "about version system" },
];
