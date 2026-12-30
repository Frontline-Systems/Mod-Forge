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
export interface RpfHeader { version: string; entryCount: number; namesLength: number; encryption: "open" | "aes" | "ng" | "unknown"; encryptionWord: number }
export interface RpfEntry { index: number; name: string; path: string; kind: "directory" | "binary" | "resource"; parent: number | null; children: number[]; offset: number; storedSize: number; size: number; compressed: boolean; encrypted: boolean; supported: boolean; reason: string | null }
export interface RpfProblem { severity: "error" | "warn"; entry: number | null; message: string }
export type RpfOpened = { state: "readable"; archive: { header: RpfHeader; entries: RpfEntry[]; problems: RpfProblem[] } } | { state: "locked"; header: RpfHeader; reason: string }
export interface RpfView { opened: RpfOpened | null; stages: [string, "implemented" | "experimental" | "unavailable", string][]; size: number }
export type RpfPreview = { kind: "text"; text: string; truncated: boolean } | { kind: "hex"; dump: string; truncated: boolean } | { kind: "unavailable"; reason: string }
export interface RpfExtracted { dest: string; size: number; blake3: string; verified: boolean; placedInWorkspace: boolean }
export interface FileInfo { entry: FsEntry; rpf: RpfInfo | null }
export interface CmpSide { exists: boolean; size: number; blake3: string; modified: number | null }
export interface DiffLine { kind: "same" | "add" | "del" | "gap"; left: number | null; right: number | null; text: string }
export interface Comparison {
  rel: string; current: CmpSide; original: CmpSide | null; originalSource: string; managedBy: string | null; recordedBlake3: string | null;
  matchesRecorded: boolean | null; verdict: "identical" | "modified" | "missing" | "added-by-mod" | "no-original"; summary: string;
  diff: DiffLine[] | null; diffNote: string | null;
}
export interface ArchiveListing {
  kind: "zip"; entries: { name: string; size: number; compressed: number; isDir: boolean; encrypted: boolean }[]; totalEntries: number; totalBytes: number;
  encrypted: number; truncated: boolean; note: string;
}
export interface Exported { dest: string; size: number; blake3: string; exportedAt: string }
export interface FolderItem { rel: string; src: string; dest: string; size: number; action: "copy" | "present" | "conflict"; reason: string | null }
export interface FolderPlan {
  id: string; gameDir: string; modsDir: string; modsDirExists: boolean; copyCount: number; copyBytes: number;
  presentCount: number; conflictCount: number; freeSpace: number | null; groups: { name: string; files: number; bytes: number }[];
  conflicts: FolderItem[]; sample: FolderItem[]; warnings: string[]; blockedReason: string | null;
}
export interface FolderResult { operationId: string; copied: number; bytes: number; alreadyPresent: number; conflictsSkipped: number; verified: boolean }
export interface WsFile { rel: string; size: number; state: "ok" | "modified" | "missing" | "mod-owned"; repairable: boolean; originalMatches: boolean; detail: string }
export interface WsReport {
  modsDir: string; exists: boolean; structure: [string, boolean][]; valid: boolean; managedFiles: number; managedBytes: number; diskBytes: number;
  otherFiles: number; otherBytes: number; ok: number; modified: number; missing: number; modOwned: number; files: WsFile[]; freeSpace: number | null; installedMods: string[]; notes: string[];
}
export interface WsEstimate { filesToCopy: number; requiredBytes: number; freeBytes: number | null; enough: boolean }
export interface WsRemovePlan { willRemove: string[]; changed: string[]; modOwned: string[]; otherFiles: number; needBackup: string[]; blockers: string[] }
export interface WsRemoveResult { removed: number; keptChanged: number; keptOther: number; foldersRemoved: number; backup: { fileCount: number; destDir: string; verified: boolean } | null }
export interface WsBackup { id: string; label: string; destPath: string; fileCount: number; totalBytes: number; verified: boolean; createdAt: string }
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
  compare: (installationId: number, rel: string) => call<Comparison>("studio_compare", { installationId, rel }),
  archiveList: (installationId: number, rel: string) => call<ArchiveListing>("studio_archive_list", { installationId, rel }),
  fileBackups: (installationId: number, rel: string) => call<BackupRecord[]>("studio_file_backups", { installationId, rel }),
  filePath: (installationId: number, rel: string) => call<string>("studio_file_path", { installationId, rel }),
  fileHash: (installationId: number, rel: string) => call<{ blake3: string; size: number }>("studio_file_hash", { installationId, rel }),
  exportFile: (installationId: number, rel: string, destDir: string) => call<Exported>("studio_export_file", { installationId, rel, destDir }),
  foldersPlan: (installationId: number) => call<FolderPlan>("mods_folder_plan", { installationId }),
  foldersExecute: (planId: string) => call<FolderResult>("mods_folder_execute", { planId, confirmed: true }),
  rpfOpen: (installationId: number, rel: string) => call<RpfView>("rpf_open", { installationId, rel }),
  rpfPreview: (installationId: number, rel: string, index: number) => call<RpfPreview>("rpf_preview", { installationId, rel, index }),
  rpfExtract: (installationId: number, rel: string, index: number, toWorkspace: boolean) => call<RpfExtracted>("rpf_extract", { installationId, rel, index, toWorkspace }),
  wsInspect: (installationId: number) => call<WsReport>("workspace_inspect", { installationId }),
  wsEstimate: (installationId: number) => call<WsEstimate>("workspace_estimate", { installationId }),
  wsRepair: (installationId: number, rel: string) => call<void>("workspace_repair_file", { installationId, rel, confirmed: true }),
  wsBackup: (installationId: number, rels: string[] | null) => call<{ fileCount: number; verified: boolean; destDir: string }>("workspace_backup", { installationId, rels }),
  wsBackups: () => call<WsBackup[]>("workspace_backups"),
  wsRestore: (installationId: number, backupId: string) => call<{ restored: number; skippedIdentical: number }>("workspace_restore", { installationId, backupId, confirmed: true }),
  wsRemovePlan: (installationId: number) => call<WsRemovePlan>("workspace_remove_plan", { installationId }),
  wsRemove: (installationId: number, includeChanged: boolean, reset: boolean) => call<WsRemoveResult>("workspace_remove", { installationId, includeChanged, reset, confirmed: true }),
  foldersVerify: (installationId: number) => call<FolderVerify>("mods_folder_verify", { installationId }),
  modImport: (installationId: number, source: string) => call<ModRecord>("mod_import", { installationId, source }),
  modList: () => call<ModRecord[]>("mod_list"),
  installPlan: (modId: string, installationId: number) => call<InstallPlan>("mod_install_plan", { modId, installationId }),
  installExecute: (planId: string) => call<InstallResult>("mod_install_execute", { planId, confirmed: true }),
  uninstallPlan: (modId: string) => call<UninstallPlan>("mod_uninstall_plan", { modId }),
  uninstallExecute: (planId: string) => call<RevertReport>("mod_uninstall_execute", { planId, confirmed: true }),
  modRemove: (modId: string) => call<void>("mod_remove", { modId }),
  operations: (limit = 100) => call<Operation[]>("operations_list", { limit }),
  operationFiles: (id: string) => call<{ total: number; files: { rel: string; size: number; state: string; hadBackup: boolean }[] }>("operation_files", { id }),
  recover: (id: string) => call<RevertReport>("operation_recover", { id, confirmed: true }),
};

