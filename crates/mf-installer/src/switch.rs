//! Transactional profile switching.
//!
//! A switch changes many mods, and each one is its own install or uninstall in the engine. This module makes the set behave like one change:
//!
//! 1. **Plan** (read only): the exact steps, then pre-flight checks: game not running, unfinished operations, write permission, free disk
//!    space, dependencies and conflicts across the whole set, and that every mod is still in the library.
//! 2. **Record** the previous state (the exact installed set, and the active profile) in `profile_transactions` BEFORE touching a file.
//! 3. **Apply** through the normal engine, one step at a time. Each step keeps its own safety backup and journal.
//! 4. **Verify** the result: the installed set is exactly the profile's, and every mod's files match what was recorded.
//! 5. On ANY failure, **roll back** to the recorded previous set, then **verify** that too. Recovery that could not be completed is reported
//!    as such, never as success.
//! 6. The recorded active profile changes only after step 4 succeeds.
//! 7. A switch that was running when ModForge stopped is recovered on the next start by the same rollback (`recover_open`).
//!
//! Limits, stated plainly: rollback restores the *set of installed mods* and their files from ModForge's own safety backups and library
//! copies. It cannot restore a file that something outside ModForge changed during the switch, and it cannot undo a power cut that
//! corrupts the disk. If a rollback step fails the transaction is marked `rollback_incomplete` and the failure is listed.
use crate::profiles::{self, ApplyPlan, Check, Step};
use crate::{deps, install, lock, repair};
use mf_core::{ids::new_id, time, Error, Result};
use mf_db::{Db, ProfileTxn};
use mf_studio::mods::InstallAction;
use mf_studio::{space, Progress};
use serde::Serialize;
use std::collections::{BTreeSet, HashSet};
use std::path::Path;

/// Things only the caller can know about the machine. Passing them in keeps this module testable.
pub struct Env<'a> {
    pub game_dir: &'a Path,
    pub backup_root: &'a Path,
    /// The caller checked for the game's processes. `true` blocks the switch.
    pub game_running: bool,
    /// `None` measures the real free space. Tests set a number.
    pub free_space: Option<u64>,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepResult {
    pub kind: String,
    pub name: String,
    /// "done", "failed", "skipped", "rolled_back" or "rollback_failed".
    pub outcome: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchResult {
    pub transaction_id: String,
    /// The whole switch succeeded, was verified, and the active profile changed.
    pub completed: bool,
    pub rolled_back: bool,
    /// When not completed: the previous configuration was put back AND verified.
    pub recovery_complete: bool,
    pub steps: Vec<StepResult>,
    pub verification: Vec<String>,
    pub backup_profile: Option<String>,
    pub message: String,
}

fn step_result(kind: &str, name: &str, outcome: &str, detail: impl Into<String>) -> StepResult {
    StepResult { kind: kind.into(), name: name.into(), outcome: outcome.into(), detail: detail.into() }
}

fn can_write(dir: &Path) -> std::result::Result<(), String> {
    // Test the nearest folder that exists: planning must not create anything.
    let mut d = dir.to_path_buf();
    while !d.exists() {
        if !d.pop() { return Err("no existing parent folder".into()); }
    }
    if !d.is_dir() { return Err(format!("{} is not a folder", d.display())); }
    let probe = d.join(format!(".modforge-write-test-{}", std::process::id()));
    std::fs::write(&probe, b"x").map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&probe);
    Ok(())
}

fn installed_ids(db: &Db, game_id: &str) -> Result<BTreeSet<String>> {
    Ok(db.list_mods()?.into_iter().filter(|m| m.game_id == game_id && m.installed).map(|m| m.id).collect())
}

