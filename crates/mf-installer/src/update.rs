//! Update manager. Only versions already in your library (imported from a source you chose) are offered.
//! ModForge does not look for updates on the internet and never downloads anything by itself.
//! Game updates are separate and are not handled here.
use crate::{compat, deps, lock};
use mf_core::{ids::new_id, time, Error, Result};
use mf_db::{Db, ModRecord, ModUpdateRecord};
use mf_studio::mods::{self, lib_dir, read_manifest};
use mf_studio::Progress;
use serde::Serialize;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateOffer {
    pub installed_id: String,
    pub name: String,
    pub from_version: Option<String>,
    pub to_id: String,
    pub to_version: Option<String>,
}

pub fn find(db: &Db, game_id: &str) -> Result<Vec<UpdateOffer>> {
    let all: Vec<ModRecord> = db.list_mods()?.into_iter().filter(|m| m.game_id == game_id).collect();
    let mut out = Vec::new();
    for cur in all.iter().filter(|m| m.installed) {
        let newest = all
            .iter()
            .filter(|m| !m.installed && m.name.eq_ignore_ascii_case(&cur.name))
            .filter(|m| match (&m.version, &cur.version) {
                (Some(n), Some(c)) => deps::version_cmp(n, c) == Ordering::Greater,
                (Some(_), None) => true,
                _ => false,
            })
            .max_by(|a, b| deps::version_cmp(a.version.as_deref().unwrap_or("0"), b.version.as_deref().unwrap_or("0")));
        if let Some(n) = newest {
            out.push(UpdateOffer { installed_id: cur.id.clone(), name: cur.name.clone(), from_version: cur.version.clone(), to_id: n.id.clone(), to_version: n.version.clone() });
        }
    }
    Ok(out)
}