// ----- Smart Mod Installer & Repair Centre (Phase 4) -----
export interface PkgWarning { level: "info" | "warn" | "high"; code: string; detail: string }
export interface PkgManifest {
  name: string | null; version: string | null; author: string; description: string; instructions: string; source: string;
  editions: string[]; requires: { name: string; minVersion: string | null; optional: boolean; note: string }[];
}
export interface PackageReport {
  kind: "zip" | "folder" | "file"; fileName: string; files: { rel: string; size: number }[]; fileCount: number; totalBytes: number;
  manifest: PkgManifest | null; warnings: PkgWarning[]; executables: string[]; layoutNote: string | null; packageBlake3: string;
}
export interface ModPackage {
  modId: string; sourceKind: string; sourcePath: string; packageBlake3: string; author: string; description: string; instructions: string;
  sourceUrl: string; editions: string[]; manifestDeclared: boolean; warnings: string[]; layoutNote: string; createdAt: string;
}
export interface CompatItem { level: "ok" | "warn" | "block"; text: string }
export interface Compat { verdict: "compatible" | "warnings" | "blocked"; items: CompatItem[] }
export interface DepStatus {
  name: string; minVersion: string | null; optional: boolean; state: "satisfied" | "too-old" | "not-installed" | "missing";
  found: { id: string; name: string; version: string | null } | null; note: string;
}
export interface Conflict {
  id: string; kind: "same-file" | "duplicate" | "version" | "dependency" | "library"; severity: "blocking" | "warning"; title: string; detail: string;
  files: string[]; moreFiles: number; mods: { id: string; name: string; version: string | null; installed: boolean }[]; resolutions: string[];
}
export interface InstallView {
  id: string; modName: string; modsDir: string; create: number; replace: number; same: number; blocked: number; bytes: number;
  freeSpace: number | null; items: InstallItem[]; more: number; warnings: string[]; blockedReason: string | null;
}
export interface Preflight {
  modId: string; name: string; version: string | null; gameId: string; compat: Compat; deps: DepStatus[]; conflicts: Conflict[];
  install: InstallView | null; backupFiles: number; newFolders: string[]; requiredBytes: number; packageWarnings: string[];
  blockers: string[]; canInstall: boolean; planId: string | null;
}
export interface ModDetails { record: ModRecord; package: ModPackage | null; dependencies: unknown[]; depStatus: DepStatus[]; compat: Compat; neededBy: string[]; installedFiles: { rel: string; size: number; state: string }[]; installedFileCount: number }
export interface UpdateOffer { installedId: string; name: string; fromVersion: string | null; toId: string; toVersion: string | null }
export interface UpdatePreview {
  fromId: string; toId: string; name: string; fromVersion: string | null; toVersion: string | null; added: string[]; removed: string[]; changed: string[];
  unchanged: number; compat: Compat; deps: DepStatus[]; blockers: string[]; canUpdate: boolean;
}
export interface SwapResult { outcome: "completed" | "rolled-back"; message: string; operationId: string | null }
export interface ModUpdateLog { id: string; gameId: string; name: string; fromVersion: string | null; toVersion: string | null; kind: string; state: string; detail: string; at: string }
export interface ModHealth {
  id: string; name: string; version: string | null; state: "healthy" | "damaged" | "library-damaged"; files: number;
  missing: string[]; modified: string[]; repairable: boolean; note: string; recommendation: string;
}
export interface ConflictBrief { title: string; severity: "blocking" | "warning"; mods: string[]; advice: string }
export interface RepairReport {
  mods: ModHealth[]; healthy: number; damaged: number; interrupted: Operation[]; failed: Operation[]; conflicts: number; conflictDetails: ConflictBrief[]; recommendations: string[]; modsFolderPresent: boolean | null;
}
export interface RepairPreview { planId: string; id: string; modName: string; restore: number; replace: number; items: { rel: string; path: string; action: "restore" | "replace"; size: number }[]; more: number }
export interface RepairLog { id: string; kind: string; modId: string | null; operationId: string | null; outcome: string; detail: string; at: string }