/// The complete plan with every pre-flight check. Changes nothing.
pub fn plan(db: &Db, profile_id: &str, env: &Env) -> Result<ApplyPlan> {
    let mut p = profiles::plan_apply(db, profile_id)?;
    let has_steps = !p.steps.is_empty();
    fn add(p: &mut ApplyPlan, name: &str, ok: bool, detail: String, blocks: bool) {
        if !ok && blocks { p.blockers.push(format!("{name}: {detail}")); }
        p.checks.push(Check { name: name.into(), ok, detail });
    }

    add(&mut p, "Game is not running", !env.game_running, if env.game_running { "The game is running. Close it before switching profile.".into() } else { "No game process found.".into() }, true);
    let unfinished = db.operations_by_status(&["interrupted", "running"], 50)?.iter().any(|o| o.game_id == p.game_id);
    // plan_apply already adds this as a blocker; record it as a check without duplicating the blocker.
    p.checks.push(Check { name: "No unfinished operations".into(), ok: !unfinished, detail: if unfinished { "An earlier operation did not finish. Roll it back first.".into() } else { "Nothing is waiting for recovery.".into() } });
    let open_txn = db.list_profile_txns(Some(&p.game_id), true, 5)?;
    add(&mut p, "No switch in progress", open_txn.is_empty(), "A profile switch did not finish. It is recovered when ModForge starts; restart ModForge.".into(), true);

    // Permissions: the game's mods folder and the backup location must accept writes.
    let mods_dir = env.game_dir.join("mods");
    let w1 = can_write(&mods_dir);
    // A protected folder is not a failure: Windows asks for permission when the switch is approved (see mf_core::elevate).
    let protected = w1.as_ref().err().map(|e| mf_core::elevate::is_permission_denied(&mf_core::Error::Other(e.clone()))).unwrap_or(false);
    if protected { p.checks.push(Check { name: "Can write to the mods folder".into(), ok: true, detail: "Protected folder: Windows will ask for your permission when you approve.".into() }); }
    else { add(&mut p, "Can write to the mods folder", w1.is_ok(), w1.err().map(|e| format!("{} is not writable: {e}", mods_dir.display())).unwrap_or_else(|| "Writable.".into()), has_steps); }
    let w2 = can_write(env.backup_root);
    add(&mut p, "Can write to the backup location", w2.is_ok(), w2.err().map(|e| format!("{} is not writable: {e}", env.backup_root.display())).unwrap_or_else(|| "Writable.".into()), has_steps);

    // Dependencies and conflicts across the whole target set, then disk space.
    let installing: HashSet<String> = p.steps.iter().filter(|s| s.kind == "install").map(|s| s.mod_id.clone()).collect();
    let uninstalling: HashSet<String> = p.steps.iter().filter(|s| s.kind == "uninstall").map(|s| s.mod_id.clone()).collect();
    let kept: HashSet<String> = installed_ids(db, &p.game_id)?.into_iter().filter(|i| !uninstalling.contains(i)).collect();
    let (mut create_bytes, mut replace_bytes) = (0u64, 0u64);
    let mut set_problems: Vec<String> = Vec::new();
    for s in p.steps.iter().filter(|s| s.kind == "install") {
        let Ok((pre, _)) = install::preflight(db, &s.mod_id, &p.game_id, env.game_dir) else { continue };
        if pre.compat.verdict == "blocked" { set_problems.push(format!("{} is not compatible with this game.", s.name)); }
        for d in pre.deps.iter().filter(|d| d.blocks()) {
            let provided = d.found.as_ref().map(|f| installing.contains(&f.id) || kept.contains(&f.id)).unwrap_or(false);
            if !provided { set_problems.push(format!("{} needs {}, which is neither installed nor part of this profile.", s.name, d.name)); }
        }
        if let Some(v) = &pre.install {
            for i in &v.items {
                match i.action { InstallAction::Create => create_bytes += i.size, InstallAction::Replace => { create_bytes += i.size; replace_bytes += i.size; } _ => {} }
            }
        }
    }
    // Conflicts inside the FINAL set (kept + newly installed), including between two mods that are both about to be installed.
    {
        let final_set: HashSet<&String> = installing.iter().chain(kept.iter()).collect();
        for c in crate::conflicts::scan(db, Some(&p.game_id))?.into_iter().filter(|c| c.kind == "same-file") {
            let inside: Vec<_> = c.mods.iter().filter(|m| final_set.contains(&m.id)).collect();
            if inside.len() >= 2 && inside.iter().any(|m| installing.contains(&m.id)) { set_problems.push(c.title.clone()); }
        }
    }
    for s in p.steps.iter().filter(|s| s.kind == "uninstall") {
        let needed: Vec<String> = deps::dependents(db, &s.mod_id)?.into_iter().filter(|m| !uninstalling.contains(&m.id)).map(|m| m.name).collect();
        if !needed.is_empty() { set_problems.push(format!("{} cannot be removed: {} needs it and stays installed.", s.name, needed.join(", "))); }
    }
    set_problems.sort();
    set_problems.dedup();
    let ok = set_problems.is_empty();
    add(&mut p, "Dependencies and conflicts across the whole set", ok, if ok { "No problems found for the final set.".into() } else { set_problems.join(" ") }, true);

    let free = env.free_space.or_else(|| space::available(env.game_dir));
    let need = create_bytes + create_bytes / 20 + 1_048_576; // 5% and 1 MiB headroom
    p.required_bytes = create_bytes;
    p.free_bytes = free;
    let enough = free.map(|f| f >= need).unwrap_or(true);
    add(&mut p, "Enough disk space", enough, match free { Some(f) if f < need => format!("About {} bytes are needed (new files plus headroom) but {f} are free.", need), Some(f) => format!("About {need} bytes needed, {f} free."), None => "Free space could not be measured. Not blocking.".into() }, true);
    let bfree = env.free_space.or_else(|| space::available(env.backup_root));
    let benough = bfree.map(|f| f >= replace_bytes + 1_048_576).unwrap_or(true);
    add(&mut p, "Enough space for safety backups", benough, if benough { "Backup location has room for replaced files.".into() } else { "The backup location does not have room for the files that will be replaced.".into() }, true);

    p.blockers.dedup();
    Ok(p)
}

