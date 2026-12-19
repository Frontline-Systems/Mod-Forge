//! The operation journal and the shared "write a file safely" and "undo what
//! ModForge did" routines. Every write into a game folder goes through here.
//!
//! Order of events for each file:
//!   1. a `pending` row is recorded (so a crash is always recoverable),
//!   2. the file is copied next to its target as `<name>.modforge-part` and hashed,
//!   3. the hash is stored on the row,
//!   4. the part file is renamed into place,
//!   5. the row becomes `done`.
use crate::explorer::norm_key;
use mf_backup::util::{copy_hashed, hash_file, safe_join};
use mf_backup::{BackupResult, Manifest, DATA_DIR};
use mf_core::{ids, Error, IoContext, Result};
use mf_db::{BackupRecord, Db, ManagedFile};
use serde::Serialize;
use std::path::{Path, PathBuf};

pub fn tmp_path(dest: &Path) -> PathBuf {
    let mut n = dest.file_name().map(|s| s.to_os_string()).unwrap_or_default();
    n.push(".modforge-part");
    dest.with_file_name(n)
}

pub fn begin(db: &Db, kind: &str, game_id: &str, summary: &str) -> Result<String> {
    let id = ids::new_id();
    db.begin_operation(&id, kind, game_id, summary, None)?;
    tracing::info!(op = %id, kind, game = game_id, "operation started: {summary}");
    Ok(id)
}

pub fn backup_record(r: &BackupResult) -> BackupRecord {
    BackupRecord {
        id: r.id.clone(),
        label: r.label.clone(),
        kind: r.kind.clone(),
        dest_path: r.dest_dir.to_string_lossy().into_owned(),
        sources: r.sources.clone(),
        file_count: r.file_count as i64,
        total_bytes: r.total_bytes as i64,
        verified: r.verified,
        created_at: r.created_at.clone(),
        last_verified_at: Some(r.created_at.clone()),
    }
}

/// Copy `src` next to `dest` as a part file and return its hash and size.
pub fn stage(src: &Path, dest: &Path) -> Result<(String, u64)> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).ctx(|| format!("Could not create {}", parent.display()))?;
    }
    let tmp = tmp_path(dest);
    let _ = std::fs::remove_file(&tmp); // a leftover part file is always ModForge's own
    let (hash, size, _) = copy_hashed(src, &tmp)?;
    Ok((hash, size))
}

/// Move a staged part file into place.
pub fn commit(dest: &Path) -> Result<()> {
    std::fs::rename(tmp_path(dest), dest).ctx(|| format!("Could not place {}", dest.display()))
}

#[derive(Debug, Clone, Default, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RevertReport {
    pub removed: u64,
    pub restored: u64,
    pub missing: u64,
    /// Changed since ModForge wrote them, so they were left exactly as they are.
    pub left_alone: Vec<String>,
    pub failed: Vec<String>,
}

impl RevertReport {
    pub fn summary(&self) -> String {
        let mut s = format!("{} removed, {} original{} restored", self.removed, self.restored, if self.restored == 1 { "" } else { "s" });
        if self.missing > 0 {
            s += &format!(", {} already gone", self.missing);
        }
        if !self.left_alone.is_empty() {
            s += &format!(", {} changed since install and left alone", self.left_alone.len());
        }
        if !self.failed.is_empty() {
            s += &format!(", {} could not be reverted", self.failed.len());
        }
        s
    }
}

pub fn restore_original(db: &Db, f: &ManagedFile) -> Result<()> {
    let bid = f.replaced_backup_id.as_deref().ok_or_else(|| Error::Other("no backup recorded".into()))?;
    let rec = db.get_backup(bid)?;
    let dir = PathBuf::from(&rec.dest_path);
    let manifest = Manifest::read(&dir)?;
    let key = norm_key(&f.path);
    let entry = manifest
        .entries
        .iter()
        .find(|e| norm_key(&e.original) == key)
        .ok_or_else(|| Error::NotFound("The safety backup does not contain this file".into()))?;
    let src = safe_join(&dir.join(DATA_DIR), &entry.rel)?;
    let dest = Path::new(&f.path);
    let (h, _) = stage(&src, dest)?;
    if h != entry.blake3 {
        let _ = std::fs::remove_file(tmp_path(dest));
        return Err(Error::Verification("The safety backup copy is damaged".into()));
    }
    commit(dest)
}

