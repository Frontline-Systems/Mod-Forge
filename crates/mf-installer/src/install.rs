//! Smart install: one preview that combines compatibility, dependencies, conflicts and the file plan,
//! then a guarded install. File writes, backups, journaling and rollback are `mf-studio`'s transaction engine.
use crate::{compat, conflicts, deps, lock};
use mf_core::{Error, Result};
use mf_db::Db;
use mf_studio::mods::{self, InstallAction, InstallPlan, InstallResult, InstallView};
use mf_studio::Progress;
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preflight {
    pub mod_id: String,
    pub name: String,
    pub version: Option<String>,
    pub game_id: String,
    pub compat: compat::Compat,
    pub deps: Vec<deps::DepStatus>,
    pub conflicts: Vec<conflicts::Conflict>,
    pub install: Option<InstallView>,
    /// Existing files that will be backed up before they are replaced.
    pub backup_files: u64,
    pub new_folders: Vec<String>,
    pub required_bytes: u64,
    pub package_warnings: Vec<String>,
    /// Everything that stops the install. Empty means it can go ahead once the user confirms.
    pub blockers: Vec<String>,
    pub can_install: bool,
}

/// Build the installation preview. Changes nothing. The returned plan is what `install` will run.
pub fn preflight(db: &Db, mod_id: &str, game_id: &str, game_dir: &Path) -> Result<(Preflight, Option<InstallPlan>)> {
    let rec = db.get_mod(mod_id)?;
    let compat = compat::check(db, mod_id, game_id)?;
    let deps = deps::check(db, mod_id)?;
    let conflicts: Vec<_> = conflicts::scan(db, Some(game_id))?.into_iter().filter(|c| c.mods.iter().any(|m| m.id == mod_id)).collect();
    let mut blockers: Vec<String> = compat.items.iter().filter(|i| i.level == "block").map(|i| i.text.clone()).collect();
    for d in deps.iter().filter(|d| d.blocks()) {
        blockers.push(d.message());
    }
    for c in conflicts.iter().filter(|c| c.severity == "blocking") {
        blockers.push(format!("{}. {}", c.title, c.resolutions.first().cloned().unwrap_or_default()));
    }
    let plan = if compat.verdict == "blocked" {
        None
    } else {
        match mods::plan_install(db, mod_id, game_id, game_dir) {
            Ok(p) => Some(p),
            Err(e) => {
                blockers.push(e.to_string());
                None
            }
        }
    };
    let mut new_folders = Vec::new();
    let (mut backup_files, mut required) = (0, 0);
    if let Some(p) = &plan {
        for i in &p.items {
            match i.action {
                InstallAction::Replace => backup_files += 1,
                InstallAction::Blocked => blockers.push(format!("{}: {}", i.rel, i.reason.clone().unwrap_or_default())),
                _ => {}
            }
            if matches!(i.action, InstallAction::Create | InstallAction::Replace) {
                required += i.size;
            }
            if i.action == InstallAction::Create {
                if let Some(parent) = Path::new(&i.dest).parent() {
                    if !parent.exists() {
                        let s = parent.to_string_lossy().into_owned();
                        if !new_folders.contains(&s) {
                            new_folders.push(s);
                        }
                    }
                }
            }
        }
        if let Some(r) = &p.blocked_reason {
            blockers.push(r.clone());
        }
    }
    new_folders.sort();
    new_folders.truncate(50);
    blockers.dedup();
    let package_warnings = db.get_mod_package(mod_id)?.map(|p| p.warnings).unwrap_or_default();
    let can_install = blockers.is_empty() && plan.is_some();
    let pf = Preflight {
        mod_id: rec.id, name: rec.name, version: rec.version, game_id: game_id.to_string(), compat, deps, conflicts,
        install: plan.as_ref().map(|p| p.view()), backup_files, new_folders, required_bytes: required, package_warnings, blockers, can_install,
    };
    Ok((pf, plan))
}

fn refuse_if_unrecovered(db: &Db, game_id: &str) -> Result<()> {
    let open = db.operations_by_status(&["interrupted", "running"], 50)?;
    if open.iter().any(|o| o.game_id == game_id) {
        return Err(Error::Blocked("An earlier operation on this game did not finish. Recover or roll it back in the Repair Centre first.".into()));
    }
    Ok(())
}

/// Install a previewed mod. Re-checks everything that could have changed since the preview.
pub fn install(db: &Db, plan: &InstallPlan, backup_root: &Path, confirmed: bool, progress: &mut dyn FnMut(&Progress)) -> Result<InstallResult> {
    if !confirmed {
        return Err(Error::Blocked("Installing a mod needs explicit confirmation".into()));
    }
    let _guard = lock::acquire(&plan.mods_dir.to_string_lossy())?;
    refuse_if_unrecovered(db, &plan.game_id)?;
    let c = compat::check(db, &plan.mod_id, &plan.game_id)?;
    if let Some(b) = c.items.iter().find(|i| i.level == "block") {
        return Err(Error::Blocked(b.text.clone()));
    }
    if let Some(d) = deps::check(db, &plan.mod_id)?.iter().find(|d| d.blocks()) {
        return Err(Error::Blocked(d.message()));
    }
    mods::execute_install(db, plan, backup_root, true, progress)
}

/// Uninstall guarded by the dependency check: a mod other installed mods need is never removed silently.
pub fn plan_safe_uninstall(db: &Db, mod_id: &str) -> Result<(mods::UninstallPlan, Vec<String>)> {
    let plan = mods::plan_uninstall(db, mod_id)?;
    let needed_by = deps::dependents(db, mod_id)?.into_iter().map(|m| m.name).collect();
    Ok((plan, needed_by))
}

pub fn uninstall(db: &Db, plan: &mods::UninstallPlan, confirmed: bool) -> Result<mf_studio::journal::RevertReport> {
    if !confirmed {
        return Err(Error::Blocked("Uninstalling a mod needs explicit confirmation".into()));
    }
    let rec = db.get_mod(&plan.mod_id)?;
    let _guard = lock::acquire(rec.install_root.as_deref().unwrap_or(&rec.game_id))?;
    let needed = deps::dependents(db, &plan.mod_id)?;
    if !needed.is_empty() {
        let names: Vec<String> = needed.into_iter().map(|m| m.name).collect();
        return Err(Error::Blocked(format!("Other installed mods need this one: {}. Uninstall them first.", names.join(", "))));
    }
    mods::execute_uninstall(db, plan, true)
}
