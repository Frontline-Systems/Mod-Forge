use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Installation {
    pub id: i64,
    pub game_id: String,
    pub path: String,
    pub source: String,
    pub origin: String,
    pub validated: bool,
    pub detected_at: String,
    pub last_seen_at: String,
}

pub struct NewInstallation<'a> {
    pub game_id: &'a str,
    pub path: &'a str,
    pub source: &'a str,
    pub origin: &'a str,
    pub validated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: i64,
    pub name: String,
    pub game_id: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BackupRecord {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub dest_path: String,
    pub sources: Vec<String>,
    pub file_count: i64,
    pub total_bytes: i64,
    pub verified: bool,
    pub created_at: String,
    pub last_verified_at: Option<String>,
}

pub struct NewRestore<'a> {
    pub backup_id: &'a str,
    pub target_mode: &'a str,
    pub target_root: Option<&'a str>,
    pub files_restored: i64,
    pub safety_backup_id: Option<&'a str>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub id: i64,
    pub ts: String,
    pub level: String,
    pub category: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppliedMigration {
    pub version: i64,
    pub name: String,
    pub applied_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub installations: i64,
    pub games_with_installation: i64,
    pub backups: i64,
    pub last_backup_at: Option<String>,
    pub last_backup_verified: Option<bool>,
    pub profiles: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Operation {
    pub id: String,
    pub kind: String,
    pub game_id: String,
    pub status: String,
    pub summary: String,
    pub files_affected: i64,
    pub backup_id: Option<String>,
    pub recovery: String,
    pub started_at: String,
    pub finished_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModRecord {
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    pub game_id: String,
    pub library_path: String,
    pub file_count: i64,
    pub total_bytes: i64,
    pub imported_at: String,
    pub installed: bool,
    pub install_root: Option<String>,
    pub installed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ManagedFile {
    pub id: i64,
    pub owner_kind: String,
    pub owner_id: String,
    pub operation_id: String,
    pub game_id: String,
    pub path: String,
    pub rel: String,
    pub size: i64,
    pub blake3: String,
    pub state: String,
    pub replaced_backup_id: Option<String>,
    pub created_at: String,
}

pub struct NewManaged<'a> {
    pub owner_kind: &'a str,
    pub owner_id: &'a str,
    pub operation_id: &'a str,
    pub game_id: &'a str,
    pub path: &'a str,
    pub rel: &'a str,
    pub size: i64,
    pub blake3: &'a str,
    pub replaced_backup_id: Option<&'a str>,
}

// ----- Phase 3: Save Studio -----

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SaveRecord {
    pub id: String,
    pub platform: String,
    pub game_id: String,
    pub adapter_id: String,
    pub name: String,
    pub path: String,
    pub origin: String,
    pub imported_from: Option<String>,
    pub size: i64,
    pub blake3: String,
    pub modified: Option<i64>,
    pub identified: String,
    pub note: String,
    pub missing: bool,
    pub first_seen_at: String,
    pub last_seen_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SaveEvent {
    pub id: i64,
    pub save_id: Option<String>,
    pub kind: String,
    pub detail: String,
    pub at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SaveStats {
    pub total: i64,
    pub pc: i64,
    pub missing: i64,
    pub with_backup: i64,
    pub backups: i64,
    pub latest_backup_at: Option<String>,
    pub imports: i64,
    pub exports: i64,
}

// ----- Phase 4: Smart Mod Installer -----

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModPackage {
    pub mod_id: String,
    pub source_kind: String,
    pub source_path: String,
    pub package_blake3: String,
    pub author: String,
    pub description: String,
    pub instructions: String,
    pub source_url: String,
    pub editions: Vec<String>,
    pub manifest_declared: bool,
    pub warnings: Vec<String>,
    pub layout_note: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModDependency {
    pub dep_name: String,
    pub min_version: Option<String>,
    pub optional: bool,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModUpdateRecord {
    pub id: String,
    pub game_id: String,
    pub name: String,
    pub from_mod_id: String,
    pub to_mod_id: String,
    pub from_version: Option<String>,
    pub to_version: Option<String>,
    pub kind: String,
    pub state: String,
    pub detail: String,
    pub at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RepairLogRecord {
    pub id: String,
    pub kind: String,
    pub mod_id: Option<String>,
    pub operation_id: Option<String>,
    pub outcome: String,
    pub detail: String,
    pub at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LaunchSettings {
    pub installation_id: i64,
    pub exe: String,
    pub args: Vec<String>,
    pub block_on_failed: bool,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LaunchLogRecord {
    pub id: String,
    pub installation_id: i64,
    pub game_id: String,
    pub exe: String,
    pub args: Vec<String>,
    pub outcome: String,
    pub pid: Option<i64>,
    pub detail: String,
    pub at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SettingsChange {
    pub id: String,
    pub installation_id: i64,
    pub game_id: String,
    pub file_path: String,
    pub backup_id: Option<String>,
    pub kind: String,
    /// JSON: [{id,label,from,to}]
    pub changes: String,
    pub outcome: String,
    pub detail: String,
    pub restored: bool,
    pub at: String,
}

/// A save plus when the user last opened it in Save Studio.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedSave {
    pub save: SaveRecord,
    pub opened_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModProfileItem {
    pub mod_id: String,
    pub mod_name: String,
    pub mod_version: Option<String>,
    pub ord: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModProfile {
    pub id: String,
    pub game_id: String,
    pub name: String,
    pub note: String,
    /// True for the snapshot ModForge takes automatically before switching profiles.
    pub automatic: bool,
    pub created_at: String,
    pub last_applied_at: Option<String>,
    pub items: Vec<ModProfileItem>,
}

/// One profile-switch attempt (see migration 0009). `steps` is a JSON array kept for the history view.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileTxn {
    pub id: String,
    pub game_id: String,
    pub profile_id: String,
    pub profile_name: String,
    pub previous_profile_id: Option<String>,
    pub previous_mods: Vec<String>,
    pub target_mods: Vec<String>,
    /// "running", "committed", "rolled_back" or "rollback_incomplete".
    pub state: String,
    pub steps: String,
    pub detail: String,
    pub started_at: String,
    pub finished_at: Option<String>,
}