/// Undo ModForge's writes for these records, newest first. A file is only
/// touched while it still matches the checksum ModForge recorded.
pub fn revert_files(db: &Db, files: &[ManagedFile]) -> Result<RevertReport> {
    let mut rep = RevertReport::default();
    for f in files.iter().rev() {
        let dest = Path::new(&f.path);
        let _ = std::fs::remove_file(tmp_path(dest)); // ModForge's own part file
        let step = (|| -> Result<()> {
            match std::fs::symlink_metadata(dest) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    rep.missing += 1;
                    Ok(())
                }
                Err(e) => Err(Error::Io { context: format!("Could not inspect {}", dest.display()), source: e }),
                Ok(m) if !m.is_file() => {
                    rep.left_alone.push(f.path.clone());
                    Ok(())
                }
                Ok(_) => {
                    if f.blake3.is_empty() {
                        // Never staged: nothing of ours is at this path.
                    } else if hash_file(dest)?.0 != f.blake3 {
                        // A pending file that never reached its target still holds the original.
                        if f.state != "pending" {
                            rep.left_alone.push(f.path.clone());
                        }
                    } else if f.replaced_backup_id.is_some() {
                        restore_original(db, f)?;
                        rep.restored += 1;
                    } else {
                        std::fs::remove_file(dest).ctx(|| format!("Could not remove {}", dest.display()))?;
                        rep.removed += 1;
                    }
                    Ok(())
                }
            }
        })();
        match step {
            Ok(()) => db.set_managed_state(f.id, "removed")?,
            Err(e) => rep.failed.push(format!("{}: {e}", f.path)),
        }
    }
    Ok(rep)
}

/// Roll back everything one operation wrote. Used after a failure, and by the
/// user for operations that were interrupted.
pub fn rollback_operation(db: &Db, op_id: &str) -> Result<RevertReport> {
    let op = db.get_operation(op_id)?;
    if op.status == "running" || op.status == "rolled_back" {
        return Err(Error::Blocked(format!("That operation is {} and cannot be rolled back", op.status.replace('_', " "))));
    }
    let files = db.managed_for_operation(op_id)?;
    let rep = revert_files(db, &files)?;
    for owner in files.iter().filter(|f| f.owner_kind == "mod").map(|f| f.owner_id.clone()).collect::<std::collections::BTreeSet<_>>() {
        if rep.failed.is_empty() {
            let _ = db.set_mod_installed(&owner, false, None);
        }
    }
    let (status, recovery) = if rep.failed.is_empty() {
        ("rolled_back", format!("rolled back: {}", rep.summary()))
    } else {
        ("failed", format!("rollback incomplete: {}", rep.summary()))
    };
    db.finish_operation(op_id, status, op.files_affected, &recovery)?;
    tracing::info!(op = op_id, "{recovery}");
    Ok(rep)
}

/// Used by writers when an operation fails part-way: undo it, then record the outcome.
pub fn fail_and_revert(db: &Db, op_id: &str, error: &Error) -> String {
    db.finish_operation(op_id, "failed", 0, "rolling back").ok();
    let recovery = match rollback_operation(db, op_id) {
        Ok(r) if r.failed.is_empty() => format!("rolled back automatically ({})", r.summary()),
        Ok(r) => format!("rollback incomplete ({}). Use Recover in the history.", r.summary()),
        Err(e) => format!("rollback failed: {e}. Use Recover in the history."),
    };
    // rollback_operation sets rolled_back; keep the operation recorded as failed with the cause.
    db.finish_operation(op_id, "failed", 0, &recovery).ok();
    tracing::error!(op = op_id, error = %error, "{recovery}");
    recovery
}