export interface GameGuess { gameId: string; name: string; basis: "declared" | "layout"; supported: boolean; note: string }
export interface Placement { rel: string; target: string | null; meaning: string | null }
export interface Suggestion {
  layout: "recognised" | "partly" | "unrecognised"; detected: GameGuess[]; placements: Placement[]; recognised: number; unrecognised: number;
  outsideModsFolder: string[]; notes: string[]; wizardRoots: string[]; needsWizard: boolean;
}
export interface AdapterInfo { gameId: string; name: string; status: "experimental" | "unavailable"; reason: string; installRoot: string | null; rules: { pattern: string; meaning: string }[] }
export interface ProfileMember { modId: string; name: string; version: string | null; state: "installed" | "in-library" | "missing" }
export interface ProfileView { id: string; name: string; note: string; automatic: boolean; createdAt: string; lastAppliedAt: string | null; mods: ProfileMember[]; active: boolean }
export interface ProfileStep { kind: "install" | "uninstall"; modId: string; name: string; version: string | null }
export interface ProfilePlan { planId: string; id: string; profileId: string; profileName: string; gameId: string; steps: ProfileStep[]; missing: string[]; unchanged: number; blockers: string[]; checks: { name: string; ok: boolean; detail: string }[]; requiredBytes: number; freeBytes: number | null }
export interface ProfileApplied {
  transactionId: string; completed: boolean; rolledBack: boolean; recoveryComplete: boolean;
  steps: { kind: string; name: string; outcome: "done" | "failed" | "skipped" | "rolled_back" | "rollback_failed"; detail: string }[];
  verification: string[]; backupProfile: string | null; message: string;
}
export interface ProfileTxn { id: string; gameId: string; profileId: string; profileName: string; state: "running" | "committed" | "rolled_back" | "rollback_incomplete"; detail: string; startedAt: string; finishedAt: string | null }

