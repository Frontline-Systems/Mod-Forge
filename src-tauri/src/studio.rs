//! Game File Studio commands. Each is narrow and validated; the UI never gets a
//! general path-in, file-out interface. Installations are referenced by their
//! database id, and every path is resolved against that installation's folder.

use crate::state::AppState;
use mf_backup::Progress;
use mf_core::{Error, safety};
use mf_db::{Installation, ModRecord, Operation};
use mf_games::{adapter_for, GameInfo, Validation};
use mf_studio::capabilities::{self, Capability};
use mf_studio::explorer::{self, FileInfo, Listing, SearchResult};
use mf_studio::journal::{self, RevertReport};
use mf_studio::modsfolder::{self, ExecResult, PlanView, VerifyResult};
use mf_studio::workspace;
use mf_studio::mods::{self, InstallResult, InstallView, UninstallPlan};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, State};

type CmdResult<T> = Result<T, Error>;

pub(crate) async fn blocking<T: Send + 'static>(f: impl FnOnce() -> CmdResult<T> + Send + 'static) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| Error::Other(e.to_string()))?
}

pub(crate) fn progress_to(app: &AppHandle) -> impl FnMut(&Progress) + '_ {
    move |p: &Progress| {
        let _ = app.emit("backup-progress", p);
    }
}

/// The installation and its folder, re-validated right now.
pub(crate) fn installation(st: &AppState, id: i64) -> CmdResult<(Installation, PathBuf, Box<dyn mf_games::GameAdapter>, Validation)> {
    let inst = st.0.db.get_installation(id)?;
    let adapter = adapter_for(&inst.game_id).ok_or_else(|| Error::Invalid("Unknown game".into()))?;
    let dir = PathBuf::from(&inst.path);
    safety::require_clean_absolute(&dir, "The game folder")?;
    if !dir.is_dir() {
        return Err(Error::NotFound("That game folder no longer exists. Re-scan in the Game Library.".into()));
    }
    let v = adapter.validate(&dir);
    Ok((inst, dir, adapter, v))
}

/// Same as `installation` but refuses folders that no longer validate.
pub(crate) fn valid_installation(st: &AppState, id: i64) -> CmdResult<(Installation, PathBuf)> {
    let (inst, dir, adapter, v) = installation(st, id)?;
    if !v.valid {
        return Err(Error::Blocked(format!("That folder no longer looks like {}. Re-check it in the Game Library.", adapter.info().name)));
    }
    Ok((inst, dir))
}

// ---------------------------------------------------------------- context

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioContext {
    installation: Installation,
    game: GameInfo,
    validation: Validation,
    capabilities: Vec<Capability>,
    mods_folder: Option<modsfolder::Status>,
}

#[tauri::command]
pub fn studio_context(state: State<'_, AppState>, installation_id: i64) -> CmdResult<StudioContext> {
    let (inst, dir, adapter, validation) = installation(&state, installation_id)?;
    let caps = capabilities::capabilities(&inst.game_id);
    let mods_folder = if validation.valid && capabilities::enabled(&inst.game_id, capabilities::MODS_FOLDER) {
        Some(modsfolder::status(&state.0.db, &dir)?)
    } else {
        None
    };
    Ok(StudioContext { game: adapter.info(), installation: inst, validation, capabilities: caps, mods_folder })
}

// --------------------------------------------------------------- explorer

fn managed_labels(st: &AppState, game_id: &str) -> CmdResult<HashMap<String, String>> {
    let names: HashMap<String, String> = st.0.db.list_mods()?.into_iter().map(|m| (m.id, m.name)).collect();
    Ok(st
        .0
        .db
        .managed_index(game_id)?
        .into_iter()
        .map(|(path, kind, owner)| {
            let label = if kind == "mods_folder" { "Mods folder copy".to_string() } else { format!("Mod: {}", names.get(&owner).cloned().unwrap_or_else(|| "unknown".into())) };
            (explorer::norm_key(&path), label)
        })
        .collect())
}

