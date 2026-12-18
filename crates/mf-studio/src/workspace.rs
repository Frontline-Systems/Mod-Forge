//! Mod Workspace management (GTA V Legacy `mods` folder).
//!
//! The workspace is the `mods` folder ModForge prepares next to the game. ModForge records the checksum of every original file it
//! copies in. This module inspects that record against the disk, repairs single files, backs up and restores the workspace, and
//! removes or resets ModForge-managed files. It never touches files ModForge did not copy, never changes the game's own originals,
//! and never claims that the game loads the workspace: that has not been verified in-game.
use crate::journal;
use crate::modsfolder::{self, OWNER_KIND};
use crate::{space, Progress};
use mf_backup::{execute as backup_execute, plan_backup, verify_dir};
use mf_backup::{execute_restore, plan_restore};
use mf_backup::util::{hash_file, safe_join};
use mf_backup::{BackupResult, Kind};
use mf_core::{safety, Error, IoContext, Result};
use mf_db::{Db, ManagedFile};
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

fn mods_dir_of(game_dir: &Path) -> Result<PathBuf> {
    Ok(safety::canonical(game_dir)?.join("mods"))
}

/// The newest record for each path that ModForge's workspace copy still owns. A mod that replaced the file owns it instead.
fn owned(db: &Db, game_dir: &Path) -> Result<(Vec<ManagedFile>, HashSet<String>)> {
    let mods_dir = mods_dir_of(game_dir)?;
    let all = db.managed_for_owner(OWNER_KIND, &mods_dir.to_string_lossy())?;
    let mut mine = Vec::new();
    let mut by_mod = HashSet::new();
    for f in all.into_iter().filter(|f| f.state == "done") {
        match db.managed_by_path(&f.path)? {
            Some(latest) if latest.id != f.id => { by_mod.insert(f.rel.clone()); }
            _ => mine.push(f),
        }
    }
    Ok((mine, by_mod))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileState {
    pub rel: String,
    pub size: u64,
    /// "ok", "modified", "missing" or "mod-owned".
    pub state: &'static str,
    /// The original game file is still there and still matches the recorded checksum, so this file can be put back from it.
    pub repairable: bool,
    /// The original game file still matches, so removing the workspace copy loses nothing.
    pub original_matches: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub mods_dir: String,
    pub exists: bool,
    /// Which parts of a usable workspace are present: (what, present).
    pub structure: Vec<(String, bool)>,
    pub valid: bool,
    pub managed_files: u64,
    pub managed_bytes: u64,
    pub disk_bytes: u64,
    pub other_files: u64,
    pub other_bytes: u64,
    pub ok: u64,
    pub modified: u64,
    pub missing: u64,
    pub mod_owned: u64,
    pub files: Vec<FileState>,
    pub free_space: Option<u64>,
    pub installed_mods: Vec<String>,
    pub notes: Vec<String>,
}

fn installed_mods(db: &Db, game_id: &str) -> Result<Vec<String>> {
    Ok(db.list_mods()?.into_iter().filter(|m| m.game_id == game_id && m.installed).map(|m| m.name).collect())
}

/// Detect and validate the workspace, show how much space it uses, and compare every managed file with its recorded original.
pub fn inspect(db: &Db, game_id: &str, game_dir: &Path, progress: &mut dyn FnMut(&Progress)) -> Result<Report> {
    let game_dir = safety::canonical(game_dir)?;
    let mods_dir = game_dir.join("mods");
    let exists = mods_dir.is_dir();
    let structure = vec![
        ("mods folder".to_string(), exists),
        ("mods\\update\\update.rpf".to_string(), mods_dir.join("update").join("update.rpf").is_file()),
        ("mods\\x64 archives (x64a.rpf …)".to_string(), exists && std::fs::read_dir(&mods_dir).map(|d| d.flatten().any(|e| {
            let n = e.file_name().to_string_lossy().to_ascii_lowercase();
            n.starts_with("x64") && n.ends_with(".rpf")
        })).unwrap_or(false)),
    ];
    let (mine, by_mod) = owned(db, &game_dir)?;
    let total: u64 = mine.iter().map(|f| f.size.max(0) as u64).sum();
    let mut p = Progress { phase: "verify", done_files: 0, total_files: mine.len() as u64, done_bytes: 0, total_bytes: total };
    progress(&p);
    let mut files = Vec::with_capacity(mine.len());
    let (mut ok, mut modified, mut missing) = (0, 0, 0);
    let mut known: HashSet<String> = HashSet::new();
    for f in &mine {
        known.insert(f.path.to_ascii_lowercase());
        let dest = Path::new(&f.path);
        let src = safe_join(&game_dir, &f.rel).ok();
        let source_ok = src.as_ref().map(|s| s.is_file() && hash_file(s).map(|(h, _)| h == f.blake3).unwrap_or(false)).unwrap_or(false);
        let (state, detail): (&'static str, String) = match std::fs::symlink_metadata(dest) {
            Err(_) => { missing += 1; ("missing", "The file is not in the workspace.".into()) }
            Ok(m) if !m.is_file() => { modified += 1; ("modified", "A file was expected here but something else is.".into()) }
            Ok(_) => match hash_file(dest) {
                Ok((h, _)) if h == f.blake3 => { ok += 1; ("ok", String::new()) }
                Ok(_) => { modified += 1; ("modified", "Content differs from the copy ModForge made.".into()) }
                Err(e) => { modified += 1; ("modified", format!("Could not be read: {e}")) }
            },
        };
        files.push(FileState { rel: f.rel.clone(), size: f.size.max(0) as u64, state, repairable: state != "ok" && source_ok, original_matches: source_ok, detail });
        p.done_files += 1;
        p.done_bytes += f.size.max(0) as u64;
        progress(&p);
    }
    for rel in &by_mod {
        files.push(FileState { rel: rel.clone(), size: 0, state: "mod-owned", repairable: false, original_matches: false, detail: "An installed mod replaced this file. Uninstall that mod to change it.".into() });
    }
    files.sort_by(|a, b| a.rel.cmp(&b.rel));
    let (mut disk_bytes, mut other_files, mut other_bytes) = (0u64, 0u64, 0u64);
    if exists {
        for e in WalkDir::new(&mods_dir).follow_links(false).into_iter().flatten().filter(|e| e.file_type().is_file()) {
            let len = e.metadata().map(|m| m.len()).unwrap_or(0);
            disk_bytes += len;
            if !known.contains(&e.path().to_string_lossy().to_ascii_lowercase()) { other_files += 1; other_bytes += len; }
        }
    }
    let mut notes = Vec::new();
    if !exists { notes.push("There is no mods folder yet. Prepare the workspace to create it.".into()); }
    if modified + missing > 0 { notes.push(format!("{} managed file(s) differ from what ModForge copied.", modified + missing)); }
    if other_files > 0 { notes.push(format!("{other_files} other file(s) in the workspace are not managed by ModForge and are never changed by it.")); }
    notes.push("ModForge has not verified that the game loads this workspace.".into());
    let valid = structure.iter().all(|(_, p)| *p);
    Ok(Report {
        mods_dir: mods_dir.to_string_lossy().into_owned(), exists, structure, valid,
        managed_files: mine.len() as u64, managed_bytes: total, disk_bytes, other_files, other_bytes, ok, modified, missing,
        mod_owned: by_mod.len() as u64, files, free_space: space::available(if exists { &mods_dir } else { &game_dir }),
        installed_mods: installed_mods(db, game_id)?, notes,
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Estimate {
    pub files_to_copy: u64,
    pub required_bytes: u64,
    pub free_bytes: Option<u64>,
    pub enough: bool,
}

/// How much disk preparing (or re-preparing) the workspace would need, before anything is copied.
pub fn estimate(game_id: &str, game_dir: &Path) -> Result<Estimate> {
    let plan = modsfolder::plan(game_id, game_dir)?;
    let (copy, _, _, _) = plan.counts();
    let need: u64 = plan.items.iter().filter(|i| i.action == modsfolder::Action::Copy).map(|i| i.size).sum();
    Ok(Estimate { files_to_copy: copy, required_bytes: need, free_bytes: plan.free_space, enough: plan.blocked_reason.is_none() })
}

/// Put one managed file back from the original game file. Only when that original still matches the recorded checksum.
pub fn repair_file(db: &Db, game_id: &str, game_dir: &Path, rel: &str, confirmed: bool) -> Result<()> {
    if !confirmed { return Err(Error::Blocked("Repairing a file needs explicit confirmation".into())); }
    let game_dir = safety::canonical(game_dir)?;
    let (mine, by_mod) = owned(db, &game_dir)?;
    if by_mod.contains(rel) { return Err(Error::Blocked("An installed mod owns this file. Uninstall the mod instead.".into())); }
    let f = mine.iter().find(|f| f.rel == rel).ok_or_else(|| Error::NotFound("ModForge did not copy that file into the workspace".into()))?;
    let src = safe_join(&game_dir, &f.rel)?;
    let dest = PathBuf::from(&f.path);
    if !safe_join(&mods_dir_of(&game_dir)?, &f.rel).map(|p| p == dest).unwrap_or(false) { return Err(Error::Blocked("The recorded path is outside the workspace".into())); }
    match hash_file(&src) {
        Ok((h, _)) if h == f.blake3 => {}
        Ok(_) => return Err(Error::Blocked("The original game file has changed since it was copied (for example after a game update), so it cannot be used to repair this file. Prepare the workspace again.".into())),
        Err(_) => return Err(Error::Blocked("The original game file could not be read, so this file cannot be repaired from it.".into())),
    }
    if let Ok(m) = std::fs::symlink_metadata(&dest) {
        if !m.is_file() { return Err(Error::Blocked("Something other than a file is at that path. It was left alone.".into())); }
    }
    let op = journal::begin(db, "workspace_repair", game_id, &format!("Repair workspace file {rel}"))?;
    // Keep the user's changed version beside it so nothing is lost.
    let kept = if dest.is_file() {
        let mut k = dest.file_name().map(|n| n.to_os_string()).unwrap_or_default();
        k.push(".modforge-replaced");
        let keep = dest.with_file_name(k);
        let _ = std::fs::remove_file(&keep);
        std::fs::rename(&dest, &keep).ctx(|| format!("Could not set {} aside", dest.display()))?;
        Some(keep)
    } else { None };
    let res = (|| -> Result<()> {
        if let Some(parent) = dest.parent() { std::fs::create_dir_all(parent).ctx(|| "Could not create the folder".into())?; }
        let (h, _) = journal::stage(&src, &dest)?;
        if h != f.blake3 { let _ = std::fs::remove_file(journal::tmp_path(&dest)); return Err(Error::Verification("The copy did not match".into())); }
        journal::commit(&dest)?;
        if hash_file(&dest)?.0 != f.blake3 { return Err(Error::Verification("The repaired file does not match after copying".into())); }
        Ok(())
    })();
    match res {
        Ok(()) => { db.finish_operation(&op, "succeeded", 1, "the previous version is kept next to the file as .modforge-replaced")?; Ok(()) }
        Err(e) => {
            if let Some(k) = &kept { let _ = std::fs::remove_file(&dest); let _ = std::fs::rename(k, &dest); }
            let _ = db.finish_operation(&op, "failed", 0, "the previous version was put back");
            Err(e)
        }
    }
}

fn sources_for(game_dir: &Path, rels: Option<&[String]>) -> Result<Vec<PathBuf>> {
    let mods_dir = mods_dir_of(game_dir)?;
    if !mods_dir.is_dir() { return Err(Error::NotFound("There is no mods folder to back up".into())); }
    match rels {
        None => Ok(vec![mods_dir]),
        Some(r) if r.is_empty() => Err(Error::Invalid("Choose at least one file".into())),
        Some(r) => r.iter().map(|rel| {
            let p = safe_join(&mods_dir, rel)?;
            if !p.is_file() { return Err(Error::NotFound(format!("{rel} is not in the workspace"))); }
            Ok(p)
        }).collect(),
    }
}

/// Back up the whole workspace or chosen files, then verify the backup by reading it back.
pub fn backup(game_dir: &Path, backup_root: &Path, rels: Option<&[String]>, progress: &mut dyn FnMut(&Progress)) -> Result<BackupResult> {
    let sources = sources_for(game_dir, rels)?;
    let label = if rels.is_some() { "workspace-files" } else { "workspace" };
    let plan = plan_backup(&sources, backup_root, label, Kind::Backup)?;
    if let Some(free) = space::available(backup_root).or_else(|| space::available(backup_root.parent().unwrap_or(backup_root))) {
        if free < plan.total_bytes + plan.total_bytes / 20 { return Err(Error::Blocked(format!("Not enough free space for the backup: {} bytes needed, {free} available.", plan.total_bytes))); }
    }
    let r = backup_execute(&plan, progress)?;
    let v = verify_dir(&r.dest_dir, progress)?;
    if !v.problems.is_empty() { return Err(Error::Verification(format!("The backup was written but did not verify: {}", v.problems.join("; ")))); }
    Ok(r)
}

/// Restore a workspace backup into the workspace. Anything it replaces is saved first. Only backups of this workspace are accepted.
pub fn restore(game_dir: &Path, backup_dir: &Path, safety_root: &Path, confirmed: bool, progress: &mut dyn FnMut(&Progress)) -> Result<mf_backup::RestoreResult> {
    let mods_dir = mods_dir_of(game_dir)?;
    let plan = plan_restore(backup_dir, None)?;
    for i in &plan.items {
        if !i.target.starts_with(&mods_dir) { return Err(Error::Blocked(format!("{} is not inside this workspace. This backup is not a backup of it, so it was not restored.", i.target.display()))); }
    }
    execute_restore(&plan, safety_root, confirmed, progress)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemovePlan {
    pub will_remove: Vec<String>,
    /// Changed files: kept unless the user chooses to remove them too (they are backed up first).
    pub changed: Vec<String>,
    pub mod_owned: Vec<String>,
    pub other_files: u64,
    /// Files that cannot be put back from the original (original changed or missing); these are backed up before removal.
    pub need_backup: Vec<String>,
    pub blockers: Vec<String>,
}

pub fn plan_remove(db: &Db, game_id: &str, game_dir: &Path) -> Result<RemovePlan> {
    let mut quiet = |_: &Progress| {};
    let r = inspect(db, game_id, game_dir, &mut quiet)?;
    let mut blockers = Vec::new();
    if !r.installed_mods.is_empty() { blockers.push(format!("These mods are installed and live in the workspace: {}. Uninstall them first.", r.installed_mods.join(", "))); }
    if !r.exists { blockers.push("There is no workspace to remove.".into()); }
    let mut p = RemovePlan { will_remove: vec![], changed: vec![], mod_owned: vec![], other_files: r.other_files, need_backup: vec![], blockers };
    for f in &r.files {
        match f.state {
            "ok" => { p.will_remove.push(f.rel.clone()); if !f.original_matches { p.need_backup.push(f.rel.clone()); } }
            "modified" => p.changed.push(f.rel.clone()),
            "mod-owned" => p.mod_owned.push(f.rel.clone()),
            _ => {}
        }
    }
    Ok(p)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoveResult {
    pub removed: u64,
    pub kept_changed: u64,
    pub kept_other: u64,
    pub folders_removed: u64,
    pub backup: Option<BackupResult>,
}

/// Remove ModForge-managed workspace files. Unrelated files are never touched. A file is only deleted when it can be recovered:
/// either the original game file still matches, or a verified backup of it was made first. Changed files are kept unless
/// `include_changed` is set, and then they are backed up (and the backup verified) before deletion.
pub fn remove(db: &Db, game_id: &str, game_dir: &Path, backup_root: &Path, include_changed: bool, confirmed: bool, progress: &mut dyn FnMut(&Progress)) -> Result<RemoveResult> {
    if !confirmed { return Err(Error::Blocked("Removing workspace files needs explicit confirmation".into())); }
    let game_dir = safety::canonical(game_dir)?;
    let plan = plan_remove(db, game_id, &game_dir)?;
    if let Some(b) = plan.blockers.first() { return Err(Error::Blocked(b.clone())); }
    let mods_dir = game_dir.join("mods");
    let mut to_delete: Vec<String> = plan.will_remove.clone();
    if include_changed { to_delete.extend(plan.changed.iter().cloned()); }
    let mut backup_rels: Vec<String> = plan.need_backup.clone();
    if include_changed { backup_rels.extend(plan.changed.iter().cloned()); }
    let backup_result = if backup_rels.is_empty() { None } else { Some(backup(&game_dir, backup_root, Some(&backup_rels), progress)?) };
    let op = journal::begin(db, "workspace_remove", game_id, &format!("Remove {} workspace file(s)", to_delete.len()))?;
    let (mine, _) = owned(db, &game_dir)?;
    let mut removed = 0u64;
    let mut failures = Vec::new();
    for rel in &to_delete {
        let Some(f) = mine.iter().find(|f| &f.rel == rel) else { continue };
        let path = Path::new(&f.path);
        if !path.starts_with(&mods_dir) { failures.push(format!("{rel}: outside the workspace")); continue; }
        match std::fs::remove_file(path) {
            Ok(()) => { db.set_managed_state(f.id, "removed")?; removed += 1; }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => { db.set_managed_state(f.id, "removed")?; }
            Err(e) => failures.push(format!("{rel}: {e}")),
        }
    }
    // Empty folders left behind, deepest first. A folder with anything in it stays.
    let mut dirs: Vec<PathBuf> = WalkDir::new(&mods_dir).follow_links(false).into_iter().flatten().filter(|e| e.file_type().is_dir()).map(|e| e.into_path()).collect();
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    let folders_removed = dirs.iter().filter(|d| std::fs::remove_dir(d).is_ok()).count() as u64;
    if failures.is_empty() {
        db.finish_operation(&op, "succeeded", removed as i64, "files can be put back from the original game files or the verified backup")?;
    } else {
        let _ = db.finish_operation(&op, "failed", removed as i64, "some files could not be removed");
        return Err(Error::Other(format!("Some files could not be removed: {}", failures.join("; "))));
    }
    Ok(RemoveResult { removed, kept_changed: if include_changed { 0 } else { plan.changed.len() as u64 }, kept_other: plan.other_files, folders_removed, backup: backup_result })
}

/// Reset: remove the managed files that are unchanged, then copy fresh originals. Changed files are backed up and replaced only when
/// `include_changed` is set.
pub fn reset(db: &Db, game_id: &str, game_dir: &Path, backup_root: &Path, include_changed: bool, confirmed: bool, progress: &mut dyn FnMut(&Progress)) -> Result<(RemoveResult, modsfolder::ExecResult)> {
    let est = estimate(game_id, game_dir)?;
    if !est.enough { return Err(Error::Blocked("There is not enough free space to rebuild the workspace, so it was not reset.".into())); }
    let r = remove(db, game_id, game_dir, backup_root, include_changed, confirmed, progress)?;
    let plan = modsfolder::plan(game_id, game_dir)?;
    let e = modsfolder::execute(db, &plan, true, progress)?;
    Ok((r, e))
}
