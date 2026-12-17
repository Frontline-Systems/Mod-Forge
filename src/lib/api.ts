// The only place the UI talks to the native side. Every function maps to one
// narrow Rust command; nothing here can read or write files directly.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";

export const inDesktopShell = () => "__TAURI_INTERNALS__" in window;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw new Error(typeof e === "string" ? e : e instanceof Error ? e.message : "Something went wrong");
  }
}

export type Settings = Record<string, string>;
export interface AppInfo {
  name: string; version: string; os: string; arch: string;
  dataDir: string; dbPath: string; logDir: string;
  defaultBackupRoot: string; backupRoot: string; schemaVersion: number;
}
export interface Activity { id: number; ts: string; level: "info" | "warn" | "error"; category: string; message: string }
export interface Stats {
  installations: number; gamesWithInstallation: number; backups: number;
  lastBackupAt: string | null; lastBackupVerified: boolean | null; profiles: number;
}
export interface Overview { version: string; supportedGames: number; stats: Stats; recentActivity: Activity[]; backupRoot: string }
export interface Installation {
  id: number; gameId: string; path: string; source: "auto" | "manual"; origin: string;
  validated: boolean; detectedAt: string; lastSeenAt: string;
}
export interface GameEntry { id: string; name: string; description: string; installations: Installation[] }
export interface Check { label: string; passed: boolean; required: boolean }
export interface Validation { valid: boolean; checks: Check[] }
export interface ScanSummary { found: number; new: number; games: GameEntry[] }
export interface Profile { id: number; name: string; gameId: string | null; createdAt: string }
export interface PlanItem { sourceIndex: number; src: string; rel: string; size: number }
export interface BackupPlan {
  id: string; label: string; sources: string[]; destRoot: string; destDir: string;
  items: PlanItem[]; fileCount: number; totalBytes: number; warnings: string[];
}
export interface BackupResult {
  id: string; label: string; kind: string; destDir: string; sources: string[];
  fileCount: number; totalBytes: number; verified: boolean; createdAt: string;
}
export interface BackupRecord {
  id: string; label: string; kind: "backup" | "safety"; destPath: string; sources: string[];
  fileCount: number; totalBytes: number; verified: boolean; createdAt: string; lastVerifiedAt: string | null;
}
export interface VerifyReport { checked: number; problems: string[] }
export interface RestoreItem { rel: string; target: string; size: number; action: "create" | "overwrite" | "identical" }
export interface RestorePlan {
  id: string; backupId: string; label: string; backupDir: string; targetRoot: string | null;
  items: RestoreItem[]; createCount: number; overwriteCount: number; identicalCount: number; totalBytes: number;
}
export interface RestoreResult { restored: number; skippedIdentical: number; bytes: number; safetyBackup: BackupResult | null }
export interface Diagnostics {
  logFiles: { name: string; bytes: number }[]; logTail: string[];
  migrations: { version: number; name: string; appliedAt: string }[]; dbCheck: string; dbBytes: number;
}
export interface Progress { phase: "copy" | "verify" | "restore" | "safety"; doneFiles: number; totalFiles: number; doneBytes: number; totalBytes: number }

// ----- Game File Studio -----
export interface Capability { id: string; label: string; support: "experimental" | "read-only" | "not-supported"; note: string }
export interface ModsFolderStatus { modsDir: string; exists: boolean; managedFiles: number; managedBytes: number }
export interface StudioContext {
  installation: Installation; game: { id: string; name: string; description: string };
  validation: Validation; capabilities: Capability[]; modsFolder: ModsFolderStatus | null;
}
export interface FsEntry {
  name: string; rel: string; path: string; isDir: boolean; isLink: boolean; size: number;
  modified: number | null; ext: string; kind: string; managed: string | null;
}
export interface Listing { rel: string; parent: string | null; entries: FsEntry[]; truncated: boolean }
export interface SearchResult { entries: FsEntry[]; truncated: boolean; visited: number }
export interface RpfInfo { version: string; entryCount: number; namesLength: number; encryption: string; headerConsistent: boolean; byteOrder: string; note: string }
export interface FileInfo { entry: FsEntry; rpf: RpfInfo | null }
export interface Exported { dest: string; size: number; blake3: string; exportedAt: string }
export interface FolderItem { rel: string; src: string; dest: string; size: number; action: "copy" | "present" | "conflict"; reason: string | null }
export interface FolderPlan {
  id: string; gameDir: string; modsDir: string; modsDirExists: boolean; copyCount: number; copyBytes: number;
  presentCount: number; conflictCount: number; freeSpace: number | null; groups: { name: string; files: number; bytes: number }[];
  conflicts: FolderItem[]; sample: FolderItem[]; warnings: string[]; blockedReason: string | null;
}
export interface FolderResult { operationId: string; copied: number; bytes: number; alreadyPresent: number; conflictsSkipped: number; verified: boolean }
export interface FolderVerify { checked: number; problems: string[] }
export interface ModRecord {
  id: string; name: string; version: string | null; gameId: string; libraryPath: string; fileCount: number;
  totalBytes: number; importedAt: string; installed: boolean; installRoot: string | null; installedAt: string | null;
}
export interface InstallItem { rel: string; dest: string; size: number; action: "create" | "replace" | "same" | "blocked"; reason: string | null }
export interface InstallPlan {
  id: string; modName: string; modsDir: string; create: number; replace: number; same: number; blocked: number;
  bytes: number; freeSpace: number | null; items: InstallItem[]; more: number; warnings: string[]; blockedReason: string | null;
}
export interface InstallResult { operationId: string; created: number; replaced: number; backupId: string | null }
export interface UninstallPlan {
  id: string; modId: string; modName: string;
  items: { rel: string; path: string; action: "remove" | "restore-original" | "leave-modified" | "already-gone" }[];
}
export interface RevertReport { removed: number; restored: number; missing: number; leftAlone: string[]; failed: string[] }
export interface Operation {
  id: string; kind: string; gameId: string; status: "running" | "succeeded" | "failed" | "interrupted" | "rolled_back";
  summary: string; filesAffected: number; backupId: string | null; recovery: string; startedAt: string; finishedAt: string | null;
}