export const installer = {
  suggest: (installationId: number, source: string) => call<Suggestion>("pkg_suggest", { installationId, source }),
  importAt: (installationId: number, source: string, destPrefix: string) => call<{ record: ModRecord; report: PackageReport }>("pkg_import_at", { installationId, source, destPrefix }),
  adapters: () => call<AdapterInfo[]>("game_adapters"),
  profiles: (installationId: number) => call<ProfileView[]>("mod_profiles_list", { installationId }),
  profileCreate: (installationId: number, name: string, note: string, modIds: string[], fromInstalled: boolean) => call<void>("mod_profile_create", { installationId, name, note, modIds, fromInstalled }),
  profileEdit: (profileId: string, name: string, note: string, modIds: string[]) => call<void>("mod_profile_edit", { profileId, name, note, modIds }),
  profileDelete: (profileId: string) => call<void>("mod_profile_delete", { profileId }),
  profilePlan: (installationId: number, profileId: string) => call<ProfilePlan>("mod_profile_plan", { installationId, profileId }),
  profileTxns: (installationId: number) => call<ProfileTxn[]>("profile_txn_list", { installationId }),
  gameRunning: (installationId: number) => call<[boolean, string | null]>("game_running_check", { installationId }),
  profileApply: (installationId: number, planId: string) => call<ProfileApplied>("mod_profile_apply", { installationId, planId, confirmed: true }),
  inspect: (source: string) => call<PackageReport>("pkg_inspect", { source }),
  importPackage: (installationId: number, source: string) => call<{ record: ModRecord; report: PackageReport }>("pkg_import", { installationId, source }),
  details: (modId: string, installationId: number) => call<ModDetails>("mod_details", { modId, installationId }),
  preflight: (modId: string, installationId: number) => call<Preflight>("smart_preflight", { modId, installationId }),
  install: (planId: string) => call<InstallResult>("smart_install", { planId, confirmed: true }),
  uninstallPlan: (modId: string) => call<{ plan: UninstallPlan; neededBy: string[] }>("smart_uninstall_plan", { modId }),
  uninstall: (planId: string) => call<RevertReport>("smart_uninstall_execute", { planId, confirmed: true }),
  conflicts: (installationId: number) => call<Conflict[]>("conflicts_scan", { installationId }),
  updates: (installationId: number) => call<UpdateOffer[]>("updates_find", { installationId }),
  versions: (modId: string) => call<ModRecord[]>("mod_versions", { modId }),
  updatePreview: (fromId: string, toId: string) => call<UpdatePreview>("update_preview", { fromId, toId }),
  updateApply: (installationId: number, fromId: string, toId: string, kind: "update" | "restore_previous") =>
    call<SwapResult>("update_apply", { installationId, fromId, toId, kind, confirmed: true }),
  updateLog: () => call<ModUpdateLog[]>("updates_log"),
  repairScan: (installationId: number) => call<RepairReport>("repair_scan", { installationId }),
  repairPlan: (modId: string) => call<RepairPreview>("repair_plan", { modId }),
  repairExecute: (planId: string) => call<string>("repair_execute", { planId, confirmed: true }),
  repairRecover: (installationId: number) => call<string[]>("repair_recover", { installationId, confirmed: true }),
  repairRevalidate: (installationId: number) => call<string[]>("repair_revalidate", { installationId }),
  repairLog: () => call<RepairLog[]>("repair_log"),
};

// ----- Games Library V2 and game dashboard (Phase 4 addendum) -----
export interface CardInstall extends Installation { installedMods: number; folderExists: boolean; valid: boolean; problems: string[] }
export interface CardGame { id: string; name: string; description: string; installations: CardInstall[] }
export interface Discovery { gameId: string; name: string; path: string; origin: string; alreadyAdded: boolean; checks: Validation }
export interface FolderIdentity { path: string; matches: [string, string][]; alreadyAdded: boolean; checks: [string, Validation][] }
export interface GameSummary {
  installation: Installation; name: string; description: string; installedMods: number; folderValid: boolean;
  verification: "markers-match" | "failed"; verificationNote: string; gameVersion: string | null; updatesAvailable: number;
  graphicsStatus: "experimental" | "read-only" | "research-required";
}
export interface SettingView {
  id: string; label: string; value: string | null; kind: "int" | "choice" | "float" | "bool" | "readonly"; min: number | null; max: number | null;
  choices: number[]; labels: string[]; editable: boolean; presence: "present" | "not-in-file"; note: string;
}
export interface SettingsChange { id: string; installationId: number; gameId: string; filePath: string; backupId: string | null; kind: "apply" | "restore"; changes: string; outcome: string; detail: string; restored: boolean; at: string }
export interface GraphicsView { supported: boolean; status: string; summary: string; file: string | null; searched: string[]; settings: SettingView[]; error: string | null; restorable: SettingsChange[] }
export interface GraphicsPlan { planId: string; file: string; changes: { id: string; label: string; from: string; to: string }[] }
export interface LaunchConfig { exe: string; args: string[]; blockOnFailed: boolean; exes: { name: string; exists: boolean }[]; options: { arg: string; label: string; note: string }[]; saved: boolean }
export type CheckStatus = "passed" | "warning" | "failed" | "unknown" | "not-checked";
export interface PrelaunchItem { id: string; label: string; status: CheckStatus; detail: string; action: { label: string; section: string } | null }
export interface PrelaunchReport { items: PrelaunchItem[]; failed: number; warnings: number; canContinue: boolean; blockReason: string | null }
export interface LaunchLog { id: string; installationId: number; gameId: string; exe: string; args: string[]; outcome: "started" | "failed"; pid: number | null; detail: string; at: string }

