//! Tauri commands. Each one is narrow, validates its input and delegates to a
//! shared crate. Nothing here exposes general filesystem access to the UI.

use crate::state::AppState;
use mf_backup::{BackupPlan, BackupResult, Kind, Progress, RestorePlan, RestoreResult, VerifyReport};
use mf_core::{safety, settings, Error};
use mf_db::{Activity, AppliedMigration, BackupRecord, Installation, NewInstallation, NewRestore, Profile, Stats};
use mf_games::{adapter_for, adapters, GameInfo, Origin, SystemLocator, Validation};
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, State};

type CmdResult<T> = Result<T, Error>;

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> CmdResult<T> + Send + 'static) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| Error::Other(e.to_string()))?
}

fn emit_progress(app: &AppHandle) -> impl FnMut(&Progress) + '_ {
    move |p: &Progress| {
        let _ = app.emit("backup-progress", p);
    }
}

// ----- application & settings -----

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    name: &'static str,
    version: &'static str,
    os: &'static str,
    arch: &'static str,
    data_dir: String,
    db_path: String,
    log_dir: String,
    default_backup_root: String,
    backup_root: String,
    schema_version: i64,
}

#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> CmdResult<AppInfo> {
    let s = &state.0;
    Ok(AppInfo {
        name: mf_core::APP_NAME,
        version: mf_core::APP_VERSION,
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        data_dir: s.paths.data_dir.to_string_lossy().into_owned(),
        db_path: s.paths.db_path.to_string_lossy().into_owned(),
        log_dir: s.paths.log_dir.to_string_lossy().into_owned(),
        default_backup_root: s.paths.default_backup_root.to_string_lossy().into_owned(),
        backup_root: s.backup_root().to_string_lossy().into_owned(),
        schema_version: s.db.schema_version()?,
    })
}

fn all_settings(state: &AppState) -> CmdResult<BTreeMap<String, String>> {
    let mut map: BTreeMap<String, String> =
        settings::DEFS.iter().map(|d| (d.key.to_string(), d.default.to_string())).collect();
    for (k, v) in state.0.db.all_settings()? {
        if settings::def(&k).is_some() {
            map.insert(k, v);
        }
    }
    // Until the user picks one, the update channel depends on the build that is running.
    map.insert("update_channel".into(), crate::updates::channel(state).as_str().into());
    Ok(map)
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> CmdResult<BTreeMap<String, String>> {
    all_settings(&state)
}

#[tauri::command]
pub fn set_setting(state: State<'_, AppState>, key: String, value: String) -> CmdResult<BTreeMap<String, String>> {
    let value = settings::validate(&key, &value)?;
    state.0.db.set_setting(&key, &value)?;
    if key == "live_prefs" { crate::live::write_desktop(&value); }
    tracing::info!(key = %key, "setting changed");
    all_settings(&state)
}

/// Apply several settings together. Every value is validated first, so either all are saved or none.
#[tauri::command]
pub fn set_settings_many(state: State<'_, AppState>, items: Vec<(String, String)>) -> CmdResult<BTreeMap<String, String>> {
    let mut checked = Vec::with_capacity(items.len());
    for (k, v) in &items {
        checked.push((k.clone(), settings::validate(k, v)?));
    }
    for (k, v) in &checked {
        state.0.db.set_setting(k, v)?;
        if k == "live_prefs" { crate::live::write_desktop(v); }
    }
    tracing::info!(count = checked.len(), "settings changed");
    all_settings(&state)
}

// ----- overview & diagnostics -----

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    version: &'static str,
    supported_games: usize,
    stats: Stats,
    recent_activity: Vec<Activity>,
    backup_root: String,
}

#[tauri::command]
pub fn overview(state: State<'_, AppState>) -> CmdResult<Overview> {
    let s = &state.0;
    Ok(Overview {
        version: mf_core::APP_VERSION,
        supported_games: adapters().len(),
        stats: s.db.stats()?,
        recent_activity: s.db.recent_activity(6)?,
        backup_root: s.backup_root().to_string_lossy().into_owned(),
    })
}