#[tauri::command]
pub async fn studio_list_dir(state: State<'_, AppState>, installation_id: i64, rel: String) -> CmdResult<Listing> {
    let st = state.inner().clone();
    blocking(move || {
        let (inst, dir) = valid_installation(&st, installation_id)?;
        let mut l = explorer::list_dir(&dir, &rel)?;
        explorer::tag_managed(&mut l.entries, &managed_labels(&st, &inst.game_id)?);
        Ok(l)
    })
    .await
}

#[tauri::command]
pub async fn studio_search(state: State<'_, AppState>, installation_id: i64, query: String, exts: Vec<String>) -> CmdResult<SearchResult> {
    let st = state.inner().clone();
    blocking(move || {
        let (inst, dir) = valid_installation(&st, installation_id)?;
        let exts: Vec<String> = exts.into_iter().map(|e| e.trim().trim_start_matches('.').to_lowercase()).filter(|e| !e.is_empty()).collect();
        let mut r = explorer::search(&dir, &query, &exts)?;
        explorer::tag_managed(&mut r.entries, &managed_labels(&st, &inst.game_id)?);
        Ok(r)
    })
    .await
}

#[tauri::command]
pub fn studio_file_info(state: State<'_, AppState>, installation_id: i64, rel: String) -> CmdResult<FileInfo> {
    let (inst, dir) = valid_installation(&state, installation_id)?;
    let mut info = explorer::file_info(&dir, &rel)?;
    if info.rpf.is_some() && !capabilities::enabled(&inst.game_id, capabilities::ARCHIVE_HEADER) {
        info.rpf = None;
    }
    explorer::tag_managed(std::slice::from_mut(&mut info.entry), &managed_labels(&state, &inst.game_id)?);
    Ok(info)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HashResult {
    blake3: String,
    size: u64,
}

#[tauri::command]
pub async fn studio_file_hash(state: State<'_, AppState>, installation_id: i64, rel: String) -> CmdResult<HashResult> {
    let st = state.inner().clone();
    blocking(move || {
        let (_, dir) = valid_installation(&st, installation_id)?;
        let (blake3, size) = explorer::file_hash(&dir, &rel)?;
        Ok(HashResult { blake3, size })
    })
    .await
}

#[tauri::command]
pub async fn studio_export_file(state: State<'_, AppState>, installation_id: i64, rel: String, dest_dir: String) -> CmdResult<explorer::Exported> {
    let st = state.inner().clone();
    blocking(move || {
        let (inst, dir) = valid_installation(&st, installation_id)?;
        let r = explorer::export_file(&dir, &rel, &PathBuf::from(dest_dir))?;
        st.0.activity("info", "studio", &format!("Exported a file from {} (original untouched)", inst.game_id));
        Ok(r)
    })
    .await
}

// ------------------------------------------------------------ mods folder

#[tauri::command]
pub async fn mods_folder_plan(state: State<'_, AppState>, installation_id: i64) -> CmdResult<PlanView> {
    let st = state.inner().clone();
    blocking(move || {
        let (inst, dir) = valid_installation(&st, installation_id)?;
        let plan = modsfolder::plan(&inst.game_id, &dir)?;
        let view = plan.view();
        let mut plans = st.0.studio_plans.lock().map_err(|_| Error::Other("internal lock error".into()))?;
        if plans.mods_folder.len() >= 10 {
            plans.mods_folder.clear();
        }
        plans.mods_folder.insert(plan.id.clone(), plan);
        Ok(view)
    })
    .await
}

#[tauri::command]
pub async fn mods_folder_execute(app: AppHandle, state: State<'_, AppState>, plan_id: String, confirmed: bool) -> CmdResult<ExecResult> {
    if !confirmed {
        return Err(Error::Blocked("Preparing the mods folder needs explicit confirmation".into()));
    }
    let st = state.inner().clone();
    let plan = st
        .0
        .studio_plans
        .lock()
        .map_err(|_| Error::Other("internal lock error".into()))?
        .mods_folder
        .remove(&plan_id)
        .ok_or_else(|| Error::NotFound("That preview has expired. Preview it again.".into()))?;
    blocking(move || {
        let mut cb = progress_to(&app);
        match modsfolder::execute(&st.0.db, &plan, true, &mut cb) {
            Ok(r) => {
                st.0.activity("info", "studio", &format!("Mods folder prepared: {} files copied and verified", r.copied));
                Ok(r)
            }
            Err(e) => {
                st.0.activity("error", "studio", &format!("Preparing the mods folder failed: {e}"));
                Err(e)
            }
        }
    })
    .await
}

#[tauri::command]
pub async fn mods_folder_verify(app: AppHandle, state: State<'_, AppState>, installation_id: i64) -> CmdResult<VerifyResult> {
    let st = state.inner().clone();
    blocking(move || {
        let (_, dir) = valid_installation(&st, installation_id)?;
        let mut cb = progress_to(&app);
        let r = modsfolder::verify(&st.0.db, &dir, &mut cb)?;
        let level = if r.problems.is_empty() { "info" } else { "warn" };
        st.0.activity(level, "studio", &format!("Mods folder check: {} files checked, {} problems", r.checked, r.problems.len()));
        Ok(r)
    })
    .await
}


// -------------------------------------------------------------------- workspace management

#[tauri::command]
pub async fn workspace_inspect(app: AppHandle, state: State<'_, AppState>, installation_id: i64) -> CmdResult<workspace::Report> {
    let st = state.inner().clone();
    blocking(move || {
        let (inst, dir) = valid_installation(&st, installation_id)?;
        let mut cb = progress_to(&app);
        workspace::inspect(&st.0.db, &inst.game_id, &dir, &mut cb)
    })
    .await
}

#[tauri::command]
pub async fn workspace_estimate(state: State<'_, AppState>, installation_id: i64) -> CmdResult<workspace::Estimate> {
    let st = state.inner().clone();
    blocking(move || {
        let (inst, dir) = valid_installation(&st, installation_id)?;
        workspace::estimate(&inst.game_id, &dir)
    })
    .await
}

#[tauri::command]
pub async fn workspace_repair_file(state: State<'_, AppState>, installation_id: i64, rel: String, confirmed: bool) -> CmdResult<()> {
    let st = state.inner().clone();
    blocking(move || {
        let (inst, dir) = valid_installation(&st, installation_id)?;
        workspace::repair_file(&st.0.db, &inst.game_id, &dir, &rel, confirmed)?;
        st.0.activity("info", "studio", &format!("Repaired workspace file {rel}"));
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn workspace_backup(app: AppHandle, state: State<'_, AppState>, installation_id: i64, rels: Option<Vec<String>>) -> CmdResult<mf_backup::BackupResult> {
    let st = state.inner().clone();
    blocking(move || {
        let (_, dir) = valid_installation(&st, installation_id)?;
        let mut cb = progress_to(&app);
        let r = workspace::backup(&dir, &st.0.backup_root(), rels.as_deref(), &mut cb)?;
        st.0.db.insert_backup(&mf_studio::journal::backup_record(&r))?;
        st.0.activity("info", "studio", &format!("Workspace backup created ({} files)", r.file_count));
        Ok(r)
    })
    .await
}

/// Backups made from the workspace, newest first.
#[tauri::command]
pub async fn workspace_backups(state: State<'_, AppState>) -> CmdResult<Vec<mf_db::BackupRecord>> {
    let st = state.inner().clone();
    blocking(move || Ok(st.0.db.list_backups()?.into_iter().filter(|b| b.label.starts_with("workspace")).collect())).await
}

#[tauri::command]
pub async fn workspace_restore(app: AppHandle, state: State<'_, AppState>, installation_id: i64, backup_id: String, confirmed: bool) -> CmdResult<mf_backup::RestoreResult> {
    let st = state.inner().clone();
    blocking(move || {
        let (_, dir) = valid_installation(&st, installation_id)?;
        let rec = st.0.db.get_backup(&backup_id)?;
        if !rec.label.starts_with("workspace") { return Err(Error::Blocked("That is not a workspace backup".into())); }
        let mut cb = progress_to(&app);
        let r = workspace::restore(&dir, std::path::Path::new(&rec.dest_path), &st.0.backup_root(), confirmed, &mut cb)?;
        st.0.activity("info", "studio", &format!("Workspace restored from backup ({} files)", r.restored));
        Ok(r)
    })
    .await
}

#[tauri::command]
pub async fn workspace_remove_plan(state: State<'_, AppState>, installation_id: i64) -> CmdResult<workspace::RemovePlan> {
    let st = state.inner().clone();
    blocking(move || {
        let (inst, dir) = valid_installation(&st, installation_id)?;
        workspace::plan_remove(&st.0.db, &inst.game_id, &dir)
    })
    .await
}

#[tauri::command]
pub async fn workspace_remove(app: AppHandle, state: State<'_, AppState>, installation_id: i64, include_changed: bool, reset: bool, confirmed: bool) -> CmdResult<workspace::RemoveResult> {
    let st = state.inner().clone();
    blocking(move || {
        let (inst, dir) = valid_installation(&st, installation_id)?;
        let mut cb = progress_to(&app);
        let backup_root = st.0.backup_root();
        let r = if reset {
            let (r, _) = workspace::reset(&st.0.db, &inst.game_id, &dir, &backup_root, include_changed, confirmed, &mut cb)?;
            r
        } else {
            workspace::remove(&st.0.db, &inst.game_id, &dir, &backup_root, include_changed, confirmed, &mut cb)?
        };
        if let Some(b) = &r.backup { st.0.db.insert_backup(&mf_studio::journal::backup_record(b))?; }
        st.0.activity("info", "studio", &format!("Workspace {}: {} files removed, {} unrelated files left alone", if reset { "reset" } else { "removed" }, r.removed, r.kept_other));
        Ok(r)
    })
    .await
}

// -------------------------------------------------------------------- mods

#[tauri::command]
pub async fn mod_import(app: AppHandle, state: State<'_, AppState>, installation_id: i64, source: String) -> CmdResult<ModRecord> {
    let st = state.inner().clone();
    blocking(move || {
        let (inst, _) = valid_installation(&st, installation_id)?;
        let mut cb = progress_to(&app);
        let rec = mods::import(&st.0.db, &PathBuf::from(source), &inst.game_id, &st.0.library_root(), &mut cb)?;
        st.0.activity("info", "studio", &format!("Imported mod \"{}\" into the library ({} files)", rec.name, rec.file_count));
        Ok(rec)
    })
    .await
}

#[tauri::command]
pub fn mod_list(state: State<'_, AppState>) -> CmdResult<Vec<ModRecord>> {
    state.0.db.list_mods()
}

#[tauri::command]
pub async fn mod_install_plan(state: State<'_, AppState>, mod_id: String, installation_id: i64) -> CmdResult<InstallView> {
    let st = state.inner().clone();
    blocking(move || {
        let (inst, dir) = valid_installation(&st, installation_id)?;
        let plan = mods::plan_install(&st.0.db, &mod_id, &inst.game_id, &dir)?;
        let view = plan.view();
        let mut plans = st.0.studio_plans.lock().map_err(|_| Error::Other("internal lock error".into()))?;
        if plans.install.len() >= 20 {
            plans.install.clear();
        }
        plans.install.insert(plan.id.clone(), plan);
        Ok(view)
    })
    .await
}

#[tauri::command]
pub async fn mod_install_execute(app: AppHandle, state: State<'_, AppState>, plan_id: String, confirmed: bool) -> CmdResult<InstallResult> {
    if !confirmed {
        return Err(Error::Blocked("Installing a mod needs explicit confirmation".into()));
    }
    let st = state.inner().clone();
    let plan = st
        .0
        .studio_plans
        .lock()
        .map_err(|_| Error::Other("internal lock error".into()))?
        .install
        .remove(&plan_id)
        .ok_or_else(|| Error::NotFound("That preview has expired. Preview it again.".into()))?;
    blocking(move || {
        let mut cb = progress_to(&app);
        match mods::execute_install(&st.0.db, &plan, &st.0.backup_root(), true, &mut cb) {
            Ok(r) => {
                st.0.activity("info", "studio", &format!("Installed \"{}\": {} created, {} replaced", plan.mod_name, r.created, r.replaced));
                Ok(r)
            }
            Err(e) => {
                st.0.activity("error", "studio", &format!("Installing \"{}\" failed: {e}", plan.mod_name));
                Err(e)
            }
        }
    })
    .await
}

#[tauri::command]
pub async fn mod_uninstall_plan(state: State<'_, AppState>, mod_id: String) -> CmdResult<UninstallPlan> {
    let st = state.inner().clone();
    blocking(move || {
        let plan = mods::plan_uninstall(&st.0.db, &mod_id)?;
        let mut plans = st.0.studio_plans.lock().map_err(|_| Error::Other("internal lock error".into()))?;
        if plans.uninstall.len() >= 20 {
            plans.uninstall.clear();
        }
        plans.uninstall.insert(plan.id.clone(), plan.clone());
        Ok(plan)
    })
    .await
}

#[tauri::command]
pub async fn mod_uninstall_execute(state: State<'_, AppState>, plan_id: String, confirmed: bool) -> CmdResult<RevertReport> {
    if !confirmed {
        return Err(Error::Blocked("Uninstalling a mod needs explicit confirmation".into()));
    }
    let st = state.inner().clone();
    let plan = st
        .0
        .studio_plans
        .lock()
        .map_err(|_| Error::Other("internal lock error".into()))?
        .uninstall
        .remove(&plan_id)
        .ok_or_else(|| Error::NotFound("That preview has expired. Preview it again.".into()))?;
    blocking(move || {
        let r = mods::execute_uninstall(&st.0.db, &plan, true)?;
        st.0.activity(if r.failed.is_empty() { "info" } else { "warn" }, "studio", &format!("Uninstalled \"{}\": {}", plan.mod_name, r.summary()));
        Ok(r)
    })
    .await
}

#[tauri::command]
pub fn mod_remove(state: State<'_, AppState>, mod_id: String) -> CmdResult<()> {
    let rec = state.0.db.get_mod(&mod_id)?;
    mods::remove_from_library(&state.0.db, &mod_id, &state.0.library_root())?;
    state.0.activity("info", "studio", &format!("Removed \"{}\" from the library", rec.name));
    Ok(())
}

// ----------------------------------------------------------------- history

#[tauri::command]
pub fn operations_list(state: State<'_, AppState>, limit: Option<u32>) -> CmdResult<Vec<Operation>> {
    state.0.db.list_operations(limit.unwrap_or(100).clamp(1, 500))
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationFile { pub rel: String, pub size: i64, pub state: String, pub had_backup: bool }

/// Files ModForge recorded for an operation (read-only). Capped so a huge install cannot flood the UI; `total` is the real count.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationFiles { pub total: usize, pub files: Vec<OperationFile> }

#[tauri::command]
pub fn operation_files(state: State<'_, AppState>, id: String) -> CmdResult<OperationFiles> {
    let all = state.0.db.managed_for_operation(&id)?;
    let total = all.len();
    let files = all.into_iter().take(300).map(|m| OperationFile { rel: m.rel, size: m.size, state: m.state, had_backup: m.replaced_backup_id.is_some() }).collect();
    Ok(OperationFiles { total, files })
}

/// Roll back an interrupted or failed operation. Only recorded files are touched.
#[tauri::command]
pub async fn operation_recover(state: State<'_, AppState>, id: String, confirmed: bool) -> CmdResult<RevertReport> {
    if !confirmed {
        return Err(Error::Blocked("Recovery needs explicit confirmation".into()));
    }
    let st = state.inner().clone();
    blocking(move || {
        let r = journal::rollback_operation(&st.0.db, &id)?;
        st.0.activity(if r.failed.is_empty() { "info" } else { "warn" }, "studio", &format!("Recovered an operation: {}", r.summary()));
        Ok(r)
    })
    .await
}

// ------------------------------------------------ comparison, file backups, archive listing (read-only)

#[tauri::command]
pub async fn studio_compare(state: State<'_, AppState>, installation_id: i64, rel: String) -> CmdResult<mf_studio::compare::Comparison> {
    let st = state.inner().clone();
    blocking(move || {
        let (_, dir) = valid_installation(&st, installation_id)?;
        mf_studio::compare::compare(&st.0.db, &dir, &rel)
    })
    .await
}

#[tauri::command]
pub async fn studio_archive_list(state: State<'_, AppState>, installation_id: i64, rel: String) -> CmdResult<mf_studio::archive::ArchiveListing> {
    let st = state.inner().clone();
    blocking(move || {
        let (_, dir) = valid_installation(&st, installation_id)?;
        let path = explorer::resolve(&dir, &rel)?;
        if !path.is_file() {
            return Err(Error::Invalid("That is not a file".into()));
        }
        mf_studio::archive::list_zip(&path)
    })
    .await
}

/// Backups (made by the user or by ModForge) that contain this exact file, newest first.
#[tauri::command]
pub async fn studio_file_backups(state: State<'_, AppState>, installation_id: i64, rel: String) -> CmdResult<Vec<mf_db::BackupRecord>> {
    let st = state.inner().clone();
    blocking(move || {
        let (_, dir) = valid_installation(&st, installation_id)?;
        let path = explorer::resolve(&dir, &rel)?;
        let key = explorer::norm_key(&path.to_string_lossy());
        let mut out = Vec::new();
        for b in st.0.db.list_backups()? {
            let Ok(m) = mf_backup::Manifest::read(std::path::Path::new(&b.dest_path)) else { continue };
            if m.entries.iter().any(|e| explorer::norm_key(&e.original) == key) {
                out.push(b);
            }
        }
        out.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(out)
    })
    .await
}

/// The absolute path of a file in the game folder, so the UI can start an ordinary single-file backup (which has its own preview and verification).
#[tauri::command]
pub fn studio_file_path(state: State<'_, AppState>, installation_id: i64, rel: String) -> CmdResult<String> {
    let (_, dir) = valid_installation(&state, installation_id)?;
    let p = explorer::resolve(&dir, &rel)?;
    if !p.is_file() {
        return Err(Error::Invalid("Only files can be backed up one at a time".into()));
    }
    Ok(p.to_string_lossy().into_owned())
}

// -------------------------------------------------------------------- RPF archives (read-only, experimental)

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RpfView {
    pub opened: Option<mf_rpf::Opened>,
    pub stages: Vec<(&'static str, &'static str, &'static str)>,
    pub size: u64,
}

fn open_rpf(dir: &std::path::Path, rel: &str) -> CmdResult<(PathBuf, Option<mf_rpf::Opened>, u64)> {
    let path = explorer::resolve(dir, rel)?;
    if !path.is_file() {
        return Err(Error::Invalid("That is not a file".into()));
    }
    let len = std::fs::metadata(&path).map_err(|e| Error::Other(e.to_string()))?.len();
    // Opened read-only. The archive is never written to.
    let mut f = std::fs::File::open(&path).map_err(|e| Error::Io { context: format!("Could not open {}", path.display()), source: e })?;
    let opened = mf_rpf::open(&mut f, len)?;
    Ok((path, opened, len))
}

#[tauri::command]
pub async fn rpf_open(state: State<'_, AppState>, installation_id: i64, rel: String) -> CmdResult<RpfView> {
    let st = state.inner().clone();
    blocking(move || {
        let (_, dir) = valid_installation(&st, installation_id)?;
        let (_, opened, size) = open_rpf(&dir, &rel)?;
        if let Some(mf_rpf::Opened::Readable { archive }) = &opened {
            if archive.entries.len() > 100_000 {
                return Err(Error::Blocked(format!("This archive has {} entries, too many to browse here.", archive.entries.len())));
            }
        }
        Ok(RpfView { opened, stages: mf_rpf::stages(), size })
    })
    .await
}

#[tauri::command]
pub async fn rpf_preview(state: State<'_, AppState>, installation_id: i64, rel: String, index: usize) -> CmdResult<mf_rpf::Preview> {
    let st = state.inner().clone();
    blocking(move || {
        let (_, dir) = valid_installation(&st, installation_id)?;
        let (path, opened, _) = open_rpf(&dir, &rel)?;
        let Some(mf_rpf::Opened::Readable { archive }) = opened else { return Err(Error::Blocked("This archive's contents are not readable".into())) };
        let mut f = std::fs::File::open(&path).map_err(|e| Error::Other(e.to_string()))?;
        mf_rpf::preview(&mut f, &archive, index)
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RpfExtracted {
    pub dest: String,
    pub size: u64,
    pub blake3: String,
    pub verified: bool,
    pub placed_in_workspace: bool,
}

/// Extract one stored file. Destination is ModForge's own extraction folder, or (when `to_workspace`) a ModForge-managed folder inside
/// the workspace copy. The archive in the game folder is only read. The extracted copy is read back and checked.
#[tauri::command]
pub async fn rpf_extract(state: State<'_, AppState>, installation_id: i64, rel: String, index: usize, to_workspace: bool) -> CmdResult<RpfExtracted> {
    let st = state.inner().clone();
    blocking(move || {
        let (inst, dir) = valid_installation(&st, installation_id)?;
        let (path, opened, _) = open_rpf(&dir, &rel)?;
        let Some(mf_rpf::Opened::Readable { archive }) = opened else { return Err(Error::Blocked("This archive's contents are not readable".into())) };
        let parts = archive.safe_path(index).ok_or_else(|| Error::Blocked("That entry's name is not safe to write to disk".into()))?;
        let archive_rel: Vec<String> = rel.replace('\\', "/").split('/').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect();
        let base = if to_workspace {
            let mods = dir.join("mods");
            if !mods.is_dir() { return Err(Error::Blocked("There is no workspace yet. Prepare it first.".into())); }
            mods.join("modforge-extracted")
        } else {
            st.0.paths.data_dir.join("extracted")
        };
        let mut dest = base;
        for s in archive_rel.iter().chain(parts.iter()) { dest.push(s); }
        if dest.exists() { return Err(Error::Blocked(format!("{} already exists. Nothing was overwritten.", dest.display()))); }
        if let Some(p) = dest.parent() { std::fs::create_dir_all(p).map_err(|e| Error::Io { context: "Could not create the folder".into(), source: e })?; }
        let mut src = std::fs::File::open(&path).map_err(|e| Error::Other(e.to_string()))?;
        let tmp = mf_studio::journal::tmp_path(&dest);
        let mut out = std::fs::File::create(&tmp).map_err(|e| Error::Io { context: format!("Could not create {}", tmp.display()), source: e })?;
        let res = mf_rpf::extract(&mut src, &archive, index, &mut out);
        drop(out);
        let (hash, size) = match res { Ok(r) => r, Err(e) => { let _ = std::fs::remove_file(&tmp); return Err(e); } };
        std::fs::rename(&tmp, &dest).map_err(|e| Error::Io { context: format!("Could not place {}", dest.display()), source: e })?;
        let (check, _) = mf_backup::util::hash_file(&dest)?;
        let verified = check == hash;
        if !verified { let _ = std::fs::remove_file(&dest); return Err(Error::Verification("The extracted copy did not match and was removed".into())); }
        if to_workspace {
            // Recorded as ModForge-managed so the workspace tools know it is ours.
            let owner = dir.join("mods").to_string_lossy().into_owned();
            let op = mf_studio::journal::begin(&st.0.db, "rpf_extract", &inst.game_id, &format!("Extract {} to workspace", parts.join("/")))?;
            let rel_in = format!("modforge-extracted/{}/{}", archive_rel.join("/"), parts.join("/"));
            let id = st.0.db.add_managed(&mf_db::NewManaged { owner_kind: "workspace_extract", owner_id: &owner, operation_id: &op, game_id: &inst.game_id, path: &dest.to_string_lossy(), rel: &rel_in, size: 0, blake3: "", replaced_backup_id: None })?;
            st.0.db.set_managed_hash(id, size as i64, &hash)?;
            st.0.db.set_managed_state(id, "done")?;
            st.0.db.finish_operation(&op, "succeeded", 1, "delete the extracted copy; nothing else was changed")?;
        }
        st.0.activity("info", "studio", &format!("Extracted {} from {} ({} bytes, verified)", parts.join("/"), rel, size));
        Ok(RpfExtracted { dest: dest.to_string_lossy().into_owned(), size, blake3: hash, verified, placed_in_workspace: to_workspace })
    })
    .await
}