export const manage = {
  coverSet: (gameId: string, path: string) => call<null>("cover_set", { gameId, path }),
  coverClear: (gameId: string) => call<null>("cover_clear", { gameId }),
  overview: () => call<CardGame[]>("games_overview"),
  scanPreview: () => call<Discovery[]>("scan_preview"),
  scanAdd: (items: { gameId: string; path: string; origin: string }[]) => call<number>("scan_add", { items }),
  identify: (path: string) => call<FolderIdentity>("identify_folder", { path }),
  addGame: (gameId: string, path: string) => call<Installation>("add_game", { gameId, path }),
  locate: (installationId: number, path: string) => call<Installation>("locate_folder", { installationId, path }),
  summary: (installationId: number) => call<GameSummary>("game_summary", { installationId }),
  graphics: (installationId: number) => call<GraphicsView>("graphics_read", { installationId }),
  graphicsPlan: (installationId: number, changes: [string, string][]) => call<GraphicsPlan>("graphics_plan", { installationId, changes }),
  graphicsApply: (planId: string) => call<string>("graphics_apply", { planId, confirmed: true }),
  graphicsHistory: (installationId: number) => call<SettingsChange[]>("graphics_history", { installationId }),
  graphicsRestore: (installationId: number, changeId: string) => call<string>("graphics_restore", { installationId, changeId, confirmed: true }),
  launchConfig: (installationId: number) => call<LaunchConfig>("launch_config", { installationId }),
  launchSave: (installationId: number, exe: string, args: string[], blockOnFailed: boolean) => call<void>("launch_save", { installationId, exe, args, blockOnFailed }),
  prelaunch: (installationId: number, pendingSettings: boolean) => call<PrelaunchReport>("prelaunch_run", { installationId, pendingSettings }),
  launch: (installationId: number, pendingSettings: boolean, acknowledged: boolean) => call<{ pid: number; message: string }>("game_launch", { installationId, pendingSettings, acknowledged }),
  launchHistory: (installationId: number) => call<LaunchLog[]>("launch_history", { installationId }),
};

// ----- Save Studio (Phase 3) -----
export type DataStatus = "readable" | "editable" | "read-only" | "protected" | "unsupported";
export type SaveSupportLevel = "experimental" | "read-only" | "not-supported";
export type Identified = "matches" | "unverified" | "no_match";
export interface SaveRecord {
  id: string; platform: "pc"; gameId: string; adapterId: string; name: string; path: string;
  origin: "scan" | "import"; importedFrom: string | null; size: number; blake3: string; modified: number | null;
  identified: Identified; note: string; missing: boolean; firstSeenAt: string; lastSeenAt: string;
}
export interface SaveSection { group: "file" | "header" | "payload"; label: string; status: DataStatus; value: string | null; note: string | null }
export interface SaveInspection {
  adapterId: string; gameId: string; gameName: string; platform: "pc"; identified: Identified; reason: string; sections: SaveSection[];
}
export interface SaveFeature { label: string; support: SaveSupportLevel; note: string }
export interface GameSupport { gameId: string; name: string; platform: "pc"; features: SaveFeature[] }
export interface SaveStats {
  total: number; pc: number; missing: number; withBackup: number; backups: number;
  latestBackupAt: string | null; imports: number; exports: number;
}
export interface SaveEvent { id: number; saveId: string | null; kind: string; detail: string; at: string }
export interface SavesOverview {
  stats: SaveStats; games: GameSupport[]; recentImports: SaveEvent[]; recentExports: SaveEvent[]; recentActivity: SaveEvent[];
}
export interface ScanReport {
  folders: { gameId: string; gameName: string; path: string; exists: boolean; found: number }[];
  newSaves: number; updated: number; nowMissing: number;
}
export interface SaveComparison {
  adapterId: string; gameName: string; identical: boolean; sizeA: number; sizeB: number; hashA: string; hashB: string;
  header: { label: string; a: string | null; b: string | null; changed: boolean }[];
  payload: { offset: number; comparedBytes: number; differingBytes: number; firstDifference: number | null; lengthA: number; lengthB: number; note: string };
  unreadable: string[];
}
export interface SavePaths { importsRoot: string; backupRoot: string }

