//! The shared backup engine.
//!
//! Backup:  plan -> copy (hashing as it reads) -> write manifest -> verify -> publish.
//! Restore: plan -> confirm -> verify backup -> safety-backup anything that would
//!          be overwritten -> copy to a temp file -> check hash -> rename into place.
//!
//! Originals are only ever read by a backup. The engine never deletes user files;
//! the only thing it removes is its own unfinished `.partial` backup folder.

mod backup;
mod manifest;
mod restore;
pub mod util;

pub use backup::{execute, plan_backup, verify_dir, BackupPlan, BackupResult, PlanItem, VerifyReport};
pub use manifest::{Entry, Manifest, ManifestSource};
pub use restore::{execute_restore, plan_restore, RestoreAction, RestoreItem, RestorePlan, RestoreResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A backup the user asked for.
    Backup,
    /// Created automatically before a restore overwrites files.
    Safety,
}

impl Kind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Kind::Backup => "backup",
            Kind::Safety => "safety",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// "copy", "verify", "restore" or "safety"
    pub phase: &'static str,
    pub done_files: u64,
    pub total_files: u64,
    pub done_bytes: u64,
    pub total_bytes: u64,
}

pub const MANIFEST_FILE: &str = "manifest.json";
pub const DATA_DIR: &str = "data";

#[cfg(test)]
mod tests;