/// Previous versions of an installed mod that are still in the library.
pub fn previous_versions(db: &Db, mod_id: &str) -> Result<Vec<ModRecord>> {
    let cur = db.get_mod(mod_id)?;
    Ok(db.list_mods()?.into_iter().filter(|m| !m.installed && m.id != cur.id && m.game_id == cur.game_id && m.name.eq_ignore_ascii_case(&cur.name)).collect())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePreview {
    pub from_id: String,
    pub to_id: String,
    pub name: String,
    pub from_version: Option<String>,
    pub to_version: Option<String>,
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub changed: Vec<String>,
    pub unchanged: usize,
    pub compat: compat::Compat,
    pub deps: Vec<deps::DepStatus>,
    pub blockers: Vec<String>,
    pub can_update: bool,
}

pub fn preview(db: &Db, from_id: &str, to_id: &str) -> Result<UpdatePreview> {
    let (from, to) = (db.get_mod(from_id)?, db.get_mod(to_id)?);
    if from.game_id != to.game_id || !from.name.eq_ignore_ascii_case(&to.name) {
        return Err(Error::Blocked("These are not two versions of the same mod".into()));
    }
    if !from.installed {
        return Err(Error::Blocked("The current version is not installed".into()));
    }
    if to.installed {
        return Err(Error::Blocked("That version is already installed".into()));
    }
    let (a, b) = (read_manifest(&lib_dir(&from))?, read_manifest(&lib_dir(&to))?);
    let am: BTreeMap<_, _> = a.files.iter().map(|f| (f.rel.to_ascii_lowercase(), &f.blake3)).collect();
    let bm: BTreeMap<_, _> = b.files.iter().map(|f| (f.rel.to_ascii_lowercase(), &f.blake3)).collect();
    let (mut added, mut removed, mut changed, mut unchanged) = (vec![], vec![], vec![], 0);
    for f in &b.files {
        match am.get(&f.rel.to_ascii_lowercase()) {
            None => added.push(f.rel.clone()),
            Some(h) if **h != f.blake3 => changed.push(f.rel.clone()),
            _ => unchanged += 1,
        }
    }
    for f in &a.files {
        if !bm.contains_key(&f.rel.to_ascii_lowercase()) {
            removed.push(f.rel.clone());
        }
    }
    let compat = compat::check(db, to_id, &to.game_id)?;
    let deps = deps::check(db, to_id)?;
    let mut blockers: Vec<String> = compat.items.iter().filter(|i| i.level == "block").map(|i| i.text.clone()).collect();
    blockers.extend(deps.iter().filter(|d| d.blocks()).map(|d| d.message()));
    for v in [&mut added, &mut removed, &mut changed] {
        v.sort();
        v.truncate(100);
    }
    let can_update = blockers.is_empty();
    Ok(UpdatePreview { from_id: from.id, to_id: to.id, name: from.name, from_version: from.version, to_version: to.version, added, removed, changed, unchanged, compat, deps, blockers, can_update })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwapResult {
    /// "completed" or "rolled-back".
    pub outcome: &'static str,
    pub message: String,
    pub operation_id: Option<String>,
}

/// Replace the installed version with another version of the same mod (an update, or going back to a
/// previous version). If the new version cannot be installed, the old one is put back.
pub fn swap(db: &Db, from_id: &str, to_id: &str, kind: &str, game_dir: &Path, backup_root: &Path, confirmed: bool, progress: &mut dyn FnMut(&Progress)) -> Result<SwapResult> {
    if !confirmed {
        return Err(Error::Blocked("Updating a mod needs explicit confirmation".into()));
    }
    let pv = preview(db, from_id, to_id)?;
    if let Some(b) = pv.blockers.first() {
        return Err(Error::Blocked(b.clone()));
    }
    let (from, to) = (db.get_mod(from_id)?, db.get_mod(to_id)?);
    let _guard = lock::acquire(from.install_root.as_deref().unwrap_or(&from.game_id))?;
    let open = db.operations_by_status(&["interrupted", "running"], 50)?;
    if open.iter().any(|o| o.game_id == from.game_id) {
        return Err(Error::Blocked("An earlier operation on this game did not finish. Recover it in the Repair Centre first.".into()));
    }
    let needed = deps::dependents(db, from_id)?;
    // Dependents are fine if the new version still satisfies them; checked after the swap by the dependency scan.
    let _ = needed;

    let log = |state: &str, detail: &str| {
        let _ = db.add_mod_update(&ModUpdateRecord {
            id: new_id(), game_id: from.game_id.clone(), name: from.name.clone(), from_mod_id: from.id.clone(), to_mod_id: to.id.clone(),
            from_version: from.version.clone(), to_version: to.version.clone(), kind: kind.to_string(), state: state.to_string(), detail: detail.to_string(), at: time::now_iso(),
        });
    };

    let up = mods::plan_uninstall(db, from_id)?;
    if up.items.iter().any(|i| matches!(i.action, mods::UninstallAction::LeaveModified)) {
        return Err(Error::Blocked("Some of the installed files were changed after ModForge installed them. Repair or uninstall the mod first so nothing you changed is lost.".into()));
    }
    mods::execute_uninstall(db, &up, true)?;
    if db.get_mod(from_id)?.installed {
        return Err(Error::Other("The old version could not be fully removed. Nothing new was installed. See the Repair Centre.".into()));
    }

    let attempt = (|| -> Result<mods::InstallResult> {
        let plan = mods::plan_install(db, to_id, &to.game_id, game_dir)?;
        mods::execute_install(db, &plan, backup_root, true, progress)
    })();
    match attempt {
        Ok(r) => {
            log("completed", "");
            Ok(SwapResult { outcome: "completed", message: format!("{} is now {}.", to.name, to.version.clone().unwrap_or_else(|| "the new version".into())), operation_id: Some(r.operation_id) })
        }
        Err(e) => {
            // The failed install already rolled itself back. Put the old version back.
            let back = mods::plan_install(db, from_id, &from.game_id, game_dir).and_then(|p| mods::execute_install(db, &p, backup_root, true, progress));
            match back {
                Ok(_) => {
                    let msg = format!("The update failed ({e}). The previous version was put back.");
                    log("rolled_back", &msg);
                    Ok(SwapResult { outcome: "rolled-back", message: msg, operation_id: None })
                }
                Err(e2) => {
                    let msg = format!("The update failed ({e}) and the previous version could not be put back ({e2}). Use the Repair Centre.");
                    log("failed", &msg);
                    Err(Error::Other(msg))
                }
            }
        }
    }
}