export interface SaveLocation { gameId: string; name: string; path: string; exists: boolean; count: number; custom: boolean }
export interface HexRow { offset: number; hex: string; ascii: string }
export interface HexView { offset: number; fileSize: number; rows: HexRow[] }
export interface SaveCapability { id: string; label: string; support: SaveSupportLevel; note: string }
export interface GameCapabilities { gameId: string; name: string; edition: string; capabilities: SaveCapability[] }
export interface SaveBackupEntry { saveId: string; backup: BackupRecord }

export const saves = {
  pcCapabilities: () => call<GameCapabilities[]>("saves_pc_capabilities"),
  scanGame: (gameId: string) => call<ScanReport>("saves_scan_game", { gameId }),
  locations: () => call<SaveLocation[]>("saves_locations"),
  hex: (id: string, offset: number, length: number) => call<HexView>("saves_hex", { id, offset, length }),
  duplicate: (id: string) => call<SaveRecord>("saves_duplicate", { id }),
  backupIndex: () => call<SaveBackupEntry[]>("saves_backup_index"),
  compareBackup: (saveId: string, backupId: string) => call<SaveComparison>("saves_compare_backup", { saveId, backupId }),
  overview: () => call<SavesOverview>("saves_overview"),
  paths: () => call<SavePaths>("saves_paths"),
  history: () => call<SaveEvent[]>("saves_history"),
  touch: (id: string) => call<void>("saves_touch", { id }),
  keyStatus: () => call<{ present: boolean; folder: string }>("saves_key_status"),
  keyImport: (path: string) => call<DecodeReport>("saves_key_import", { path }),
  keyRemove: () => call<void>("saves_key_remove"),
  decode: (id: string) => call<DecodeReport>("saves_decode", { id }),
  recentlyOpened: (limit = 8) => call<{ save: SaveRecord; openedAt: string }[]>("saves_recently_opened", { limit }),
  report: (destDir: string) => call<string>("saves_report", { destDir }),
  scan: (extra?: { gameId: string; path: string }) => call<ScanReport>("saves_scan", { extra: extra ?? null }),
  list: () => call<SaveRecord[]>("saves_list"),
  inspect: (id: string) => call<{ record: SaveRecord; inspection: SaveInspection }>("saves_inspect", { id }),
  import: (path: string, gameId: string) => call<SaveRecord>("saves_import", { path, gameId }),
  export: (id: string, destDir: string) => call<{ dest: string; size: number; blake3: string; exportedAt: string }>("saves_export", { id, destDir }),
  compare: (a: string, b: string) => call<SaveComparison>("saves_compare", { a, b }),
  remove: (id: string) => call<void>("saves_remove", { id, confirmed: true }),
  backupPlan: (id: string) => call<BackupPlan>("saves_backup_plan", { id }),
  backupExecute: (planId: string, saveId: string) => call<BackupResult>("saves_backup_execute", { planId, saveId }),
  backups: (id: string) => call<BackupRecord[]>("saves_backups", { id }),
  restoreExecute: (planId: string, saveId: string) => call<RestoreResult>("saves_restore_execute", { planId, saveId, confirmed: true }),
};


export type RuntimeAction = "install" | "update" | "repair" | "uninstall";
export interface RuntimeInspection {
  folder: string; edition: string | null; runtime: "missing" | "current" | "olderOurs" | "modified" | "foreign";
  loader: LoaderKind; runtimeOutdated: boolean; otherProxies: string[]; existingMods: string[]; otherAsiFiles: string[]; installedVersion: string | null;
  writable: boolean; writeProblem: string | null; writeDenied: boolean; staleTempFiles: string[];
}
export interface RuntimePlan { action: RuntimeAction; steps: string[]; backups: string[]; warnings: string[]; blocked: string | null; needsAdmin: boolean; inspection: RuntimeInspection }
export interface RuntimeVerifyItem { name: string; status: "ok" | "older" | "missing" | "mismatch" | "other"; detail: string }
export interface RuntimeBundleInfo { version: string; asiSha256: string; loaderVersion: string | null; loaderSha256: string | null; nativeAccess: boolean; editions: string[]; knownBuilds: number; commit: string | null }
export interface RuntimeIdentity { version: string; sha256: string; path: string; pid: number; startedAt: number; overlayBuild: string }
export type LoadedVerdict =
  | { kind: "loadedCurrent"; version: string } | { kind: "loadedOlder"; version: string } | { kind: "loadedUnreported" } | { kind: "loadedButFileChanged"; loadedVersion: string }
  | { kind: "notLoaded" } | { kind: "notInstalled" } | { kind: "lastSession"; version: string; current: boolean } | { kind: "neverLoaded" };
