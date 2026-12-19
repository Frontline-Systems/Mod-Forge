//! Smart Mod Installer and Repair Centre commands. Previews are stored here and executed by id,
//! so the UI can only run exactly what it was shown. Everything is checked again at execution time.

use crate::state::AppState;
use crate::studio::{blocking, progress_to, valid_installation};
use mf_core::Error;
use mf_db::{ModDependency, ModPackage, ModRecord, ModUpdateRecord, RepairLogRecord};
use mf_installer::compat::Compat;
use mf_installer::conflicts::Conflict;
use mf_installer::deps::{self, DepStatus};
use mf_installer::install::{self, Preflight};
use mf_installer::package::{Limits, PackageReport};
use mf_installer::repair::{self, RepairReport, RepairView};
use mf_installer::update::{self, SwapResult, UpdateOffer, UpdatePreview};
use mf_installer::import;
use mf_studio::journal::RevertReport;
use mf_studio::mods::{InstallResult, UninstallPlan};
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, State};

type CmdResult<T> = Result<T, Error>;

fn lock_err<T>(_: T) -> Error {
    Error::Other("internal lock error".into())
}

fn staging_root(st: &AppState) -> PathBuf {
    st.0.paths.data_dir.join("staging")
}

#[tauri::command]
pub async fn pkg_inspect(source: String) -> CmdResult<PackageReport> {
    blocking(move || import::inspect(&PathBuf::from(source))).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedView {
    record: ModRecord,
    report: PackageReport,
}

#[tauri::command]
pub async fn pkg_import(app: AppHandle, state: State<'_, AppState>, installation_id: i64, source: String) -> CmdResult<ImportedView> {
    let st = state.inner().clone();
    blocking(move || {
        let (inst, _) = valid_installation(&st, installation_id)?;
        let mut cb = progress_to(&app);
        let r = import::import_package(&st.0.db, &PathBuf::from(&source), &inst.game_id, &st.0.library_root(), &staging_root(&st), &Limits::default(), &mut cb)?;
        st.0.activity("info", "installer", &format!("Imported \"{}\" ({} files, {} warning(s))", r.record.name, r.record.file_count, r.report.warnings.len()));
        Ok(ImportedView { record: r.record, report: r.report })
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModDetails {
    record: ModRecord,
    package: Option<ModPackage>,
    dependencies: Vec<ModDependency>,
    dep_status: Vec<DepStatus>,
    compat: Compat,
    needed_by: Vec<String>,
    installed_files: Vec<InstalledFile>,
    installed_file_count: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledFile {
    rel: String,
    size: i64,
    state: String,
}

#[tauri::command]
pub async fn mod_details(state: State<'_, AppState>, mod_id: String, installation_id: i64) -> CmdResult<ModDetails> {
    let st = state.inner().clone();
    blocking(move || {
        let (inst, _) = valid_installation(&st, installation_id)?;
        let db = &st.0.db;
        let files = db.managed_for_owner(mf_studio::mods::OWNER_KIND, &mod_id)?;
        Ok(ModDetails {
            record: db.get_mod(&mod_id)?,
            package: db.get_mod_package(&mod_id)?,
            dependencies: db.mod_dependencies(&mod_id)?,
            dep_status: deps::check(db, &mod_id)?,
            compat: mf_installer::compat::check(db, &mod_id, &inst.game_id)?,
            needed_by: deps::dependents(db, &mod_id)?.into_iter().map(|m| m.name).collect(),
            installed_file_count: files.len(),
            installed_files: files.into_iter().take(200).map(|f| InstalledFile { rel: f.rel, size: f.size, state: f.state }).collect(),
        })
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreflightView {
    #[serde(flatten)]
    pre: Preflight,
    plan_id: Option<String>,
}

#[tauri::command]
pub async fn smart_preflight(state: State<'_, AppState>, mod_id: String, installation_id: i64) -> CmdResult<PreflightView> {
    let st = state.inner().clone();
    blocking(move || {
        let (inst, dir) = valid_installation(&st, installation_id)?;
        let (pre, plan) = install::preflight(&st.0.db, &mod_id, &inst.game_id, &dir)?;
        let mut plan_id = None;
        if let (Some(p), true) = (plan, pre.can_install) {
            let mut plans = st.0.studio_plans.lock().map_err(lock_err)?;
            if plans.install.len() >= 20 {
                plans.install.clear();
            }
            plan_id = Some(p.id.clone());
            plans.install.insert(p.id.clone(), p);
        }
        Ok(PreflightView { pre, plan_id })
    })
    .await
}

#[tauri::command]
pub async fn smart_install(app: AppHandle, state: State<'_, AppState>, plan_id: String, confirmed: bool) -> CmdResult<InstallResult> {
    if !confirmed {
        return Err(Error::Blocked("Installing a mod needs explicit confirmation".into()));
    }
    let st = state.inner().clone();
    let plan = st.0.studio_plans.lock().map_err(lock_err)?.install.remove(&plan_id).ok_or_else(|| Error::NotFound("That preview has expired. Preview it again.".into()))?;
    let (mod_id, game_id, mods_dir) = (plan.mod_id.clone(), plan.game_id.clone(), plan.mods_dir.clone());
    let (st2, app2) = (st.clone(), app.clone());
    let first = blocking(move || {
        let mut cb = progress_to(&app2);
        match install::install(&st2.0.db, &plan, &st2.0.backup_root(), true, &mut cb) {
            Ok(r) => {
                st2.0.activity("info", "installer", &format!("Installed \"{}\": {} created, {} replaced", plan.mod_name, r.created, r.replaced));
                Ok(r)
            }
            Err(e) => {
                st2.0.activity("error", "installer", &format!("Installing \"{}\" failed: {e}", plan.mod_name));
                Err(e)
            }
        }
    })
    .await;
    if matches!(&first, Err(e) if mf_core::elevate::is_permission_denied(e)) {
        let installation_id = installation_for_mods_dir(&st, &game_id, &mods_dir)?;
        return crate::elevate::retry(&app, &st, mf_core::elevate::Op::ModInstall { mod_id, installation_id }, first).await;
    }
    first
}

/// The registered installation whose mods folder is `mods_dir`. The elevated helper is told an id, never a path.
fn installation_for_mods_dir(st: &AppState, game_id: &str, mods_dir: &std::path::Path) -> CmdResult<i64> {
    let canon = |p: &std::path::Path| mf_core::safety::canonical(p).map(|c| c.join("mods"));
    let want = mf_core::safety::canonical(mods_dir.parent().unwrap_or(mods_dir)).map(|c| c.join("mods")).ok();
    for i in st.0.db.list_installations()? {
        if i.game_id == game_id && i.validated && want.is_some() && canon(std::path::Path::new(&i.path)).ok() == want { return Ok(i.id); }
    }
    Err(Error::NotFound("ModForge could not match this operation to a registered game folder, so it will not ask for administrator permission.".into()))
}

/// What the elevated helper runs for each installer operation: the same engine calls, re-planned from ids.
pub(crate) fn exec_mod_install(st: &AppState, mod_id: &str, installation_id: i64) -> CmdResult<InstallResult> {
    let (inst, dir) = valid_installation(st, installation_id)?;
    let (pre, plan) = install::preflight(&st.0.db, mod_id, &inst.game_id, &dir)?;
    let plan = match (plan, pre.can_install) { (Some(p), true) => p, _ => return Err(Error::Blocked("This mod can no longer be installed as previewed. Preview it again.".into())) };
    let r = install::install(&st.0.db, &plan, &st.0.backup_root(), true, &mut |_| {})?;
    st.0.activity("info", "installer", &format!("Installed \"{}\" with administrator permission: {} created, {} replaced", plan.mod_name, r.created, r.replaced));
    Ok(r)
}
pub(crate) fn exec_mod_uninstall(st: &AppState, mod_id: &str) -> CmdResult<RevertReport> {
    let plan = mf_studio::mods::plan_uninstall(&st.0.db, mod_id)?;
    let r = install::uninstall(&st.0.db, &plan, true)?;
    st.0.activity(if r.failed.is_empty() { "info" } else { "warn" }, "installer", &format!("Uninstalled \"{}\" with administrator permission: {}", plan.mod_name, r.summary()));
    Ok(r)
}
pub(crate) fn exec_mod_update(st: &AppState, installation_id: i64, from_id: &str, to_id: &str, kind: &str) -> CmdResult<serde_json::Value> {
    if kind != "update" && kind != "restore_previous" { return Err(Error::Invalid("Unknown update kind".into())); }
    let (_, dir) = valid_installation(st, installation_id)?;
    let r = update::swap(&st.0.db, from_id, to_id, kind, &dir, &st.0.backup_root(), true, &mut |_| {})?;
    st.0.activity(if r.outcome == "completed" { "info" } else { "warn" }, "installer", &r.message);
    serde_json::to_value(r).map_err(|e| Error::Other(e.to_string()))
}
pub(crate) fn exec_repair(st: &AppState, mod_id: &str) -> CmdResult<String> {
    let plan = repair::plan_repair(&st.0.db, mod_id)?;
    let r = repair::execute_repair(&st.0.db, &plan, &st.0.backup_root(), true, &mut |_| {});
    match &r {
        Ok(m) => st.0.activity("info", "repair", &format!("Repaired \"{}\" with administrator permission: {m}", plan.mod_name)),
        Err(e) => st.0.activity("error", "repair", &format!("Repairing \"{}\" failed: {e}", plan.mod_name)),
    }
    r
}
pub(crate) fn exec_recover(st: &AppState, installation_id: i64) -> CmdResult<Vec<String>> {
    let (inst, dir) = valid_installation(st, installation_id)?;
    let r = repair::recover_interrupted(&st.0.db, &inst.game_id, &mf_core::safety::canonical(&dir)?.join("mods"))?;
    st.0.activity("info", "repair", &format!("Recovered {} interrupted operation(s)", r.len()));
    Ok(r)
}
pub(crate) fn exec_profile_apply(st: &AppState, installation_id: i64, profile_id: &str) -> CmdResult<SwitchResult> {
    let (inst, dir) = valid_installation(st, installation_id)?;
    let (running, _) = game_running(&inst.game_id);
    let backup = st.0.backup_root();
    let env = switch::Env { game_dir: &dir, backup_root: &backup, game_running: running, free_space: None };
    let plan = switch::plan(&st.0.db, profile_id, &env)?;
    if !plan.blockers.is_empty() { return Err(Error::Blocked(plan.blockers.join(" "))); }
    let r = switch::apply(&st.0.db, &plan, &env, true, &mut |_| {})?;
    st.0.activity(if r.completed { "info" } else { "warn" }, "installer", &r.message);
    Ok(r)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UninstallView {
    plan: UninstallPlan,
    needed_by: Vec<String>,
}

#[tauri::command]
pub async fn smart_uninstall_plan(state: State<'_, AppState>, mod_id: String) -> CmdResult<UninstallView> {
    let st = state.inner().clone();
    blocking(move || {
        let (plan, needed_by) = install::plan_safe_uninstall(&st.0.db, &mod_id)?;
        let mut plans = st.0.studio_plans.lock().map_err(lock_err)?;
        if plans.uninstall.len() >= 20 {
            plans.uninstall.clear();
        }
        plans.uninstall.insert(plan.id.clone(), plan.clone());
        Ok(UninstallView { plan, needed_by })
    })
    .await
}

#[tauri::command]
pub async fn smart_uninstall_execute(app: AppHandle, state: State<'_, AppState>, plan_id: String, confirmed: bool) -> CmdResult<RevertReport> {
    if !confirmed {
        return Err(Error::Blocked("Uninstalling a mod needs explicit confirmation".into()));
    }
    let st = state.inner().clone();
    let plan = st.0.studio_plans.lock().map_err(lock_err)?.uninstall.remove(&plan_id).ok_or_else(|| Error::NotFound("That preview has expired. Preview it again.".into()))?;
    let mod_id = plan.mod_id.clone();
    let st2 = st.clone();
    let first = blocking(move || {
        let r = install::uninstall(&st2.0.db, &plan, true)?;
        st2.0.activity(if r.failed.is_empty() { "info" } else { "warn" }, "installer", &format!("Uninstalled \"{}\": {}", plan.mod_name, r.summary()));
        Ok(r)
    })
    .await;
    crate::elevate::retry(&app, &st, mf_core::elevate::Op::ModUninstall { mod_id }, first).await
}

#[tauri::command]
pub async fn conflicts_scan(state: State<'_, AppState>, installation_id: i64) -> CmdResult<Vec<Conflict>> {
    let st = state.inner().clone();
    blocking(move || {
        let (inst, _) = valid_installation(&st, installation_id)?;
        mf_installer::conflicts::scan(&st.0.db, Some(&inst.game_id))
    })
    .await
}

#[tauri::command]
pub async fn updates_find(state: State<'_, AppState>, installation_id: i64) -> CmdResult<Vec<UpdateOffer>> {
    let st = state.inner().clone();
    blocking(move || {
        let (inst, _) = valid_installation(&st, installation_id)?;
        update::find(&st.0.db, &inst.game_id)
    })
    .await
}

#[tauri::command]
pub async fn mod_versions(state: State<'_, AppState>, mod_id: String) -> CmdResult<Vec<ModRecord>> {
    let st = state.inner().clone();
    blocking(move || update::previous_versions(&st.0.db, &mod_id)).await
}

#[tauri::command]
pub async fn update_preview(state: State<'_, AppState>, from_id: String, to_id: String) -> CmdResult<UpdatePreview> {
    let st = state.inner().clone();
    blocking(move || update::preview(&st.0.db, &from_id, &to_id)).await
}

/// `kind` is "update" or "restore_previous".
#[tauri::command]
pub async fn update_apply(app: AppHandle, state: State<'_, AppState>, installation_id: i64, from_id: String, to_id: String, kind: String, confirmed: bool) -> CmdResult<SwapResult> {
    if !confirmed {
        return Err(Error::Blocked("Updating a mod needs explicit confirmation".into()));
    }
    if kind != "update" && kind != "restore_previous" {
        return Err(Error::Invalid("Unknown update kind".into()));
    }
    let st = state.inner().clone();
    let (st2, app2, f2, t2, k2) = (st.clone(), app.clone(), from_id.clone(), to_id.clone(), kind.clone());
    let first = blocking(move || {
        let (_, dir) = valid_installation(&st2, installation_id)?;
        let mut cb = progress_to(&app2);
        let r = update::swap(&st2.0.db, &f2, &t2, &k2, &dir, &st2.0.backup_root(), true, &mut cb)?;
        st2.0.activity(if r.outcome == "completed" { "info" } else { "warn" }, "installer", &r.message);
        Ok(r)
    })
    .await;
    // SwapResult borrows a static word for its outcome, so it travels as plain JSON and is rebuilt here.
    let first = first.and_then(|r| serde_json::to_value(r).map_err(|e| Error::Other(e.to_string())));
    let v = crate::elevate::retry(&app, &st, mf_core::elevate::Op::ModUpdate { installation_id, from_id, to_id, kind }, first).await?;
    swap_from_json(&v)
}

fn swap_from_json(v: &serde_json::Value) -> CmdResult<SwapResult> {
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(|x| x.to_string());
    Ok(SwapResult { outcome: if s("outcome").as_deref() == Some("completed") { "completed" } else { "rolled-back" }, message: s("message").unwrap_or_default(), operation_id: s("operationId") })
}

#[tauri::command]
pub fn updates_log(state: State<'_, AppState>) -> CmdResult<Vec<ModUpdateRecord>> {
    state.0.db.list_mod_updates(100)
}

// ------------------------------------------------------------ Repair Centre

#[tauri::command]
pub async fn repair_scan(state: State<'_, AppState>, installation_id: i64) -> CmdResult<RepairReport> {
    let st = state.inner().clone();
    blocking(move || {
        let (inst, dir) = valid_installation(&st, installation_id)?;
        repair::scan(&st.0.db, &inst.game_id, Some(&dir))
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepairPreview {
    plan_id: String,
    #[serde(flatten)]
    view: RepairView,
}

#[tauri::command]
pub async fn repair_plan(state: State<'_, AppState>, mod_id: String) -> CmdResult<RepairPreview> {
    let st = state.inner().clone();
    blocking(move || {
        let plan = repair::plan_repair(&st.0.db, &mod_id)?;
        let view = plan.view();
        let plan_id = plan.id.clone();
        let mut plans = st.0.studio_plans.lock().map_err(lock_err)?;
        if plans.repair.len() >= 20 {
            plans.repair.clear();
        }
        plans.repair.insert(plan.id.clone(), plan);
        Ok(RepairPreview { plan_id, view })
    })
    .await
}

#[tauri::command]
pub async fn repair_execute(app: AppHandle, state: State<'_, AppState>, plan_id: String, confirmed: bool) -> CmdResult<String> {
    if !confirmed {
        return Err(Error::Blocked("Repairing a mod needs explicit confirmation".into()));
    }
    let st = state.inner().clone();
    let plan = st.0.studio_plans.lock().map_err(lock_err)?.repair.remove(&plan_id).ok_or_else(|| Error::NotFound("That preview has expired. Preview it again.".into()))?;
    let mod_id = plan.mod_id.clone();
    let (st2, app2) = (st.clone(), app.clone());
    let first = blocking(move || {
        let mut cb = progress_to(&app2);
        let r = repair::execute_repair(&st2.0.db, &plan, &st2.0.backup_root(), true, &mut cb);
        match &r {
            Ok(m) => st2.0.activity("info", "repair", &format!("Repaired \"{}\": {m}", plan.mod_name)),
            Err(e) => st2.0.activity("error", "repair", &format!("Repairing \"{}\" failed: {e}", plan.mod_name)),
        }
        r
    })
    .await;
    crate::elevate::retry(&app, &st, mf_core::elevate::Op::RepairExecute { mod_id }, first).await
}

/// Roll back every interrupted operation on this installation.
#[tauri::command]
pub async fn repair_recover(app: AppHandle, state: State<'_, AppState>, installation_id: i64, confirmed: bool) -> CmdResult<Vec<String>> {
    if !confirmed {
        return Err(Error::Blocked("Recovery needs explicit confirmation".into()));
    }
    let st = state.inner().clone();
    let st2 = st.clone();
    let first = blocking(move || exec_recover(&st2, installation_id)).await;
    crate::elevate::retry(&app, &st, mf_core::elevate::Op::RepairRecover { installation_id }, first).await
}

#[tauri::command]
pub async fn repair_revalidate(state: State<'_, AppState>, installation_id: i64) -> CmdResult<Vec<String>> {
    let st = state.inner().clone();
    blocking(move || {
        let (inst, _) = valid_installation(&st, installation_id)?;
        repair::revalidate(&st.0.db, &inst.game_id)
    })
    .await
}

#[tauri::command]
pub fn repair_log(state: State<'_, AppState>) -> CmdResult<Vec<RepairLogRecord>> {
    state.0.db.list_repair_log(100)
}

// ------------------------------------------------ placement suggestions, manual placement, adapters

#[tauri::command]
pub async fn pkg_suggest(state: State<'_, AppState>, installation_id: i64, source: String) -> CmdResult<mf_installer::suggest::Suggestion> {
    let st = state.inner().clone();
    blocking(move || {
        let inst = st.0.db.get_installation(installation_id)?;
        let report = import::inspect(&PathBuf::from(source))?;
        Ok(mf_installer::suggest::suggest(&report, &inst.game_id))
    })
    .await
}

#[tauri::command]
pub async fn pkg_import_at(app: AppHandle, state: State<'_, AppState>, installation_id: i64, source: String, dest_prefix: String) -> CmdResult<ImportedView> {
    let st = state.inner().clone();
    blocking(move || {
        let (inst, _) = valid_installation(&st, installation_id)?;
        let mut cb = progress_to(&app);
        let r = import::import_package_at(&st.0.db, &PathBuf::from(&source), &inst.game_id, &st.0.library_root(), &staging_root(&st), &Limits::default(), Some(&dest_prefix), &mut cb)?;
        st.0.activity("info", "installer", &format!("Imported \"{}\" with manual placement under {} ({} files)", r.record.name, dest_prefix, r.record.file_count));
        Ok(ImportedView { record: r.record, report: r.report })
    })
    .await
}

#[tauri::command]
pub fn game_adapters() -> Vec<mf_installer::adapters::AdapterInfo> {
    mf_installer::adapters::adapters()
}

// ------------------------------------------------ mod profiles

use mf_installer::profiles::{self, ApplyPlan, ProfileView};
use mf_installer::switch::{self, SwitchResult};

#[tauri::command]
pub async fn mod_profiles_list(state: State<'_, AppState>, installation_id: i64) -> CmdResult<Vec<ProfileView>> {
    let st = state.inner().clone();
    blocking(move || {
        let inst = st.0.db.get_installation(installation_id)?;
        profiles::list(&st.0.db, &inst.game_id)
    })
    .await
}

#[tauri::command]
pub async fn mod_profile_create(state: State<'_, AppState>, installation_id: i64, name: String, note: String, mod_ids: Vec<String>, from_installed: bool) -> CmdResult<()> {
    let st = state.inner().clone();
    blocking(move || {
        let inst = st.0.db.get_installation(installation_id)?;
        if from_installed {
            profiles::snapshot(&st.0.db, &inst.game_id, &name)?;
        } else {
            profiles::create(&st.0.db, &inst.game_id, &name, &note, &mod_ids)?;
        }
        st.0.activity("info", "installer", &format!("Created mod profile \"{}\"", name.trim()));
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn mod_profile_edit(state: State<'_, AppState>, profile_id: String, name: String, note: String, mod_ids: Vec<String>) -> CmdResult<()> {
    let st = state.inner().clone();
    blocking(move || {
        let n = name.trim();
        if n.is_empty() || n.chars().count() > 60 {
            return Err(Error::Invalid("A profile needs a name of 1 to 60 characters".into()));
        }
        st.0.db.rename_mod_profile(&profile_id, n, note.trim())?;
        profiles::set_members(&st.0.db, &profile_id, &mod_ids)
    })
    .await
}

#[tauri::command]
pub async fn mod_profile_delete(state: State<'_, AppState>, profile_id: String) -> CmdResult<()> {
    let st = state.inner().clone();
    // Deleting a profile never touches installed mods; it only forgets the saved set.
    blocking(move || st.0.db.delete_mod_profile(&profile_id)).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyPreview {
    plan_id: String,
    #[serde(flatten)]
    plan: ApplyPlan,
}

/// Is the game running? `Some(true)` blocks a switch. `None` means this machine cannot tell: that is reported, not treated as "not running".
fn game_running(game_id: &str) -> (bool, Option<String>) {
    match mf_manage::launch::running_game_processes(game_id) {
        Some(v) if !v.is_empty() => (true, Some(format!("Running: {}", v.join(", ")))),
        Some(_) => (false, None),
        None => (false, Some("ModForge cannot check for the game process on this system.".into())),
    }
}

#[tauri::command]
pub async fn mod_profile_plan(state: State<'_, AppState>, installation_id: i64, profile_id: String) -> CmdResult<ApplyPreview> {
    let st = state.inner().clone();
    blocking(move || {
        let (inst, dir) = valid_installation(&st, installation_id)?;
        let (running, _) = game_running(&inst.game_id);
        let backup = st.0.backup_root();
        let env = switch::Env { game_dir: &dir, backup_root: &backup, game_running: running, free_space: None };
        let plan = switch::plan(&st.0.db, &profile_id, &env)?;
        let mut plans = st.0.studio_plans.lock().map_err(lock_err)?;
        if plans.profile_apply.len() >= 10 {
            plans.profile_apply.clear();
        }
        plans.profile_apply.insert(plan.id.clone(), plan.clone());
        Ok(ApplyPreview { plan_id: plan.id.clone(), plan })
    })
    .await
}

#[tauri::command]
pub async fn mod_profile_apply(app: AppHandle, state: State<'_, AppState>, installation_id: i64, plan_id: String, confirmed: bool) -> CmdResult<SwitchResult> {
    if !confirmed {
        return Err(Error::Blocked("Switching profile needs explicit confirmation".into()));
    }
    let st = state.inner().clone();
    let plan = st.0.studio_plans.lock().map_err(lock_err)?.profile_apply.remove(&plan_id).ok_or_else(|| Error::NotFound("That preview has expired. Preview it again.".into()))?;
    let profile_id = plan.profile_id.clone();
    let (st2, app2) = (st.clone(), app.clone());
    let first = blocking(move || {
        let (inst, dir) = valid_installation(&st2, installation_id)?;
        if inst.game_id != plan.game_id {
            return Err(Error::Blocked("That profile is for a different game".into()));
        }
        let (running, _) = game_running(&inst.game_id);
        let backup = st2.0.backup_root();
        let env = switch::Env { game_dir: &dir, backup_root: &backup, game_running: running, free_space: None };
        let mut cb = progress_to(&app2);
        let r = switch::apply(&st2.0.db, &plan, &env, true, &mut cb)?;
        st2.0.activity(if r.completed { "info" } else { "warn" }, "installer", &r.message);
        Ok(r)
    })
    .await;
    crate::elevate::retry(&app, &st, mf_core::elevate::Op::ProfileApply { installation_id, profile_id }, first).await
}

/// Recent profile switches for a game, newest first, with their outcome.
#[tauri::command]
pub async fn profile_txn_list(state: State<'_, AppState>, installation_id: i64) -> CmdResult<Vec<mf_db::ProfileTxn>> {
    let st = state.inner().clone();
    blocking(move || {
        let (inst, _) = valid_installation(&st, installation_id)?;
        st.0.db.list_profile_txns(Some(&inst.game_id), false, 20)
    })
    .await
}

/// Whether the game is running right now, for the UI to show before a switch.
#[tauri::command]
pub async fn game_running_check(state: State<'_, AppState>, installation_id: i64) -> CmdResult<(bool, Option<String>)> {
    let st = state.inner().clone();
    blocking(move || {
        let (inst, _) = valid_installation(&st, installation_id)?;
        Ok(game_running(&inst.game_id))
    })
    .await
}
