use crate::backup::{execute, plan_backup, BackupResult};
use crate::manifest::{Entry, Manifest};
use crate::util::{copy_hashed, hash_file, resolve_future, safe_join};
use crate::{verify_dir, Kind, Progress, DATA_DIR};
use mf_core::{ids, safety, Error, IoContext, Result};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RestoreAction {
    /// The target does not exist and will be created.
    Create,
    /// The target exists and differs; it will be replaced after a safety backup.
    Overwrite,
    /// The target already matches the backup; nothing to do.
    Identical,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreItem {
    pub rel: String,
    pub target: PathBuf,
    pub size: u64,
    pub action: RestoreAction,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestorePlan {
    pub id: String,
    pub backup_id: String,
    pub label: String,
    pub backup_dir: PathBuf,
    /// Set when restoring to a different folder instead of the original locations.
    pub target_root: Option<PathBuf>,
    pub items: Vec<RestoreItem>,
    pub create_count: u64,
    pub overwrite_count: u64,
    pub identical_count: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResult {
    pub restored: u64,
    pub skipped_identical: u64,
    pub bytes: u64,
    /// Present when existing files were replaced; they can be restored from here.
    pub safety_backup: Option<BackupResult>,
}

fn classify(entry: &Entry, target: &Path) -> Result<RestoreAction> {
    match std::fs::symlink_metadata(target) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(RestoreAction::Create),
        Err(e) => Err(Error::Io { context: format!("Could not inspect {}", target.display()), source: e }),
        Ok(m) if m.file_type().is_symlink() => {
            Err(Error::Blocked(format!("{} is a link; ModForge will not write through links", target.display())))
        }
        Ok(m) if m.is_dir() => Err(Error::Blocked(format!("{} is a folder, so the file cannot be restored there", target.display()))),
        Ok(m) => {
            if m.len() == entry.size && hash_file(target)?.0 == entry.blake3 {
                Ok(RestoreAction::Identical)
            } else {
                Ok(RestoreAction::Overwrite)
            }
        }
    }
}

fn target_for(entry: &Entry, backup_dir: &Path, root: Option<&Path>) -> Result<PathBuf> {
    let target = match root {
        Some(root) => safe_join(root, &entry.rel)?,
        None => {
            let t = PathBuf::from(&entry.original);
            safety::require_clean_absolute(&t, "A restore target")?;
            t
        }
    };
    if let Some(why) = safety::protected_write_reason(&target) {
        return Err(Error::Blocked(format!("{} cannot be restored because {why}", target.display())));
    }
    if resolve_future(&target).starts_with(resolve_future(backup_dir)) {
        return Err(Error::Blocked("A restore target is inside the backup itself".into()));
    }
    Ok(target)
}

/// Describe what restoring would do. Reads only.
pub fn plan_restore(backup_dir: &Path, target_root: Option<&Path>) -> Result<RestorePlan> {
    let manifest = Manifest::read(backup_dir)?;
    if let Some(r) = target_root {
        safety::require_clean_absolute(r, "The restore folder")?;
        if r.exists() && !r.is_dir() {
            return Err(Error::Invalid("The restore folder is a file, not a folder".into()));
        }
    }
    let mut items = Vec::with_capacity(manifest.entries.len());
    let (mut create, mut over, mut same, mut bytes) = (0, 0, 0, 0u64);
    for e in &manifest.entries {
        if !safe_join(&backup_dir.join(DATA_DIR), &e.rel)?.is_file() {
            return Err(Error::Blocked(format!("The backup is incomplete: {} is missing", e.rel)));
        }
        let target = target_for(e, backup_dir, target_root)?;
        let action = classify(e, &target)?;
        match action {
            RestoreAction::Create => create += 1,
            RestoreAction::Overwrite => over += 1,
            RestoreAction::Identical => same += 1,
        }
        if action != RestoreAction::Identical {
            bytes += e.size;
        }
        items.push(RestoreItem { rel: e.rel.clone(), target, size: e.size, action });
    }
    Ok(RestorePlan {
        id: ids::new_id(),
        backup_id: manifest.id,
        label: manifest.label,
        backup_dir: backup_dir.to_path_buf(),
        target_root: target_root.map(|p| p.to_path_buf()),
        items,
        create_count: create,
        overwrite_count: over,
        identical_count: same,
        total_bytes: bytes,
    })
}

/// Carry out a previewed restore. `confirmed` must be true.
pub fn execute_restore(
    plan: &RestorePlan,
    safety_root: &Path,
    confirmed: bool,
    progress: &mut dyn FnMut(&Progress),
) -> Result<RestoreResult> {
    if !confirmed {
        return Err(Error::Blocked("A restore needs explicit confirmation".into()));
    }
    tracing::info!(plan = %plan.id, backup = %plan.backup_id, "restore started");
    let manifest = Manifest::read(&plan.backup_dir)?;

    // 1. The backup itself must be intact.
    let report = verify_dir(&plan.backup_dir, progress)?;
    if !report.problems.is_empty() {
        return Err(Error::Verification(format!("The backup is damaged and was not restored: {}", report.problems.join("; "))));
    }

    // 2. Re-inspect the targets; they must still match what the user was shown.
    let mut todo: Vec<(&Entry, &RestoreItem, RestoreAction)> = Vec::new();
    for item in &plan.items {
        let entry = manifest
            .entries
            .iter()
            .find(|e| e.rel == item.rel)
            .ok_or_else(|| Error::Blocked("The backup changed since the preview. Preview the restore again.".into()))?;
        let now = classify(entry, &item.target)?;
        if now != item.action {
            return Err(Error::Blocked(format!(
                "{} changed since the preview. Preview the restore again.",
                item.target.display()
            )));
        }
        if now != RestoreAction::Identical {
            todo.push((entry, item, now));
        }
    }
    let skipped = (plan.items.len() - todo.len()) as u64;

    // 3. Back up whatever is about to be replaced.
    let overwritten: Vec<PathBuf> = todo.iter().filter(|t| t.2 == RestoreAction::Overwrite).map(|t| t.1.target.clone()).collect();
    let safety_backup = if overwritten.is_empty() {
        None
    } else {
        let sp = plan_backup(&overwritten, safety_root, &format!("pre-restore-{}", plan.label), Kind::Safety)?;
        let mut inner = |p: &Progress| progress(&Progress { phase: "safety", ..p.clone() });
        let r = execute(&sp, &mut inner)?;
        tracing::info!(dir = %r.dest_dir.display(), files = r.file_count, "safety backup created before restore");
        Some(r)
    };

    // 4. Copy each file next to its target, check it, then move it into place.
    let total_bytes: u64 = todo.iter().map(|t| t.0.size).sum();
    let mut p = Progress { phase: "restore", done_files: 0, total_files: todo.len() as u64, done_bytes: 0, total_bytes };
    progress(&p);
    let data = plan.backup_dir.join(DATA_DIR);
    let mut written: Vec<(&Entry, &RestoreItem)> = Vec::new();
    for (entry, item, _) in &todo {
        let step = (|| -> Result<()> {
            let src = safe_join(&data, &entry.rel)?;
            let tmp = tmp_name(&item.target);
            let _ = std::fs::remove_file(&tmp); // stale temp from an earlier crash, never a user file
            let (hash, _, _) = copy_hashed(&src, &tmp)?;
            if hash != entry.blake3 {
                let _ = std::fs::remove_file(&tmp);
                return Err(Error::Verification(format!("{} was corrupted while copying", entry.rel)));
            }
            std::fs::rename(&tmp, &item.target).ctx(|| format!("Could not place {}", item.target.display()))?;
            Ok(())
        })();
        if let Err(e) = step {
            let hint = safety_backup
                .as_ref()
                .map(|s| format!(" Your previous files are safe in {}.", s.dest_dir.display()))
                .unwrap_or_default();
            tracing::error!(error = %e, restored = written.len(), "restore stopped");
            return Err(Error::Other(format!("Restore stopped after {} of {} files: {e}.{hint}", written.len(), todo.len())));
        }
        written.push((entry, item));
        p.done_files += 1;
        p.done_bytes += entry.size;
        progress(&p);
    }

    // 5. Confirm what is on disk now.
    for (entry, item) in &written {
        let (h, _) = hash_file(&item.target)?;
        if h != entry.blake3 {
            return Err(Error::Verification(format!("{} does not match the backup after restoring", item.target.display())));
        }
    }
    tracing::info!(restored = written.len(), skipped, "restore completed and verified");
    Ok(RestoreResult { restored: written.len() as u64, skipped_identical: skipped, bytes: total_bytes, safety_backup })
}

fn tmp_name(target: &Path) -> PathBuf {
    let mut name = target.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(".modforge-restore.tmp");
    target.with_file_name(name)
}