export type LoaderAction = "none" | "install" | "update" | "migrate";
export interface RuntimeAutoPlan { runtimeAction: RuntimeAction | null; loaderAction: LoaderAction; needsMigrationApproval: boolean; confirmWord: string; label: string; upToDate: boolean; steps: string[]; warnings: string[]; blocked: string | null; needsAdmin: boolean; inspection: RuntimeInspection }
export interface RuntimeStatus {
  gameFolder: string | null; gameRunning: string | null; elevated: boolean; asiLoaderPresent: boolean; runtimeInstalled: boolean;
  installedHash: string | null; appRuntimeVersion: string;
  connection: "gameNotRunning" | "noRuntime" | "connected" | "error"; connectionDetail: string;
  status: null | { type: "status"; info: { game: string; edition: string; online: boolean; battleyeActive: boolean; buildHash: string; synthetic: boolean; storyVerified: boolean; nativesAvailable: boolean };
    verdict: { kind: "supported" | "unknownBuild" | "blocked"; reason?: string }; safeMode: boolean };
  diagnostics: string[]; logTail: string[]; logPath: string;
  bundle: RuntimeBundleInfo | null; bundleError: string | null; inspection: RuntimeInspection | null; updateAvailable: boolean;
  loaded: LoadedVerdict | null; loadedText: string; loadedNeedsAttention: boolean; loadedIdentity: RuntimeIdentity | null; lastSession: RuntimeIdentity | null;
  loader: LoaderStatusInfo | null; autoLabel: string; autoUpToDate: boolean;
}
export type LoaderKind = "missing" | "modforge" | "modforgeOlder" | "foreign";
export interface LoaderSwitchRecord { from: LoaderKind; to: LoaderKind; backup: string | null; backupSha256: string | null; installedSha256: string; at: number }
export interface LoaderStatusInfo { current: LoaderKind; currentSha256: string | null; bundledVersion: string | null; bundledSha256: string | null; lastSwitch: LoaderSwitchRecord | null; ownOutdated: boolean }
export interface LoaderInfo {
  status: LoaderStatusInfo | null;
  folder: string | null; gameRunning: boolean; safeFlag: string | null; lastRun: LoaderLastRun | null; logTail: string[]; loaderDir: string; bundleError: string | null;
}
export interface LoaderLastRun { schema: number; loaderVersion: string; mode: string; modeReason: string; battleye: boolean; forwarded: boolean; forwardError: string; plugins: { folder: string; file: string; outcome: string; detail: string; sha256: string; size: number; millis: number }[] }
export interface LiveRecovery { reason: string; detail: string; at: number; runtimeVersion?: string; overlayBuild?: string; input?: string }
export interface LiveDisplay { mode: "fullscreen" | "windowed" | "borderless" | "unknown"; raw?: number; advice: string; pauseOnFocusLoss?: boolean | null }
export interface LiveStatusFile {
  schema: number; pid: number; runtimeVersion?: string; overlayBuild?: string; overlay: "ok" | "disabled" | "failed" | "recovered-off"; gameWindow: boolean; open: boolean; layout: string; input: string; controller: boolean;
  renders: number; avgRenderMs: number; maxRenderMs: number; loopOverruns: number; error: string; updatedAt: number;
  recovery?: LiveRecovery | null; displayMode?: LiveDisplay | null; gameWindowInfo?: Record<string, unknown> | null; lastOpen?: Record<string, unknown> | null;
}
export interface LiveStatus { status: LiveStatusFile | null; prefsFile: boolean; folder: string; recovery: LiveRecovery | null; display: LiveDisplay }
export const liveGame = {
  changes: (lastSeenAt: number) => call<{ json: string; at: number } | null>("live_game_changes", { lastSeenAt }),
  status: () => call<LiveStatus>("live_status"),
  clearRecovery: () => call<void>("live_clear_recovery"),
};
export const loader = {
  status: () => call<LoaderInfo>("loader_status"),
  restore: () => call<string>("loader_restore"),
  setSafeMode: (mode: string | null) => call<void>("loader_set_safe_mode", { mode }),
  resetCrashHistory: () => call<number>("loader_reset_crash_history"),
};
export const runtime = {
  status: () => call<RuntimeStatus>("runtime_status"),
  plan: (action: RuntimeAction) => call<RuntimePlan>("runtime_plan", { action }),
  apply: (action: RuntimeAction) => call<string>("runtime_apply", { action, approved: true }),
  verify: () => call<RuntimeVerifyItem[]>("runtime_verify"),
  openLogs: () => call<void>("runtime_open_logs"),
  autoPlan: () => call<RuntimeAutoPlan>("runtime_auto_plan"),
  autoApply: (typed: string) => call<string>("runtime_auto_apply", { approved: true, typed }),
  exportDiagnostics: () => call<string>("runtime_export_diagnostics"),
  safeMode: (on: boolean) => call<void>("runtime_safe_mode", { on }),
};

