// Browser preview only. Replaces the native side. "Empty PC" is honest and empty; "Sample library" is invented data so the
// main screens can be reviewed, and the preview bar says so. None of this is part of the desktop app.
import { mockIPC } from "@tauri-apps/api/mocks";
import legacy from "../crates/mf-integration/integrations/gta5-legacy.json";
import enhanced from "../crates/mf-integration/integrations/gta5-enhanced.json";
import rdr2 from "../crates/mf-integration/integrations/rdr2.json";
import pkg from "../package.json";

export const mode = { sample: false };
const none = "(not available in preview)";
const settings: Record<string, string> = {
  theme: "forge", accent: "", bg_style: "charcoal", custom_themes: "[]", seasonal_auto: "false", seasonal_dismissed: "", seasonal_fx: "true", accent_glow: "false", gradient_fx: "false",
  page_transitions: "true", animate_headers: "false", sidebar_collapsed: "false", sidebar_labels: "false", sidebar_layout: "grouped", sidebar_width: "256", sidebar_spacing: "normal", sidebar_icons: "true",
  sidebar_headings: "true", sidebar_soon: "true", sidebar_anim: "true", sidebar_groups: "", ui_scale: "100", card_radius: "10", banner_mode: "spotlight", banner_image: "", banner_pos_x: "50", banner_pos_y: "50",
  banner_brightness: "100", banner_overlay: "25", banner_height: "190", density: "comfortable", reduce_motion: "false", start_page: "overview", log_level: "info", update_channel: "development", update_auto_check: "false",
  backup_root: "", live_prefs: "", ss_autoscan: "false", ss_bg_refresh: "false",
};
const info = { name: "ModForge", version: pkg.version, os: "browser preview", arch: "n/a", dataDir: none, dbPath: none, logDir: none, defaultBackupRoot: none, backupRoot: none, schemaVersion: 10 };
const names: [string, string][] = [["gta5-legacy", "Grand Theft Auto V Legacy"], ["gta5-enhanced", "Grand Theft Auto V Enhanced"], ["rdr2", "Red Dead Redemption 2"], ["fivem", "FiveM"]];
const inst = (id: number, gameId: string, path: string, origin: string, installedMods: number, valid = true) => ({ id, gameId, path, source: "auto", origin, validated: valid, detectedAt: "2026-12-30T18:00:00Z", lastSeenAt: "2026-12-30T18:00:00Z", installedMods, folderExists: valid, valid, problems: valid ? [] : ["RDR2.exe is missing"] });
const sample: Record<string, unknown[]> = {
  "gta5-legacy": [inst(1, "gta5-legacy", "D:\\Games\\Grand Theft Auto V", "steam", 6)],
  "gta5-enhanced": [inst(2, "gta5-enhanced", "D:\\Games\\Grand Theft Auto V Enhanced", "epic", 0)],
  rdr2: [inst(3, "rdr2", "E:\\Games\\Red Dead Redemption 2", "rockstar", 0, false)],
};
const games = () => names.map(([id, name]) => ({ id, name, description: "", installations: mode.sample ? sample[id] ?? [] : [] }));
const activity = [["2026-12-30T18:42:00Z", "info", "Backup \"Before map pack\" created and verified"], ["2026-12-30T18:31:00Z", "warn", "Red Dead Redemption 2 was not found where it was recorded"], ["2026-12-30T18:30:00Z", "info", "Scan finished. 3 installations found, 3 new"]]
  .map(([ts, level, message], id) => ({ id, ts, level, message, category: "app" }));
const backups = [{ id: "b1", label: "Before map pack", kind: "backup", destPath: none, sources: ["D:\\Games\\Grand Theft Auto V\\mods"], fileCount: 214, totalBytes: 3_412_000_000, verified: true, createdAt: "2026-12-30T18:42:00Z", lastVerifiedAt: "2026-12-30T18:42:00Z" }];
const na = () => { throw "This needs the desktop app. The preview cannot reach your PC."; };

mockIPC((cmd, args) => {
  switch (cmd) {
    case "app_info": return info;
    case "get_settings": return { ...settings };
    case "set_settings_many": { for (const [k, v] of (args as { items: [string, string][] }).items) settings[k] = v; return { ...settings }; }
    case "set_setting": { const a = args as { key: string; value: string }; settings[a.key] = a.value; return { ...settings }; }
    case "banner_load": return "";
    case "integrations_list": return [legacy, enhanced, rdr2];
    case "update_status": return { version: pkg.version, channel: settings.update_channel, supported: false, rehearsal: false, lastCheck: null, history: [] };
    case "overview": return { version: info.version, supportedGames: 4, backupRoot: none, recentActivity: mode.sample ? activity : [], stats: { installations: 0, gamesWithInstallation: 0, backups: 0, lastBackupAt: null, lastBackupVerified: null, profiles: 0 } };
    case "games_overview": case "list_games": return games();
    case "backup_list": return mode.sample ? backups : [];
    case "artwork_all": return {};
    case "list_activity": case "list_profiles": case "mod_list": case "operations_list": case "saves_list": case "saves_history": case "saves_recently_opened": return [];
    case "scan_games": return { found: 0, new: 0, games: games() };
    case "diagnostics": return { logFiles: [], logTail: [], migrations: [], dbCheck: "not available in preview", dbBytes: 0 };
    case "saves_overview": return { stats: { total: 0, pc: 0, missing: 0, withBackup: 0, backups: 0, latestBackupAt: null, imports: 0, exports: 0 }, recentImports: [], recentExports: [], recentActivity: [] };
    case "saves_touch": return null;
    case "saves_paths": return { importsRoot: none, backupRoot: none };
    default: return na();
  }
}, { shouldMockEvents: true });