fn steps_json(results: &[StepResult]) -> String { serde_json::to_string(results).unwrap_or_else(|_| "[]".into()) }

/// Run the plan's steps. Returns Err(message) at the first failure; `results` holds what happened so far.
fn run_steps(db: &Db, plan: &ApplyPlan, env: &Env, progress: &mut dyn FnMut(&Progress), results: &mut Vec<StepResult>, txn: &str) -> std::result::Result<(), String> {
    let save = |r: &[StepResult]| { let _ = db.update_profile_txn(txn, "running", &steps_json(r), "", None); };
    let (ups, installs): (Vec<&Step>, Vec<&Step>) = plan.steps.iter().partition(|s| s.kind == "uninstall");
    for (i, s) in ups.iter().enumerate() {
        let r = install::plan_safe_uninstall(db, &s.mod_id).map_err(|e| e.to_string()).and_then(|(p, needed_by)| {
            // Mods that need this one and are also being removed have already gone (they come earlier in plan order only if sorted); re-check live.
            if !needed_by.is_empty() { return Err(format!("Needed by {}", needed_by.join(", "))); }
            install::uninstall(db, &p, true).map(|_| ()).map_err(|e| e.to_string())
        });
        match r {
            Ok(()) => { results.push(step_result("uninstall", &s.name, "done", "Removed; original files restored.")); save(results); }
            Err(e) => {
                results.push(step_result("uninstall", &s.name, "failed", e.clone()));
                for rest in ups[i + 1..].iter().chain(installs.iter()) { results.push(step_result(&rest.kind, &rest.name, "skipped", "Not attempted because an earlier step failed.")); }
                return Err(format!("Could not uninstall {}: {e}", s.name));
            }
        }
    }
    let mut pending: Vec<&Step> = installs;
    while !pending.is_empty() {
        let (mut next, mut progressed, mut errs) = (Vec::new(), false, Vec::new());
        for s in pending {
            let attempt = install::preflight(db, &s.mod_id, &plan.game_id, env.game_dir).map_err(|e| e.to_string()).and_then(|(pre, p)| match (pre.can_install, p) {
                (true, Some(p)) => install::install(db, &p, env.backup_root, true, progress).map(|_| ()).map_err(|e| e.to_string()),
                _ => Err(pre.blockers.first().cloned().unwrap_or_else(|| "It cannot be installed".into())),
            });
            match attempt {
                Ok(()) => { progressed = true; results.push(step_result("install", &s.name, "done", "Installed and verified.")); save(results); }
                Err(e) => { errs.push((s.name.clone(), e)); next.push(s); }
            }
        }
        if !progressed {
            for (n, e) in &errs { results.push(step_result("install", n, "failed", e.clone())); }
            let first = errs.first().map(|(n, e)| format!("Could not install {n}: {e}")).unwrap_or_default();
            return Err(first);
        }
        pending = next;
    }
    Ok(())
}

