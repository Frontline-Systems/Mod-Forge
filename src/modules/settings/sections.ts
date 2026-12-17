import type { IconName } from "../../components/Icon";

export type Sec = { id: string; label: string; icon: IconName; words: string };
export const SECTIONS: Sec[] = [
  { id: "general", label: "General", icon: "settings", words: "start page open launch" },
  { id: "appearance", label: "Appearance", icon: "palette", words: "theme density motion dark black" },
  { id: "games", label: "Games & Storage", icon: "folder", words: "artwork images steamgriddb cache data folder" },
  { id: "downloads", label: "Downloads", icon: "downloads", words: "downloads" },
  { id: "mods", label: "Mods & Installation", icon: "sliders", words: "mods installer install" },
  { id: "backups", label: "Backups & Recovery", icon: "clock", words: "backup restore location" },
  { id: "savestudio", label: "Save Studio", icon: "saves", words: "saves save studio cloud address" },
  { id: "ps5", label: "PS5 & Save Cloud", icon: "controller", words: "ps5 console save cloud playstation" },
  { id: "notifications", label: "Notifications", icon: "bell", words: "notifications alerts" },
  { id: "privacy", label: "Privacy & Security", icon: "lock", words: "privacy security telemetry network" },
  { id: "updates", label: "Updates", icon: "refresh", words: "updates version" },
  { id: "advanced", label: "Advanced", icon: "terminal", words: "logs diagnostics database" },
  { id: "about", label: "About ModForge", icon: "info", words: "about version system" },
];


