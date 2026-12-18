//! Mod profiles: named sets of library mods for one game ("Vanilla", "Police pack", ...).
//!
//! Profile records and switch planning. Switching itself is `switch.rs`: a transaction over the same install and uninstall engine,
//! with a recorded previous state, full rollback on failure, verification, and recovery after a crash.
use mf_core::{ids::new_id, time, Error, Result};
use mf_db::{Db, ModProfile, ModProfileItem};
use serde::Serialize;
use std::collections::HashSet;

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
    /// Pre-flight results (game not running, permissions, disk space, dependencies, conflicts). Empty for the basic plan.
    pub checks: Vec<Check>,
    pub required_bytes: u64,
    pub free_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub name: String,
    pub ok: bool,
    pub detail: String,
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
    Ok(ApplyPlan { id: new_id(), profile_id: p.id, profile_name: p.name, game_id: p.game_id, steps, missing, unchanged, blockers, checks: vec![], required_bytes: 0, free_bytes: None })
}
