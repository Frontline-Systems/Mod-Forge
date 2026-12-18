//! Repair Centre. Finds damage, previews every change, and keeps a copy of anything it would overwrite.
//! It does not promise to fix everything: what it cannot fix it reports.
use crate::lock;
use mf_backup::util::{hash_file, safe_join};
use mf_backup::{execute as backup_execute, plan_backup, Kind};
use mf_core::{ids::new_id, Error, Result};
use mf_db::{Db, ModRecord, Operation};
use mf_studio::journal;
use mf_studio::mods::{self, lib_dir, verify_library, OWNER_KIND};
use mf_studio::Progress;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModHealth {
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    /// "healthy", "damaged" or "library-damaged" (the stored copy ModForge repairs from is itself damaged).
    pub state: &'static str,
    pub files: usize,
    pub missing: Vec<String>,
    pub modified: Vec<String>,
    pub repairable: bool,
    pub note: String,
    /// What to do next, in plain words.
    pub recommendation: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepairReport {
    pub mods: Vec<ModHealth>,
    pub healthy: usize,
    pub damaged: usize,
    pub interrupted: Vec<Operation>,
    pub failed: Vec<Operation>,
    pub conflicts: usize,
    /// Every conflict between mods in this game, blocking or not, with what to do about it.
    pub conflict_details: Vec<ConflictBrief>,
    pub mods_folder_present: Option<bool>,
    /// Ordered, plain-language next steps for the whole game. Empty when everything is fine.
    pub recommendations: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictBrief {
    pub title: String,
    pub severity: &'static str,
    pub mods: Vec<String>,
    pub advice: String,
}

fn cap(mut v: Vec<String>) -> Vec<String> {
    v.sort();
    v.truncate(50);
    v
}

fn done_files(db: &Db, id: &str) -> Result<Vec<mf_db::ManagedFile>> {
    Ok(db.managed_for_owner(OWNER_KIND, id)?.into_iter().filter(|f| f.state == "done").collect())
}

pub fn health(db: &Db, m: &ModRecord) -> Result<ModHealth> {
    let files = done_files(db, &m.id)?;
    let (mut missing, mut modified) = (vec![], vec![]);
    for f in &files {
        match std::fs::symlink_metadata(&f.path) {
            Err(_) => missing.push(f.rel.clone()),
            Ok(md) if !md.is_file() => modified.push(f.rel.clone()),
            Ok(_) => {
                if hash_file(Path::new(&f.path)).map(|(h, _)| h != f.blake3).unwrap_or(true) {
                    modified.push(f.rel.clone());
                }
            }
        }
    }
    let lib_ok = verify_library(m).is_ok();
    let damaged = !missing.is_empty() || !modified.is_empty();
    let recommendation = if damaged && !lib_ok {
        "Import this mod again from its original package, then use Repair. Or remove it safely to put the game back as it was.".to_string()
    } else if damaged && missing.len() + modified.len() > 0 && !modified.is_empty() {
        "Use Repair to put the mod's own files back. Anything replaced is saved in a safety backup first. If you changed these files on purpose, remove the mod safely instead, or leave it as it is.".to_string()
    } else if damaged {
        "Use Repair to restore the missing files from ModForge's stored copy.".to_string()
    } else {
        String::new()
    };
    let (state, note) = if damaged && !lib_ok {
        ("library-damaged", "Files are missing or changed and the stored copy is damaged too. Import the mod again, then repair.".to_string())
    } else if damaged {
        ("damaged", format!("{} missing, {} changed. The stored copy is intact, so this can be repaired.", missing.len(), modified.len()))
    } else {
        ("healthy", "All installed files match.".to_string())
    };
    Ok(ModHealth { id: m.id.clone(), name: m.name.clone(), version: m.version.clone(), state, files: files.len(), missing: cap(missing), modified: cap(modified), repairable: damaged && lib_ok, note, recommendation })
}

pub fn scan(db: &Db, game_id: &str, game_dir: Option<&Path>) -> Result<RepairReport> {
    let mut mods_h = Vec::new();
    for m in db.list_mods()?.into_iter().filter(|m| m.installed && m.game_id == game_id) {
        mods_h.push(health(db, &m)?);
    }
    let healthy = mods_h.iter().filter(|m| m.state == "healthy").count();
    let damaged = mods_h.len() - healthy;
    let interrupted: Vec<Operation> = db.operations_by_status(&["interrupted", "running"], 50)?.into_iter().filter(|o| o.game_id == game_id).collect();
    let failed: Vec<Operation> = db.operations_by_status(&["failed"], 10)?.into_iter().filter(|o| o.game_id == game_id).collect();
    let all_conflicts = crate::conflicts::scan(db, Some(game_id))?;
    let conflicts = all_conflicts.iter().filter(|c| c.severity == "blocking").count();
    let conflict_details: Vec<ConflictBrief> = all_conflicts.iter().map(|c| ConflictBrief {
        title: c.title.clone(), severity: c.severity, mods: c.mods.iter().map(|m| m.name.clone()).collect(),
        advice: c.resolutions.first().cloned().unwrap_or_else(|| "Review the mods involved; ModForge does not choose for you.".into()),
    }).collect();
    let mods_folder_present = game_dir.map(|d| d.join("mods").is_dir());
    let mut recommendations = Vec::new();
    if !interrupted.is_empty() {
        recommendations.push("Roll back the unfinished operation(s) first. They block new installs and may have left files half-written.".to_string());
    }
    if mods_folder_present == Some(false) && !mods_h.is_empty() {
        recommendations.push("The mods folder is missing but mods are recorded as installed. Use \"Revalidate records\", then prepare the mods folder again in Game File Studio.".to_string());
    }
    if damaged > 0 {
        recommendations.push(format!("{damaged} mod(s) have missing or changed files. Repair each one below; every change is previewed and backed up."));
    }
    if conflicts > 0 {
        recommendations.push("Mods share files or have incompatible versions. Decide which one you want, uninstall the other, then re-scan. ModForge never picks a winner for you.".to_string());
    }
    if !failed.is_empty() {
        recommendations.push("A recent operation failed. Its details are in the history; the installer rolls failed installs back, so this is usually informational.".to_string());
    }
    Ok(RepairReport { mods: mods_h, healthy, damaged, interrupted, failed, conflicts, conflict_details, mods_folder_present, recommendations })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepairItem {
    pub rel: String,
    pub path: String,
    /// "restore" (missing) or "replace" (changed; the current file is backed up first).
    pub action: &'static str,
    pub size: u64,
}

#[derive(Debug, Clone)]
pub struct RepairPlan {
    pub id: String,
    pub mod_id: String,
    pub mod_name: String,
    pub game_id: String,
    pub items: Vec<RepairItem>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepairView {
    pub id: String,
    pub mod_name: String,
    pub restore: usize,
    pub replace: usize,
    pub items: Vec<RepairItem>,
    pub more: usize,
}

impl RepairPlan {
    pub fn view(&self) -> RepairView {
        RepairView {
            id: self.id.clone(), mod_name: self.mod_name.clone(), restore: self.items.iter().filter(|i| i.action == "restore").count(),
            replace: self.items.iter().filter(|i| i.action == "replace").count(), items: self.items.iter().take(300).cloned().collect(), more: self.items.len().saturating_sub(300),
        }
    }
}

pub fn plan_repair(db: &Db, mod_id: &str) -> Result<RepairPlan> {
    let m = db.get_mod(mod_id)?;
    if !m.installed {
        return Err(Error::Blocked("This mod is not installed. Install it instead of repairing it.".into()));
    }
    verify_library(&m)?;
    let h = health(db, &m)?;
    let mut items = Vec::new();
    for f in done_files(db, mod_id)? {
        let action = if h.missing.contains(&f.rel) { "restore" } else if h.modified.contains(&f.rel) { "replace" } else { continue };
        items.push(RepairItem { rel: f.rel, path: f.path, action, size: f.size as u64 });
    }
    if items.is_empty() {
        return Err(Error::Blocked("Nothing needs repairing".into()));
    }
    // `health` caps its lists; recompute the exact set so large mods are fully handled.
    let all: Vec<_> = done_files(db, mod_id)?;
    items.clear();
    for f in all {
        let action = match std::fs::symlink_metadata(&f.path) {
            Err(_) => "restore",
            Ok(md) if !md.is_file() => return Err(Error::Blocked(format!("{} is a folder or link, not a file. Remove it yourself, then repair.", f.path))),
            Ok(_) if hash_file(Path::new(&f.path)).map(|(h, _)| h != f.blake3).unwrap_or(true) => "replace",
            Ok(_) => continue,
        };
        items.push(RepairItem { rel: f.rel, path: f.path, action, size: f.size as u64 });
    }
    Ok(RepairPlan { id: new_id(), mod_id: m.id, mod_name: m.name, game_id: m.game_id, items })
}

fn old_path(p: &Path) -> PathBuf {
    let mut n = p.file_name().map(|s| s.to_os_string()).unwrap_or_default();
    n.push(".modforge-old");
    p.with_file_name(n)
}

/// Repair a mod from its stored library copy. Every replacement is staged and checked first; files that
/// would be overwritten are backed up; if anything fails part-way the originals are put back.
pub fn execute_repair(db: &Db, plan: &RepairPlan, backup_root: &Path, confirmed: bool, progress: &mut dyn FnMut(&Progress)) -> Result<String> {
    if !confirmed {
        return Err(Error::Blocked("Repairing a mod needs explicit confirmation".into()));
    }
    let m = db.get_mod(&plan.mod_id)?;
    if !m.installed {
        return Err(Error::Blocked("This mod is no longer installed".into()));
    }
    let _guard = lock::acquire(m.install_root.as_deref().unwrap_or(&plan.game_id))?;
    verify_library(&m)?;
    let op = journal::begin(db, "mod_repair", &plan.game_id, &format!("Repair {}", plan.mod_name))?;
    let lib_files = lib_dir(&m).join("files");
    let recs = done_files(db, &m.id)?;
    let result = (|| -> Result<usize> {
        let changed: Vec<PathBuf> = plan.items.iter().filter(|i| i.action == "replace").map(|i| PathBuf::from(&i.path)).collect();
        if !changed.is_empty() {
            let bp = plan_backup(&changed, backup_root, &format!("pre-repair-{}", plan.mod_name), Kind::Safety)?;
            let mut inner = |p: &Progress| progress(&Progress { phase: "safety", ..p.clone() });
            let res = backup_execute(&bp, &mut inner)?;
            db.insert_backup(&journal::backup_record(&res))?;
            db.set_operation_backup(&op, &res.id)?;
        }
        // Stage everything first; nothing in the game folder changes until all copies are verified.
        let mut staged: Vec<(&RepairItem, PathBuf)> = Vec::new();
        let mut p = Progress { phase: "copy", done_files: 0, total_files: plan.items.len() as u64, done_bytes: 0, total_bytes: plan.items.iter().map(|i| i.size).sum() };
        let stage_all = (|| -> Result<()> {
            for it in &plan.items {
                let rec = recs.iter().find(|f| f.rel == it.rel).ok_or_else(|| Error::NotFound(format!("No install record for {}", it.rel)))?;
                let dest = PathBuf::from(&it.path);
                let (h, _) = journal::stage(&safe_join(&lib_files, &it.rel)?, &dest)?;
                if h != rec.blake3 {
                    let _ = std::fs::remove_file(journal::tmp_path(&dest));
                    return Err(Error::Verification(format!("{} changed while copying", it.rel)));
                }
                staged.push((it, dest));
                p.done_files += 1;
                p.done_bytes += it.size;
                progress(&p);
            }
            Ok(())
        })();
        if let Err(e) = stage_all {
            for (_, d) in &staged {
                let _ = std::fs::remove_file(journal::tmp_path(d));
            }
            return Err(e);
        }
        let mut done: Vec<(&RepairItem, bool)> = Vec::new();
        for (it, dest) in &staged {
            let replaced = it.action == "replace";
            let step = (|| -> Result<()> {
                if replaced {
                    std::fs::rename(dest, old_path(dest)).map_err(|e| Error::Io { context: format!("Could not set aside {}", dest.display()), source: e })?;
                }
                journal::commit(dest)
            })();
            if let Err(e) = step {
                if replaced && !dest.exists() {
                    let _ = std::fs::rename(old_path(dest), dest);
                }
                for (d_it, was_replace) in done.iter().rev() {
                    let d = Path::new(&d_it.path);
                    let _ = std::fs::remove_file(d);
                    if *was_replace {
                        let _ = std::fs::rename(old_path(d), d);
                    }
                }
                for (_, d) in staged.iter().filter(|(i, _)| !done.iter().any(|(x, _)| x.path == i.path)) {
                    let _ = std::fs::remove_file(journal::tmp_path(d));
                }
                return Err(e);
            }
            done.push((it, replaced));
        }
        for (it, _) in &done {
            let rec = recs.iter().find(|f| f.rel == it.rel).unwrap();
            let ok = hash_file(Path::new(&it.path)).map(|(h, _)| h == rec.blake3).unwrap_or(false);
            if !ok {
                for (d_it, was_replace) in done.iter().rev() {
                    let d = Path::new(&d_it.path);
                    let _ = std::fs::remove_file(d);
                    if *was_replace {
                        let _ = std::fs::rename(old_path(d), d);
                    }
                }
                return Err(Error::Verification(format!("{} does not match after repair", it.rel)));
            }
        }
        for (it, _) in &done {
            let _ = std::fs::remove_file(old_path(Path::new(&it.path)));
        }
        Ok(done.len())
    })();
    match result {
        Ok(n) => {
            db.finish_operation(&op, "succeeded", n as i64, "not needed")?;
            let _ = db.add_repair_log(&new_id(), "repair-mod", Some(&m.id), Some(&op), "succeeded", &format!("{n} file(s) repaired"));
            Ok(format!("{n} file(s) repaired. Anything replaced was backed up first."))
        }
        Err(e) => {
            db.finish_operation(&op, "failed", 0, "nothing was changed or the change was undone")?;
            let _ = db.add_repair_log(&new_id(), "repair-mod", Some(&m.id), Some(&op), "failed", &e.to_string());
            Err(e)
        }
    }
}

/// Roll back every interrupted operation (crash, power loss, closed mid-install).
pub fn recover_interrupted(db: &Db, game_id: &str, mods_dir: &Path) -> Result<Vec<String>> {
    let _guard = lock::acquire(&mods_dir.to_string_lossy())?;
    let mut out = Vec::new();
    for op in db.operations_by_status(&["interrupted"], 100)?.into_iter().filter(|o| o.game_id == game_id) {
        let outcome = match journal::rollback_operation(db, &op.id) {
            Ok(r) if r.failed.is_empty() => ("rolled_back", format!("{}: {}", op.summary, r.summary())),
            Ok(r) => ("failed", format!("{}: incomplete, {}", op.summary, r.summary())),
            Err(e) => ("failed", format!("{}: {e}", op.summary)),
        };
        let _ = db.add_repair_log(&new_id(), "recover-operation", None, Some(&op.id), if outcome.0 == "rolled_back" { "rolled_back" } else { "failed" }, &outcome.1);
        out.push(outcome.1);
    }
    Ok(out)
}

/// Fix the install state when files were deleted outside ModForge: a mod marked installed whose
/// files are all gone is marked not installed. Changes records only, never files.
pub fn revalidate(db: &Db, game_id: &str) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for m in db.list_mods()?.into_iter().filter(|m| m.installed && m.game_id == game_id) {
        let files = done_files(db, &m.id)?;
        if !files.is_empty() && files.iter().all(|f| !Path::new(&f.path).exists()) {
            db.set_mod_installed(&m.id, false, None)?;
            let msg = format!("{} was marked installed but none of its files exist. It is now shown as not installed.", m.name);
            let _ = db.add_repair_log(&new_id(), "revalidate", Some(&m.id), None, "succeeded", &msg);
            out.push(msg);
        }
    }
    Ok(out)
}

pub fn remove_mod(db: &Db, plan: &mods::UninstallPlan, confirmed: bool) -> Result<String> {
    let rep = crate::install::uninstall(db, plan, confirmed)?;
    let _ = db.add_repair_log(&new_id(), "remove-mod", Some(&plan.mod_id), None, if rep.failed.is_empty() { "succeeded" } else { "failed" }, &rep.summary());
    Ok(rep.summary())
}
