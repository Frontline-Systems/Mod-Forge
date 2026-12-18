//! Mod profiles: named sets of library mods for one game ("Vanilla", "Police pack", ...).
//!
//! Switching a profile uses the same install and uninstall engine as everything else, one mod at a time. Each step has its own preview
//! rules, backup, journal entry and rollback. A switch is NOT one big transaction: if a step fails, the steps already finished stay
//! finished, the failed step is rolled back by the engine, and the rest are skipped. Before any switch ModForge saves the current
//! set as an automatic profile, so going back is one more switch.
use crate::install;
use mf_core::{ids::new_id, time, Error, Result};
use mf_db::{Db, ModProfile, ModProfileItem};
use mf_studio::Progress;
use serde::Serialize;
use std::collections::HashSet;
use std::path::Path;

const MAX_AUTOMATIC: usize = 5;
const MAX_NAME: usize = 60;

fn clean_name(n: &str) -> Result<String> {
    let n = n.trim();
    if n.is_empty() || n.chars().count() > MAX_NAME || n.chars().any(|c| c.is_control()) {
        return Err(Error::Invalid(format!("A profile needs a name of 1 to {MAX_NAME} characters")));
    }
    Ok(n.to_string())
}

fn items_for(db: &Db, game_id: &str, ids: &[String]) -> Result<Vec<ModProfileItem>> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for id in ids {
        if !seen.insert(id.clone()) { continue; }
        let m = db.get_mod(id)?;
        if m.game_id != game_id { return Err(Error::Invalid(format!("\"{}\" belongs to a different game", m.name))); }
        out.push(ModProfileItem { mod_id: m.id, mod_name: m.name, mod_version: m.version, ord: out.len() as i64 });
    }
    Ok(out)
}

pub fn create(db: &Db, game_id: &str, name: &str, note: &str, mod_ids: &[String]) -> Result<ModProfile> {
    let p = ModProfile { id: new_id(), game_id: game_id.into(), name: clean_name(name)?, note: note.trim().chars().take(300).collect(), automatic: false,
        created_at: time::now_iso(), last_applied_at: None, items: items_for(db, game_id, mod_ids)? };
    db.insert_mod_profile(&p)?;
    Ok(p)
}

/// Save what is installed right now as a profile.
pub fn snapshot(db: &Db, game_id: &str, name: &str) -> Result<ModProfile> {
    let ids: Vec<String> = db.list_mods()?.into_iter().filter(|m| m.game_id == game_id && m.installed).map(|m| m.id).collect();
    create(db, game_id, name, "", &ids)
}