export const api = {
  appInfo: () => call<AppInfo>("app_info"),
  getSettings: () => call<Settings>("get_settings"),
  setSetting: (key: string, value: string) => call<Settings>("set_setting", { key, value }),
  setSettings: (items: [string, string][]) => call<Settings>("set_settings_many", { items }),
  bannerLoad: (path: string) => call<string>("banner_load", { path }),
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
export async function pickImage(): Promise<string | null> {
  const r = await open({ directory: false, multiple: false, filters: [{ name: "Image", extensions: ["png", "jpg", "jpeg", "webp"] }] });
  return typeof r === "string" ? r : null;
}
export async function pickFile(): Promise<string | null> {
  const r = await open({ directory: false, multiple: false });
  return typeof r === "string" ? r : null;
}

/** Files dropped on the window (desktop app only). Returns an unsubscribe function; in a plain browser it quietly does nothing. */
export async function onFilesDropped(fn: (paths: string[]) => void, setOver?: (over: boolean) => void): Promise<() => void> {
  try {
    const { getCurrentWebview } = await import("@tauri-apps/api/webview");
    return await getCurrentWebview().onDragDropEvent((e) => {
      const p = e.payload;
      if (p.type === "enter" || p.type === "over") setOver?.(true);
      else if (p.type === "leave") setOver?.(false);
      else if (p.type === "drop") { setOver?.(false); fn(p.paths); }
    });
  } catch { return () => undefined; }
}

export type ArtKind = "cover" | "banner" | "hero" | "logo" | "icon";
export type ArtMap = Record<string, Partial<Record<ArtKind, string>>>;
export interface ArtStatus { hasKey: boolean; cacheBytes: number; entries: number; busy: boolean }
export interface ArtAlt { url: string; thumb: string; width: number; height: number; style: string }
export const artwork = {
  all: () => call<ArtMap>("artwork_all"),
  status: () => call<ArtStatus>("artwork_status"),
  refresh: (gameId: string | null, force: boolean) => call<null>("artwork_refresh", { gameId, force }),
  alternatives: (gameId: string, kind: ArtKind) => call<ArtAlt[]>("artwork_alternatives", { gameId, kind }),
  choose: (gameId: string, kind: ArtKind, url: string) => call<null>("artwork_choose", { gameId, kind, url }),
  restore: (gameId: string) => call<null>("artwork_restore", { gameId }),
  clearCache: () => call<null>("artwork_clear_cache"),
  setKey: (key: string) => call<null>("artwork_set_key", { key }),
  onUpdated: (fn: () => void) => listen<string>("artwork-updated", () => fn()),
};

/** Result of a read-only decode (experimental). Contains block ids, sizes and check results only, never values or the key. */
export interface DecodeReport {
  title: string; titleHashOk: boolean; bodyBytes: number; structureOk: boolean;
  blocks: { id: string; size: number }[];
  chks: { present: boolean; storedLength: number | null; actualLength: number; lengthOk: boolean | null; storedChecksum: number | null; computedChecksum: number | null; checksumOk: boolean | null } | null;
  reserialiseIdentical: boolean | null; reencryptIdentical: boolean | null; verdict: string;
}

// ----- ModForge's own updates -----
export interface AppRelease { version: string; notes: string | null; published: string | null; url: string }
export interface AppUpdate { id: number; fromVersion: string; toVersion: string; channel: string; state: "downloading" | "installing" | "installed" | "failed"; detail: string; startedAt: string; finishedAt: string | null }
export interface UpdateStatus { version: string; channel: "stable" | "development"; supported: boolean; rehearsal: boolean; lastCheck: string | null; history: AppUpdate[] }
export interface UpdateCheck { state: "available" | "current" | "unpublished"; release: AppRelease | null; checkedAt: string }
export interface UpdateProgress { phase: "downloading" | "verifying" | "installing"; done: number; total: number | null }
export const updates = {
  status: () => call<UpdateStatus>("update_status"),
  check: () => call<UpdateCheck>("update_check"),
  install: () => call<void>("update_install"),
  restart: () => call<void>("update_restart"),
  onProgress: (fn: (p: UpdateProgress) => void) => listen<UpdateProgress>("update-progress", (e) => fn(e.payload)),
};

// ----- game integrations -----
export type SupportLevel = "supported" | "experimental" | "read-only" | "unavailable";
export interface Integration { id: string; name: string; stores: string[]; verifiedBuilds: string[]; features: Record<string, { level: SupportLevel; note: string }> }
export const platform = {
  integrations: () => call<Integration[]>("integrations_list"),
  openLink: (kind: "repository" | "issues" | "releases") => call<void>("open_link", { kind }),
};
