// Browser preview only. Replaces the native side with an honest, empty one:
// no games found, no backups, no mods, no history. Nothing here is sample data.
import { mockIPC } from "@tauri-apps/api/mocks";

const settings: Record<string, string> = {
  theme: "forge", bg_style: "charcoal", custom_themes: "[]", seasonal_auto: "false", seasonal_dismissed: "", seasonal_fx: "true",
  accent_glow: "true", gradient_fx: "true", page_transitions: "true", animate_headers: "true", sidebar_collapsed: "false", sidebar_labels: "false", sidebar_layout: "grouped", sidebar_width: "236", sidebar_spacing: "normal", sidebar_icons: "true", sidebar_headings: "true", sidebar_soon: "true", sidebar_anim: "true", sidebar_groups: "",
  ui_scale: "100", card_radius: "12", banner_mode: "original", banner_image: "", banner_pos_x: "50", banner_pos_y: "50",
  banner_brightness: "100", banner_overlay: "25", banner_height: "190",
  density: "comfortable", reduce_motion: "false", start_page: "overview", log_level: "info",
};
const info = {
  name: "ModForge", version: "0.4.22", os: "browser preview", arch: "n/a",
  dataDir: "(not available in preview)", dbPath: "(not available in preview)", logDir: "(not available in preview)",
  defaultBackupRoot: "(not available in preview)", backupRoot: "(not available in preview)", schemaVersion: 2,
};
const games = [
  ["gta5-legacy", "Grand Theft Auto V Legacy", "The original PC release of Grand Theft Auto V."],
  ["gta5-enhanced", "Grand Theft Auto V Enhanced", "The Enhanced edition of Grand Theft Auto V for PC."],
  ["rdr2", "Red Dead Redemption 2", "Red Dead Redemption 2 for PC."],
  ["fivem", "FiveM", "The FiveM multiplayer client for GTA V."],
].map(([id, name, description]) => ({ id, name, description, installations: [] }));

const na = () => { throw "This needs the desktop app. The preview has no native side."; };

mockIPC((cmd, args) => {
  switch (cmd) {
    case "app_info": return info;
    case "get_settings": return settings;
    case "set_settings_many": { for (const [k, v] of (args as { items: [string, string][] }).items) settings[k] = v; return { ...settings }; }
    case "banner_load": return "";
    case "set_setting": { const a = args as { key: string; value: string }; settings[a.key] = a.value; return { ...settings }; }
    case "overview":
      return { version: info.version, supportedGames: 4, backupRoot: info.backupRoot, recentActivity: [],
        stats: { installations: 0, gamesWithInstallation: 0, backups: 0, lastBackupAt: null, lastBackupVerified: null, profiles: 0 } };
    case "list_activity": case "list_profiles": case "backup_list": case "mod_list": case "operations_list": return [];
    case "list_games": return games;
    case "scan_games": return { found: 0, new: 0, games };
    case "diagnostics": return { logFiles: [], logTail: [], migrations: [], dbCheck: "n/a in preview", dbBytes: 0 };
    case "saves_overview": return { stats: { total: 0, pc: 0, missing: 0, withBackup: 0, backups: 0, latestBackupAt: null, imports: 0, exports: 0 },
      recentImports: [], recentExports: [], recentActivity: [] };
    case "saves_list": return [];
    case "saves_history": return [];
    case "saves_touch": return null;
    case "saves_recently_opened": return [];
    case "saves_paths": return { importsRoot: "(not available in preview)", backupRoot: "(not available in preview)" };
    case "plugin:event|listen": return 0;
    case "plugin:event|unlisten": return null;
    default: return na();
  }
}, { shouldMockEvents: true });