pub fn set_members(db: &Db, profile_id: &str, mod_ids: &[String]) -> Result<()> {
    let p = db.get_mod_profile(profile_id)?;
    db.replace_mod_profile_items(profile_id, &items_for(db, &p.game_id, mod_ids)?)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberView {
    pub mod_id: String,
    pub name: String,
    pub version: Option<String>,
    /// "installed", "in-library" or "missing" (removed from the library since the profile was made).
    pub state: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileView {
    pub id: String,
    pub name: String,
    pub note: String,
    pub automatic: bool,
    pub created_at: String,
    pub last_applied_at: Option<String>,
    pub mods: Vec<MemberView>,
    /// The installed mods are exactly this profile's mods.
    pub active: bool,
}

pub fn list(db: &Db, game_id: &str) -> Result<Vec<ProfileView>> {
    let mods = db.list_mods()?;
    let installed: HashSet<String> = mods.iter().filter(|m| m.game_id == game_id && m.installed).map(|m| m.id.clone()).collect();
    Ok(db.list_mod_profiles(game_id)?.into_iter().map(|p| {
        let members: Vec<MemberView> = p.items.iter().map(|i| {
            let rec = mods.iter().find(|m| m.id == i.mod_id);
            MemberView { mod_id: i.mod_id.clone(), name: i.mod_name.clone(), version: i.mod_version.clone(),
                state: match rec { None => "missing", Some(m) if m.installed => "installed", Some(_) => "in-library" } }
        }).collect();
        let want: HashSet<String> = p.items.iter().map(|i| i.mod_id.clone()).collect();
        ProfileView { id: p.id, name: p.name, note: p.note, automatic: p.automatic, created_at: p.created_at, last_applied_at: p.last_applied_at, active: want == installed, mods: members }
    }).collect())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    /// "uninstall" or "install".
    pub kind: &'static str,
    pub mod_id: String,
    pub name: String,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyPlan {
    pub id: String,
    pub profile_id: String,
    pub profile_name: String,
    pub game_id: String,
    pub steps: Vec<Step>,
    /// Profile mods that are no longer in the library. They cannot be installed.
    pub missing: Vec<String>,
    /// Installed mods this profile leaves in place because they already match.
    pub unchanged: usize,
    pub blockers: Vec<String>,
}

pub fn plan_apply(db: &Db, profile_id: &str) -> Result<ApplyPlan> {
    let p = db.get_mod_profile(profile_id)?;
    let mods = db.list_mods()?;
    let want: HashSet<&str> = p.items.iter().map(|i| i.mod_id.as_str()).collect();
    let mut steps = Vec::new();
    let mut blockers = Vec::new();
    let mut unchanged = 0;
    for m in mods.iter().filter(|m| m.game_id == p.game_id && m.installed) {
        if want.contains(m.id.as_str()) { unchanged += 1; } else {
            steps.push(Step { kind: "uninstall", mod_id: m.id.clone(), name: m.name.clone(), version: m.version.clone() });
        }
    }
    let mut missing = Vec::new();
    for i in &p.items {
        match mods.iter().find(|m| m.id == i.mod_id) {
            None => missing.push(i.mod_name.clone()),
            Some(m) if !m.installed => steps.push(Step { kind: "install", mod_id: m.id.clone(), name: m.name.clone(), version: m.version.clone() }),
            _ => {}
        }
    }
    if !missing.is_empty() { blockers.push(format!("Not in your library any more: {}. Import them again or edit the profile.", missing.join(", "))); }
    let open = db.operations_by_status(&["interrupted", "running"], 50)?;
    if open.iter().any(|o| o.game_id == p.game_id) {
        blockers.push("An earlier operation on this game did not finish. Roll it back in the Repair Centre first.".into());
    }
    Ok(ApplyPlan { id: new_id(), profile_id: p.id, profile_name: p.name, game_id: p.game_id, steps, missing, unchanged, blockers })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepResult {
    pub kind: &'static str,
    pub name: String,
    /// "done", "failed" or "skipped".
    pub outcome: &'static str,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyResult {
    pub completed: bool,
    pub steps: Vec<StepResult>,
    pub backup_profile: Option<String>,
    pub message: String,
}

fn trim_automatic(db: &Db, game_id: &str) -> Result<()> {
    let mut autos: Vec<ModProfile> = db.list_mod_profiles(game_id)?.into_iter().filter(|p| p.automatic).collect();
    autos.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    for old in autos.into_iter().skip(MAX_AUTOMATIC) { db.delete_mod_profile(&old.id)?; }
    Ok(())
}

/// Run a previewed switch. Uninstalls first, then installs; installs are retried in passes so a mod can be installed after the mod it needs.
pub fn apply(db: &Db, plan: &ApplyPlan, game_dir: &Path, backup_root: &Path, confirmed: bool, progress: &mut dyn FnMut(&Progress)) -> Result<ApplyResult> {
    if !confirmed { return Err(Error::Blocked("Switching profile needs explicit confirmation".into())); }
    if let Some(b) = plan.blockers.first() { return Err(Error::Blocked(b.clone())); }
    // Re-plan: what is installed may have changed since the preview.
    let now = plan_apply(db, &plan.profile_id)?;
    if now.steps.len() != plan.steps.len() || now.steps.iter().zip(&plan.steps).any(|(a, b)| a.mod_id != b.mod_id || a.kind != b.kind) {
        return Err(Error::Blocked("What is installed changed since the preview. Preview the switch again.".into()));
    }
    let mut results = Vec::new();
    let mut backup_profile = None;
    if !db.list_mods()?.iter().all(|m| !(m.game_id == plan.game_id && m.installed)) && !plan.steps.is_empty() {
        let stamp = time::now_iso();
        let name = format!("Before switching to {} ({})", plan.profile_name.chars().take(30).collect::<String>(), stamp.chars().take(19).collect::<String>().replace('T', " "));
        if let Ok(p) = snapshot(db, &plan.game_id, &name) {
            let _ = db.conn_mark_automatic(&p.id);
            backup_profile = Some(p.name);
            trim_automatic(db, &plan.game_id)?;
        }
    }
    let skip_rest = |results: &mut Vec<StepResult>, from: usize, steps: &[Step]| {
        for s in &steps[from..] { results.push(StepResult { kind: s.kind, name: s.name.clone(), outcome: "skipped", detail: "Not attempted because an earlier step failed.".into() }); }
    };
    let (ups, installs): (Vec<&Step>, Vec<&Step>) = plan.steps.iter().partition(|s| s.kind == "uninstall");
    for (i, s) in ups.iter().enumerate() {
        let r = install::plan_safe_uninstall(db, &s.mod_id).and_then(|(p, needed_by)| {
            if !needed_by.is_empty() { return Err(Error::Blocked(format!("Needed by {}", needed_by.join(", ")))); }
            install::uninstall(db, &p, true).map(|_| ())
        });
        match r {
            Ok(()) => results.push(StepResult { kind: "uninstall", name: s.name.clone(), outcome: "done", detail: "Removed; original files restored.".into() }),
            Err(e) => {
                results.push(StepResult { kind: "uninstall", name: s.name.clone(), outcome: "failed", detail: e.to_string() });
                let rest: Vec<Step> = ups[i + 1..].iter().chain(installs.iter()).map(|s| (*s).clone()).collect();
                skip_rest(&mut results, 0, &rest);
                return Ok(finish(db, plan, results, backup_profile, false));
            }
        }
    }
    // Installs in passes: a mod that is blocked only because something it needs is not installed yet gets another go.
    let mut pending: Vec<&Step> = installs;
    let mut last_errors: Vec<(String, String)> = Vec::new();
    while !pending.is_empty() {
        let mut next = Vec::new();
        let mut progressed = false;
        last_errors.clear();
        for s in pending {
            let attempt = install::preflight(db, &s.mod_id, &plan.game_id, game_dir).and_then(|(pre, p)| match (pre.can_install, p) {
                (true, Some(p)) => install::install(db, &p, backup_root, true, progress).map(|_| ()),
                _ => Err(Error::Blocked(pre.blockers.first().cloned().unwrap_or_else(|| "It cannot be installed".into()))),
            });
            match attempt {
                Ok(()) => { progressed = true; results.push(StepResult { kind: "install", name: s.name.clone(), outcome: "done", detail: "Installed and verified.".into() }); }
                Err(e) => { last_errors.push((s.name.clone(), e.to_string())); next.push(s); }
            }
        }
        if !progressed {
            for (n, e) in &last_errors { results.push(StepResult { kind: "install", name: n.clone(), outcome: "failed", detail: e.clone() }); }
            return Ok(finish(db, plan, results, backup_profile, false));
        }
        pending = next;
    }
    Ok(finish(db, plan, results, backup_profile, true))
}

fn finish(db: &Db, plan: &ApplyPlan, steps: Vec<StepResult>, backup_profile: Option<String>, completed: bool) -> ApplyResult {
    if completed { let _ = db.mark_mod_profile_applied(&plan.profile_id, &time::now_iso()); }
    let message = if completed {
        format!("\"{}\" is now active.", plan.profile_name)
    } else {
        let back = backup_profile.as_ref().map(|n| format!(" The earlier set was saved as \"{n}\"; switching to it puts things back.")).unwrap_or_default();
        format!("Switching to \"{}\" stopped part-way. Finished steps stay finished and the failed step was rolled back by the installer.{back}", plan.profile_name)
    };
    ApplyResult { completed, steps, backup_profile, message }
}