#[tauri::command]
pub fn list_activity(state: State<'_, AppState>, limit: Option<u32>) -> CmdResult<Vec<Activity>> {
    state.0.db.recent_activity(limit.unwrap_or(50).clamp(1, 200))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostics {
    log_files: Vec<mf_log::LogFile>,
    log_tail: Vec<String>,
    migrations: Vec<AppliedMigration>,
    db_check: String,
    db_bytes: u64,
}

#[tauri::command]
pub fn diagnostics(state: State<'_, AppState>) -> CmdResult<Diagnostics> {
    let s = &state.0;
    Ok(Diagnostics {
        log_files: mf_log::list_logs(&s.paths.log_dir),
        log_tail: mf_log::tail(&s.paths.log_dir, 40),
        migrations: s.db.applied_migrations()?,
        db_check: s.db.quick_check().unwrap_or_else(|e| e.to_string()),
        db_bytes: std::fs::metadata(&s.paths.db_path).map(|m| m.len()).unwrap_or(0),
    })
}

/// Open one of ModForge's own folders in Explorer. Only these three are allowed.
#[tauri::command]
pub fn open_location(state: State<'_, AppState>, kind: String) -> CmdResult<()> {
    let s = &state.0;
    let path = match kind.as_str() {
        "data" => s.paths.data_dir.clone(),
        "logs" => s.paths.log_dir.clone(),
        "backups" => s.backup_root(),
        _ => return Err(Error::Invalid("Unknown location".into())),
    };
    std::fs::create_dir_all(&path).map_err(|e| Error::Io { context: "Could not create the folder".into(), source: e })?;
    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(&path)
            .spawn()
            .map_err(|e| Error::Io { context: "Could not open Explorer".into(), source: e })?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err(Error::Other("Opening folders is only supported on Windows".into()))
    }
}

// ----- games -----

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameEntry {
    #[serde(flatten)]
    info: GameInfo,
    installations: Vec<Installation>,
}

fn games(state: &AppState) -> CmdResult<Vec<GameEntry>> {
    let all = state.0.db.list_installations()?;
    Ok(adapters()
        .iter()
        .map(|a| {
            let info = a.info();
            let installations = all.iter().filter(|i| i.game_id == info.id).cloned().collect();
            GameEntry { info, installations }
        })
        .collect())
}