export const studio = {
  context: (installationId: number) => call<StudioContext>("studio_context", { installationId }),
  listDir: (installationId: number, rel: string) => call<Listing>("studio_list_dir", { installationId, rel }),
  search: (installationId: number, query: string, exts: string[]) => call<SearchResult>("studio_search", { installationId, query, exts }),
  fileInfo: (installationId: number, rel: string) => call<FileInfo>("studio_file_info", { installationId, rel }),
  fileHash: (installationId: number, rel: string) => call<{ blake3: string; size: number }>("studio_file_hash", { installationId, rel }),
  exportFile: (installationId: number, rel: string, destDir: string) => call<Exported>("studio_export_file", { installationId, rel, destDir }),
  foldersPlan: (installationId: number) => call<FolderPlan>("mods_folder_plan", { installationId }),
  foldersExecute: (planId: string) => call<FolderResult>("mods_folder_execute", { planId, confirmed: true }),
  foldersVerify: (installationId: number) => call<FolderVerify>("mods_folder_verify", { installationId }),
  modImport: (installationId: number, source: string) => call<ModRecord>("mod_import", { installationId, source }),
  modList: () => call<ModRecord[]>("mod_list"),
  installPlan: (modId: string, installationId: number) => call<InstallPlan>("mod_install_plan", { modId, installationId }),
  installExecute: (planId: string) => call<InstallResult>("mod_install_execute", { planId, confirmed: true }),
  uninstallPlan: (modId: string) => call<UninstallPlan>("mod_uninstall_plan", { modId }),
  uninstallExecute: (planId: string) => call<RevertReport>("mod_uninstall_execute", { planId, confirmed: true }),
  modRemove: (modId: string) => call<void>("mod_remove", { modId }),
  operations: (limit = 100) => call<Operation[]>("operations_list", { limit }),
  recover: (id: string) => call<RevertReport>("operation_recover", { id, confirmed: true }),
};

export const api = {
  appInfo: () => call<AppInfo>("app_info"),
  getSettings: () => call<Settings>("get_settings"),
  setSetting: (key: string, value: string) => call<Settings>("set_setting", { key, value }),
  overview: () => call<Overview>("overview"),
  listActivity: (limit = 50) => call<Activity[]>("list_activity", { limit }),
  diagnostics: () => call<Diagnostics>("diagnostics"),
  openLocation: (kind: "data" | "logs" | "backups") => call<void>("open_location", { kind }),

  listGames: () => call<GameEntry[]>("list_games"),
  scanGames: () => call<ScanSummary>("scan_games"),
  validateGamePath: (gameId: string, path: string) => call<Validation>("validate_game_path", { gameId, path }),
  addInstallation: (gameId: string, path: string) => call<Installation>("add_installation", { gameId, path }),
  removeInstallation: (id: number) => call<void>("remove_installation", { id }),

  listProfiles: () => call<Profile[]>("list_profiles"),
  createProfile: (name: string, gameId: string | null) => call<Profile>("create_profile", { name, gameId }),
  deleteProfile: (id: number) => call<void>("delete_profile", { id }),

  backupPlan: (sources: string[], label: string, destRoot: string | null) =>
    call<BackupPlan>("backup_plan", { sources, label, destRoot }),
  backupExecute: (planId: string) => call<BackupResult>("backup_execute", { planId }),
  backupList: () => call<BackupRecord[]>("backup_list"),
  backupVerify: (id: string) => call<VerifyReport>("backup_verify", { id }),
  restorePlan: (backupId: string, targetRoot: string | null) => call<RestorePlan>("restore_plan", { backupId, targetRoot }),
  restoreExecute: (planId: string, confirmed: boolean) => call<RestoreResult>("restore_execute", { planId, confirmed }),
};

export const onProgress = (fn: (p: Progress) => void) => listen<Progress>("backup-progress", (e) => fn(e.payload));

/** Native pickers only return a path; the backend validates whatever is chosen. */
export async function pickFolder(): Promise<string | null> {
  const r = await open({ directory: true, multiple: false });
  return typeof r === "string" ? r : null;
}
export async function pickFile(): Promise<string | null> {
  const r = await open({ directory: false, multiple: false });
  return typeof r === "string" ? r : null;
}