/// Every installed mod matches `expected` exactly and its files match what was recorded. Empty list means verified.
pub fn verify_set(db: &Db, game_id: &str, expected: &BTreeSet<String>) -> Result<Vec<String>> {
    let mut problems = Vec::new();
    let now = installed_ids(db, game_id)?;
    for id in now.difference(expected) { problems.push(format!("{} is installed but should not be", name_of(db, id))); }
    for id in expected.difference(&now) { problems.push(format!("{} should be installed but is not", name_of(db, id))); }
    for id in now.intersection(expected) {
        let rec = db.get_mod(id)?;
        let h = repair::health(db, &rec)?;
        if h.state != "healthy" { problems.push(format!("{} is {}: {} file(s) missing, {} changed", rec.name, h.state, h.missing.len(), h.modified.len())); }
    }
    Ok(problems)
}

fn name_of(db: &Db, id: &str) -> String { db.get_mod(id).map(|m| m.name).unwrap_or_else(|_| id.to_string()) }

/// Put the installed set back to `previous`. Idempotent: it looks at what is installed now, not at what it expects to have done, so it is
/// also correct after a crash. Returns step results and any failures.
fn restore_set(db: &Db, game_id: &str, previous: &BTreeSet<String>, env: &Env, progress: &mut dyn FnMut(&Progress)) -> (Vec<StepResult>, Vec<String>) {
    let mut out = Vec::new();
    let mut failures: Vec<String> = Vec::new();
    // Interrupted engine operations first (a crash can leave one half done).
    if let Ok(dir) = mf_core::safety::canonical(env.game_dir) {
        if let Ok(rs) = repair::recover_interrupted(db, game_id, &dir.join("mods")) {
            for r in rs { out.push(step_result("recover", "Interrupted operation", "rolled_back", r)); }
        }
    }
    // 1. Remove what should not be installed. Rounds, so a mod goes after the mods that need it.
    let mut last_errors: Vec<(String, String)> = Vec::new();
    for _ in 0..20 {
        let extras: Vec<String> = installed_ids(db, game_id).unwrap_or_default().difference(previous).cloned().collect();
        if extras.is_empty() { last_errors.clear(); break; }
        last_errors.clear();
        let mut progressed = false;
        for id in &extras {
            let name = name_of(db, id);
            let r = install::plan_safe_uninstall(db, id).map_err(|e| e.to_string()).and_then(|(p, needed_by)| {
                if !needed_by.is_empty() { return Err(format!("needed by {}", needed_by.join(", "))); }
                install::uninstall(db, &p, true).map(|_| ()).map_err(|e| e.to_string())
            });
            match r {
                Ok(()) => { progressed = true; out.push(step_result("uninstall", &name, "rolled_back", "Removed again; originals restored.")); }
                Err(e) => last_errors.push((name, e)),
            }
        }
        if !progressed { break; }
    }
    for (n, e) in last_errors { failures.push(format!("{n}: {e}")); out.push(step_result("uninstall", &n, "rollback_failed", e)); }
    // 2. Reinstall what was installed before.
    let mut pending: Vec<String> = previous.difference(&installed_ids(db, game_id).unwrap_or_default()).cloned().collect();
    let mut last_errors: Vec<(String, String)> = Vec::new();
    for _ in 0..20 {
        if pending.is_empty() { last_errors.clear(); break; }
        last_errors.clear();
        let (mut next, mut progressed) = (Vec::new(), false);
        for id in pending {
            let name = name_of(db, &id);
            let r = install::preflight(db, &id, game_id, env.game_dir).map_err(|e| e.to_string()).and_then(|(pre, p)| match (pre.can_install, p) {
                (true, Some(p)) => install::install(db, &p, env.backup_root, true, progress).map(|_| ()).map_err(|e| e.to_string()),
                _ => Err(pre.blockers.first().cloned().unwrap_or_else(|| "It cannot be installed".into())),
            });
            match r {
                Ok(()) => { progressed = true; out.push(step_result("install", &name, "rolled_back", "Installed again.")); }
                Err(e) => { last_errors.push((name, e)); next.push(id); }
            }
        }
        pending = next;
        if !progressed { break; }
    }
    for (n, e) in last_errors { failures.push(format!("{n}: {e}")); out.push(step_result("install", &n, "rollback_failed", e)); }
    (out, failures)
}