#[tauri::command]
pub fn list_games(state: State<'_, AppState>) -> CmdResult<Vec<GameEntry>> {
    games(&state)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanSummary {
    found: usize,
    new: usize,
    games: Vec<GameEntry>,
}

#[tauri::command]
pub async fn scan_games(state: State<'_, AppState>) -> CmdResult<ScanSummary> {
    let st = state.inner().clone();
    blocking(move || {
        let s = &st.0;
        let before: HashSet<(String, String)> =
            s.db.list_installations()?.into_iter().map(|i| (i.game_id, i.path.to_lowercase())).collect();
        let detected = mf_games::detect(&SystemLocator);
        let mut seen_ids = HashSet::new();
        let mut new = 0;
        for d in &detected {
            let path = d.path.to_string_lossy().into_owned();
            if !before.contains(&(d.game_id.to_string(), path.to_lowercase())) {
                new += 1;
            }
            let inst = s.db.upsert_installation(&NewInstallation {
                game_id: d.game_id,
                path: &path,
                source: "auto",
                origin: d.origin.as_str(),
                validated: true,
            })?;
            seen_ids.insert(inst.id);
        }
        // Re-check everything that was not found this time (e.g. uninstalled or moved).
        for inst in s.db.list_installations()? {
            if seen_ids.contains(&inst.id) {
                continue;
            }
            let ok = adapter_for(&inst.game_id).map(|a| a.validate(Path::new(&inst.path)).valid).unwrap_or(false);
            if ok != inst.validated {
                s.db.set_installation_validated(inst.id, ok)?;
            }
        }
        s.activity("info", "games", &format!("Game scan finished: {} found, {} new", detected.len(), new));
        Ok(ScanSummary { found: detected.len(), new, games: games(&st)? })
    })
    .await
}

fn checked_dir(game_id: &str, path: &str) -> CmdResult<(Box<dyn mf_games::GameAdapter>, PathBuf, Validation)> {
    let adapter = adapter_for(game_id).ok_or_else(|| Error::Invalid("Unknown game".into()))?;
    let p = PathBuf::from(path);
    safety::require_clean_absolute(&p, "The game folder")?;
    if !p.is_dir() {
        return Err(Error::Invalid("That path is not a folder".into()));
    }
    let v = adapter.validate(&p);
    Ok((adapter, p, v))
}

#[tauri::command]
pub fn validate_game_path(game_id: String, path: String) -> CmdResult<Validation> {
    Ok(checked_dir(&game_id, &path)?.2)
}

#[tauri::command]
pub fn add_installation(state: State<'_, AppState>, game_id: String, path: String) -> CmdResult<Installation> {
    let (adapter, p, v) = checked_dir(&game_id, &path)?;
    let name = adapter.info().name;
    if !v.valid {
        let missing: Vec<_> = v.checks.iter().filter(|c| c.required && !c.passed).map(|c| c.label.as_str()).collect();
        state.0.activity("warn", "games", &format!("A folder was rejected for {name}"));
        return Err(Error::Invalid(format!("That folder does not look like {name}. Missing: {}", missing.join(", "))));
    }
    let resolved = safety::canonical(&p)?.to_string_lossy().into_owned();
    let inst = state.0.db.upsert_installation(&NewInstallation {
        game_id: &game_id,
        path: &resolved,
        source: "manual",
        origin: Origin::Manual.as_str(),
        validated: true,
    })?;
    state.0.activity("info", "games", &format!("{name} folder added manually"));
    Ok(inst)
}

#[tauri::command]
pub fn remove_installation(state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    let inst = state.0.db.remove_installation(id)?;
    state.0.activity("info", "games", "A game folder was removed from the library (files were not touched)");
    tracing::debug!(game = %inst.game_id, "installation record removed");
    Ok(())
}

// ----- profiles -----

#[tauri::command]
pub fn list_profiles(state: State<'_, AppState>) -> CmdResult<Vec<Profile>> {
    state.0.db.list_profiles()
}

#[tauri::command]
pub fn create_profile(state: State<'_, AppState>, name: String, game_id: Option<String>) -> CmdResult<Profile> {
    let p = state.0.db.create_profile(&name, game_id.as_deref())?;
    state.0.activity("info", "profiles", &format!("Profile \"{}\" created", p.name));
    Ok(p)
}

#[tauri::command]
pub fn delete_profile(state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    state.0.db.delete_profile(id)?;
    state.0.activity("info", "profiles", "A profile was deleted");
    Ok(())
}

// ----- backups -----

fn remember<T>(map: &std::sync::Mutex<std::collections::HashMap<String, T>>, id: &str, plan: T) {
    if let Ok(mut m) = map.lock() {
        if m.len() >= 20 {
            m.clear();
        }
        m.insert(id.to_string(), plan);
    }
}

#[tauri::command]
pub async fn backup_plan(
    state: State<'_, AppState>,
    sources: Vec<String>,
    label: String,
    dest_root: Option<String>,
) -> CmdResult<BackupPlan> {
    let st = state.inner().clone();
    blocking(move || {
        let dest = dest_root.filter(|d| !d.is_empty()).map(PathBuf::from).unwrap_or_else(|| st.0.backup_root());
        let sources: Vec<PathBuf> = sources.into_iter().map(PathBuf::from).collect();
        let label = if label.trim().is_empty() { "backup".to_string() } else { label };
        let plan = mf_backup::plan_backup(&sources, &dest, &label, Kind::Backup)?;
        remember(&st.0.backup_plans, &plan.id, plan.clone());
        Ok(plan)
    })
    .await
}

fn record_of(r: &BackupResult) -> BackupRecord {
    BackupRecord {
        id: r.id.clone(),
        label: r.label.clone(),
        kind: r.kind.clone(),
        dest_path: r.dest_dir.to_string_lossy().into_owned(),
        sources: r.sources.clone(),
        file_count: r.file_count as i64,
        total_bytes: r.total_bytes as i64,
        verified: r.verified,
        created_at: r.created_at.clone(),
        last_verified_at: Some(r.created_at.clone()),
    }
}

#[tauri::command]
pub async fn backup_execute(app: AppHandle, state: State<'_, AppState>, plan_id: String) -> CmdResult<BackupResult> {
    let st = state.inner().clone();
    let plan = st
        .0
        .backup_plans
        .lock()
        .map_err(|_| Error::Other("internal lock error".into()))?
        .remove(&plan_id)
        .ok_or_else(|| Error::NotFound("That backup preview has expired. Preview it again.".into()))?;
    blocking(move || {
        let s = &st.0;
        s.activity("info", "backup", &format!("Backup \"{}\" started ({} files)", plan.label, plan.file_count));
        let mut cb = emit_progress(&app);
        match mf_backup::execute(&plan, &mut cb) {
            Ok(r) => {
                s.db.insert_backup(&record_of(&r))?;
                s.activity("info", "backup", &format!("Backup \"{}\" completed and verified ({} files)", r.label, r.file_count));
                Ok(r)
            }
            Err(e) => {
                s.activity("error", "backup", &format!("Backup \"{}\" failed: {e}", plan.label));
                Err(e)
            }
        }
    })
    .await
}

#[tauri::command]
pub fn backup_list(state: State<'_, AppState>) -> CmdResult<Vec<BackupRecord>> {
    state.0.db.list_backups()
}

#[tauri::command]
pub async fn backup_verify(app: AppHandle, state: State<'_, AppState>, id: String) -> CmdResult<VerifyReport> {
    let st = state.inner().clone();
    blocking(move || {
        let s = &st.0;
        let rec = s.db.get_backup(&id)?;
        let mut cb = emit_progress(&app);
        let report = mf_backup::verify_dir(Path::new(&rec.dest_path), &mut cb);
        match report {
            Ok(r) => {
                let ok = r.problems.is_empty();
                s.db.mark_backup_verified(&id, ok)?;
                let level = if ok { "info" } else { "error" };
                s.activity(level, "backup", &format!("Backup \"{}\" verification {}", rec.label, if ok { "passed" } else { "found problems" }));
                Ok(r)
            }
            Err(e) => {
                s.db.mark_backup_verified(&id, false)?;
                s.activity("error", "backup", &format!("Backup \"{}\" could not be verified: {e}", rec.label));
                Err(e)
            }
        }
    })
    .await
}

#[tauri::command]
pub async fn restore_plan(state: State<'_, AppState>, backup_id: String, target_root: Option<String>) -> CmdResult<RestorePlan> {
    let st = state.inner().clone();
    blocking(move || {
        let rec = st.0.db.get_backup(&backup_id)?;
        let target = target_root.filter(|t| !t.is_empty()).map(PathBuf::from);
        let plan = mf_backup::plan_restore(Path::new(&rec.dest_path), target.as_deref())?;
        remember(&st.0.restore_plans, &plan.id, plan.clone());
        Ok(plan)
    })
    .await
}

#[tauri::command]
pub async fn restore_execute(app: AppHandle, state: State<'_, AppState>, plan_id: String, confirmed: bool) -> CmdResult<RestoreResult> {
    if !confirmed {
        return Err(Error::Blocked("A restore needs explicit confirmation".into()));
    }
    let st = state.inner().clone();
    let plan = st
        .0
        .restore_plans
        .lock()
        .map_err(|_| Error::Other("internal lock error".into()))?
        .remove(&plan_id)
        .ok_or_else(|| Error::NotFound("That restore preview has expired. Preview it again.".into()))?;
    blocking(move || {
        let s = &st.0;
        s.activity("info", "restore", &format!("Restore of \"{}\" started", plan.label));
        let mut cb = emit_progress(&app);
        match mf_backup::execute_restore(&plan, &s.backup_root(), true, &mut cb) {
            Ok(r) => {
                if let Some(sb) = &r.safety_backup {
                    s.db.insert_backup(&record_of(sb))?;
                }
                let root = plan.target_root.as_ref().map(|p| p.to_string_lossy().into_owned());
                s.db.insert_restore(&NewRestore {
                    backup_id: &plan.backup_id,
                    target_mode: if root.is_some() { "alternate" } else { "original" },
                    target_root: root.as_deref(),
                    files_restored: r.restored as i64,
                    safety_backup_id: r.safety_backup.as_ref().map(|b| b.id.as_str()),
                })?;
                s.activity("info", "restore", &format!("Restore of \"{}\" completed: {} files restored", plan.label, r.restored));
                Ok(r)
            }
            Err(e) => {
                s.activity("error", "restore", &format!("Restore of \"{}\" failed: {e}", plan.label));
                Err(e)
            }
        }
    })
    .await
}