/// Roll back to `previous`, then verify. Returns (recovery_complete, problems).
fn roll_back_and_verify(db: &Db, game_id: &str, previous: &BTreeSet<String>, env: &Env, progress: &mut dyn FnMut(&Progress), results: &mut Vec<StepResult>) -> (bool, Vec<String>) {
    let (steps, mut problems) = restore_set(db, game_id, previous, env, progress);
    results.extend(steps);
    match verify_set(db, game_id, previous) {
        Ok(v) => problems.extend(v),
        Err(e) => problems.push(format!("Verification could not run: {e}")),
    }
    problems.sort();
    problems.dedup();
    (problems.is_empty(), problems)
}

fn trim_automatic(db: &Db, game_id: &str) -> Result<()> {
    let mut autos: Vec<_> = db.list_mod_profiles(game_id)?.into_iter().filter(|p| p.automatic).collect();
    autos.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    for old in autos.into_iter().skip(5) { db.delete_mod_profile(&old.id)?; }
    Ok(())
}

/// Run a previewed switch as one transaction.
pub fn apply(db: &Db, plan_in: &ApplyPlan, env: &Env, confirmed: bool, progress: &mut dyn FnMut(&Progress)) -> Result<SwitchResult> {
    if !confirmed { return Err(Error::Blocked("Switching profile needs explicit confirmation".into())); }
    if let Some(b) = plan_in.blockers.first() { return Err(Error::Blocked(b.clone())); }
    let _txn_lock = lock::acquire(&format!("profile-switch:{}:{}", plan_in.game_id, env.game_dir.to_string_lossy()))?;
    // Re-plan: the machine and the installed set may have changed since the preview.
    let now = plan(db, &plan_in.profile_id, env)?;
    if let Some(b) = now.blockers.first() { return Err(Error::Blocked(b.clone())); }
    if now.steps.len() != plan_in.steps.len() || now.steps.iter().zip(&plan_in.steps).any(|(a, b)| a.mod_id != b.mod_id || a.kind != b.kind) {
        return Err(Error::Blocked("What is installed changed since the preview. Preview the switch again.".into()));
    }
    let prof = db.get_mod_profile(&plan_in.profile_id)?;
    let target: BTreeSet<String> = prof.items.iter().map(|i| i.mod_id.clone()).collect();
    let previous = installed_ids(db, &plan_in.game_id)?;
    let previous_profile = db.get_active_profile(&plan_in.game_id)?;

    // Nothing to do: still verify, so "active" is only ever recorded for a configuration that is really in place.
    let mut backup_profile = None;
    if !previous.is_empty() && !plan_in.steps.is_empty() {
        let name = format!("Before switching to {} ({})", plan_in.profile_name.chars().take(30).collect::<String>(), time::now_iso().chars().take(19).collect::<String>().replace('T', " "));
        if let Ok(p) = profiles::snapshot(db, &plan_in.game_id, &name) { let _ = db.conn_mark_automatic(&p.id); backup_profile = Some(p.name); let _ = trim_automatic(db, &plan_in.game_id); }
    }
    let txn = new_id();
    db.insert_profile_txn(&ProfileTxn {
        id: txn.clone(), game_id: plan_in.game_id.clone(), profile_id: prof.id.clone(), profile_name: prof.name.clone(), previous_profile_id: previous_profile,
        previous_mods: previous.iter().cloned().collect(), target_mods: target.iter().cloned().collect(), state: "running".into(), steps: "[]".into(), detail: String::new(),
        started_at: time::now_iso(), finished_at: None,
    })?;

    let mut results: Vec<StepResult> = Vec::new();
    let outcome = run_steps(db, plan_in, env, progress, &mut results, &txn).and_then(|()| {
        let problems = verify_set(db, &plan_in.game_id, &target).map_err(|e| format!("Verification could not run: {e}"))?;
        if problems.is_empty() { Ok(()) } else { Err(format!("The result did not verify: {}", problems.join("; "))) }
    });

    match outcome {
        Ok(()) => {
            db.mark_mod_profile_applied(&prof.id, &time::now_iso())?;
            db.set_active_profile(&plan_in.game_id, &prof.id, &time::now_iso())?;
            db.update_profile_txn(&txn, "committed", &steps_json(&results), "Verified.", Some(&time::now_iso()))?;
            Ok(SwitchResult { transaction_id: txn, completed: true, rolled_back: false, recovery_complete: true, steps: results,
                verification: vec!["The installed mods match the profile and every file matches what was recorded.".into()], backup_profile,
                message: format!("\"{}\" is now active and verified.", plan_in.profile_name) })
        }
        Err(why) => {
            let (ok, problems) = roll_back_and_verify(db, &plan_in.game_id, &previous, env, progress, &mut results);
            let state = if ok { "rolled_back" } else { "rollback_incomplete" };
            let detail = if ok { format!("{why}. Rolled back and verified.") } else { format!("{why}. ROLLBACK INCOMPLETE: {}", problems.join("; ")) };
            db.update_profile_txn(&txn, state, &steps_json(&results), &detail, Some(&time::now_iso()))?;
            let message = if ok {
                format!("The switch to \"{}\" failed ({why}). Everything was rolled back and the previous configuration was verified. The active profile is unchanged.", plan_in.profile_name)
            } else {
                format!("The switch to \"{}\" failed ({why}) and the rollback could NOT be completed: {}. The active profile was not changed. Use Repair Centre, or switch to the automatic profile saved before this switch.", plan_in.profile_name, problems.join("; "))
            };
            Ok(SwitchResult { transaction_id: txn, completed: false, rolled_back: true, recovery_complete: ok, steps: results, verification: problems, backup_profile, message })
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recovery {
    pub transaction_id: String,
    pub profile_name: String,
    pub complete: bool,
    pub detail: String,
}

/// Run at start-up, after interrupted operations have been flagged. Any switch still marked running was cut short: put the previous
/// set back and verify it. `dir_for` maps a game id to a valid install folder.
pub fn recover_open(db: &Db, backup_root: &Path, dir_for: &dyn Fn(&str) -> Option<std::path::PathBuf>) -> Result<Vec<Recovery>> {
    let mut out = Vec::new();
    for t in db.list_profile_txns(None, true, 50)? {
        let Some(dir) = dir_for(&t.game_id) else {
            let detail = "The game folder could not be found, so the switch could not be recovered. Re-check the folder in the Game Library, then restart ModForge.".to_string();
            // Leave it 'running' so the next start tries again.
            out.push(Recovery { transaction_id: t.id, profile_name: t.profile_name, complete: false, detail });
            continue;
        };
        let env = Env { game_dir: &dir, backup_root, game_running: false, free_space: None };
        let prev: BTreeSet<String> = t.previous_mods.iter().cloned().collect();
        let mut results: Vec<StepResult> = Vec::new();
        let mut noop = |_: &Progress| {};
        let (ok, problems) = roll_back_and_verify(db, &t.game_id, &prev, &env, &mut noop, &mut results);
        let detail = if ok { "ModForge stopped during this switch. On restart it was rolled back and the previous configuration was verified.".to_string() }
            else { format!("ModForge stopped during this switch. The rollback on restart could NOT be completed: {}", problems.join("; ")) };
        db.update_profile_txn(&t.id, if ok { "rolled_back" } else { "rollback_incomplete" }, &steps_json(&results), &detail, Some(&time::now_iso()))?;
        out.push(Recovery { transaction_id: t.id, profile_name: t.profile_name, complete: ok, detail });
    }
    Ok(out)
}
