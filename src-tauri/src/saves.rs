//! Save Studio commands (Phase 3). Narrow and validated, like the rest. Saves are referenced by id.
//! Backup and restore reuse the Phase 1 engine through the existing commands.

use crate::commands;
use crate::state::AppState;
use mf_backup::{BackupPlan, BackupResult, RestoreResult};
use mf_core::Error;
use mf_db::{BackupRecord, SaveEvent, SaveRecord, SaveStats};
use mf_saves::compare::Comparison;
use mf_saves::{GameSupport, Inspection, Platform, Ps5Matrix, ScanReport};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State};

type CmdResult<T> = Result<T, Error>;

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> CmdResult<T> + Send + 'static) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| Error::Other(e.to_string()))?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavesOverview {
    stats: SaveStats,
    games: Vec<GameSupport>,
    recent_imports: Vec<SaveEvent>,
    recent_exports: Vec<SaveEvent>,
    recent_activity: Vec<SaveEvent>,
    /// There is no cloud job table yet because no cloud processing exists, so this is honestly empty.
    cloud_jobs: Option<i64>,
}

#[tauri::command]
pub fn saves_overview(state: State<'_, AppState>) -> CmdResult<SavesOverview> {
    let db = &state.0.db;
    Ok(SavesOverview {
        stats: db.save_stats()?,
        games: mf_saves::game_support(),
        recent_imports: db.recent_save_events(&["import"], 5)?,
        recent_exports: db.recent_save_events(&["export"], 5)?,
        recent_activity: db.recent_save_events(&[], 8)?,
        cloud_jobs: None,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupportView {
    games: Vec<GameSupport>,
    ps5: Ps5Matrix,
}

#[tauri::command]
pub fn saves_support() -> SupportView {
    SupportView { games: mf_saves::game_support(), ps5: mf_saves::ps5_matrix() }
}

#[tauri::command]
pub fn saves_pc_capabilities() -> Vec<mf_saves::GameCapabilities> {
    mf_saves::pc_capabilities()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavePaths {
    imports_root: String,
    backup_root: String,
}

#[tauri::command]
pub fn saves_paths(state: State<'_, AppState>) -> SavePaths {
    SavePaths {
        imports_root: state.0.saves_imports_root().to_string_lossy().into_owned(),
        backup_root: state.0.backup_root().to_string_lossy().into_owned(),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtraFolder {
    game_id: String,
    path: String,
}

#[tauri::command]
pub async fn saves_scan(app: AppHandle, state: State<'_, AppState>, extra: Option<ExtraFolder>) -> CmdResult<ScanReport> {
    let st = state.inner().clone();
    let docs = app.path().document_dir().ok();
    blocking(move || {
        let extra = extra.map(|e| (e.game_id, PathBuf::from(e.path)));
        let r = mf_saves::scan(&st.0.db, docs.as_deref(), extra.as_ref().map(|(g, p)| (g.as_str(), p.as_path())))?;
        st.0.activity("info", "saves", &format!("Save scan: {} new, {} known, {} missing", r.new_saves, r.updated, r.now_missing));
        Ok(r)
    })
    .await
}

/// Scan the default folders of one game only (read-only).
#[tauri::command]
pub async fn saves_scan_game(app: AppHandle, state: State<'_, AppState>, game_id: String) -> CmdResult<ScanReport> {
    let st = state.inner().clone();
    let docs = app.path().document_dir().ok();
    blocking(move || {
        let r = mf_saves::scan_filtered(&st.0.db, docs.as_deref(), None, Some(&game_id))?;
        st.0.activity("info", "saves", &format!("Save scan ({game_id}): {} new, {} known, {} missing", r.new_saves, r.updated, r.now_missing));
        Ok(r)
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveLocation {
    game_id: String,
    name: String,
    path: String,
    exists: bool,
    /// Save files found there right now. Read-only look.
    count: usize,
    /// True for a folder the user chose in Save Studio settings.
    custom: bool,
}

/// Where saves are expected, the default folders plus any the user chose. Changes nothing.
#[tauri::command]
pub async fn saves_locations(app: AppHandle, state: State<'_, AppState>) -> CmdResult<Vec<SaveLocation>> {
    let st = state.inner().clone();
    let docs = app.path().document_dir().ok();
    blocking(move || {
        let mut out = Vec::new();
        for g in mf_saves::pc::GAMES {
            let defaults: Vec<_> = docs.as_deref().map(mf_saves::pc::candidates).unwrap_or_default().into_iter().filter(|c| c.game_id == g.game_id).collect();
            for c in defaults {
                let count = if c.exists { mf_saves::pc::find_saves(g.game_id, &c.path).map(|v| v.len()).unwrap_or(0) } else { 0 };
                out.push(SaveLocation { game_id: g.game_id.into(), name: g.name.into(), path: c.path.to_string_lossy().into_owned(), exists: c.exists, count, custom: false });
            }
            let custom = st.0.db.get_setting(&format!("ss_dir_{}", g.game_id))?.unwrap_or_default();
            if !custom.trim().is_empty() {
                let p = PathBuf::from(&custom);
                let exists = p.is_dir();
                let count = if exists { mf_saves::pc::find_saves(g.game_id, &p).map(|v| v.len()).unwrap_or(0) } else { 0 };
                out.push(SaveLocation { game_id: g.game_id.into(), name: g.name.into(), path: custom, exists, count, custom: true });
            }
        }
        Ok(out)
    })
    .await
}

#[tauri::command]
pub async fn saves_hex(state: State<'_, AppState>, id: String, offset: u64, length: usize) -> CmdResult<mf_saves::HexView> {
    let st = state.inner().clone();
    blocking(move || mf_saves::hex_view(&st.0.db, &id, offset, length)).await
}

#[tauri::command]
pub async fn saves_duplicate(state: State<'_, AppState>, id: String) -> CmdResult<SaveRecord> {
    let st = state.inner().clone();
    blocking(move || {
        let rec = mf_saves::duplicate(&st.0.db, &st.0.saves_imports_root(), &id)?;
        st.0.activity("info", "saves", &format!("Duplicated save {} into ModForge's folder", rec.name));
        Ok(rec)
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveBackupEntry {
    save_id: String,
    backup: BackupRecord,
}

/// Every backup that belongs to a save, for the Backup Manager and Restore Centre.
#[tauri::command]
pub fn saves_backup_index(state: State<'_, AppState>) -> CmdResult<Vec<SaveBackupEntry>> {
    let db = &state.0.db;
    let mut out = Vec::new();
    for s in db.list_saves()? {
        for b in db.backup_ids_for_save(&s.id)? {
            if let Ok(rec) = db.get_backup(&b) {
                out.push(SaveBackupEntry { save_id: s.id.clone(), backup: rec });
            }
        }
    }
    Ok(out)
}

#[tauri::command]
pub async fn saves_compare_backup(state: State<'_, AppState>, save_id: String, backup_id: String) -> CmdResult<Comparison> {
    let st = state.inner().clone();
    blocking(move || {
        let b = st.0.db.get_backup(&backup_id)?;
        mf_saves::compare_with_backup(&st.0.db, &save_id, Path::new(&b.dest_path))
    })
    .await
}

#[tauri::command]
pub fn saves_list(state: State<'_, AppState>) -> CmdResult<Vec<SaveRecord>> {
    state.0.db.list_saves()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveView {
    record: SaveRecord,
    inspection: Inspection,
}

#[tauri::command]
pub async fn saves_inspect(state: State<'_, AppState>, id: String) -> CmdResult<SaveView> {
    let st = state.inner().clone();
    blocking(move || {
        let (record, inspection) = mf_saves::inspect(&st.0.db, &id)?;
        Ok(SaveView { record, inspection })
    })
    .await
}

#[tauri::command]
pub async fn saves_import(state: State<'_, AppState>, path: String, platform: String, game_id: Option<String>) -> CmdResult<SaveRecord> {
    let st = state.inner().clone();
    blocking(move || {
        let platform = match platform.as_str() {
            "pc" => Platform::Pc,
            "ps5" => Platform::Ps5,
            _ => return Err(Error::Invalid("Choose PC or PS5".into())),
        };
        let rec = mf_saves::import(&st.0.db, &st.0.saves_imports_root(), Path::new(&path), platform, game_id.as_deref())?;
        st.0.activity("info", "saves", &format!("Imported save {} ({})", rec.name, rec.game_id));
        Ok(rec)
    })
    .await
}

#[tauri::command]
pub async fn saves_export(app: AppHandle, state: State<'_, AppState>, id: String, dest_dir: String) -> CmdResult<mf_saves::Exported> {
    let st = state.inner().clone();
    let blocked: Vec<PathBuf> = app.path().document_dir().ok().map(|d| mf_saves::pc::rockstar_root(&d)).into_iter().collect();
    blocking(move || {
        let x = mf_saves::export(&st.0.db, &id, Path::new(&dest_dir), &blocked)?;
        st.0.activity("info", "saves", &format!("Exported a save copy to {}", x.dest));
        Ok(x)
    })
    .await
}

#[tauri::command]
pub async fn saves_compare(state: State<'_, AppState>, a: String, b: String) -> CmdResult<Comparison> {
    let st = state.inner().clone();
    blocking(move || mf_saves::compare_saved(&st.0.db, &a, &b)).await
}

#[tauri::command]
pub async fn saves_remove(state: State<'_, AppState>, id: String, confirmed: bool) -> CmdResult<()> {
    if !confirmed {
        return Err(Error::Blocked("Removing needs confirmation".into()));
    }
    let st = state.inner().clone();
    blocking(move || {
        mf_saves::remove(&st.0.db, &st.0.saves_imports_root(), &id)?;
        st.0.activity("info", "saves", "A save was removed from Save Studio");
        Ok(())
    })
    .await
}

// ----- backup and restore: the shared engine -----

#[tauri::command]
pub async fn saves_backup_plan(state: State<'_, AppState>, id: String) -> CmdResult<BackupPlan> {
    let rec = state.0.db.get_save(&id)?;
    if rec.missing || !Path::new(&rec.path).is_file() {
        return Err(Error::NotFound("That save file is no longer there, so there is nothing to back up".into()));
    }
    commands::backup_plan(state, vec![rec.path.clone()], format!("Save: {}", rec.name), None).await
}

#[tauri::command]
pub async fn saves_backup_execute(app: AppHandle, state: State<'_, AppState>, plan_id: String, save_id: String) -> CmdResult<BackupResult> {
    let st = state.inner().clone();
    let r = commands::backup_execute(app, state, plan_id).await?;
    st.0.db.link_save_backup(&save_id, &r.id)?;
    st.0.db.add_save_event(Some(&save_id), "backup", &format!("Backed up and verified ({} bytes)", r.total_bytes))?;
    Ok(r)
}

#[tauri::command]
pub fn saves_backups(state: State<'_, AppState>, id: String) -> CmdResult<Vec<BackupRecord>> {
    let db = &state.0.db;
    let mut out = Vec::new();
    for b in db.backup_ids_for_save(&id)? {
        if let Ok(rec) = db.get_backup(&b) {
            out.push(rec);
        }
    }
    Ok(out)
}

/// Restore through the shared engine (which saves a safety backup first), then refresh the record.
#[tauri::command]
pub async fn saves_restore_execute(app: AppHandle, state: State<'_, AppState>, plan_id: String, save_id: String, confirmed: bool) -> CmdResult<RestoreResult> {
    let st = state.inner().clone();
    let r = commands::restore_execute(app, state, plan_id, confirmed).await?;
    let restored = r.restored;
    let _ = blocking(move || {
        let _ = mf_saves::inspect(&st.0.db, &save_id); // refresh size and hash after the restore
        st.0.db.add_save_event(Some(&save_id), "restore", &format!("Restored from a backup ({restored} files)"))?;
        Ok(())
    })
    .await;
    Ok(r)
}

// ----- Save Cloud status (read-only; the only network call Save Studio makes) -----

#[tauri::command]
pub async fn cloud_status(state: State<'_, AppState>) -> CmdResult<mf_saves::cloud::CloudStatus> {
    let base = state.0.db.get_setting("cloud_api_url")?.unwrap_or_default();
    if base.trim().is_empty() {
        return Ok(mf_saves::cloud::not_configured());
    }
    let url = format!("{}/api/v1/status", base.trim_end_matches('/'));
    let now_iso = mf_core::time::now_iso();
    let client = match reqwest::Client::builder().timeout(std::time::Duration::from_secs(6)).redirect(reqwest::redirect::Policy::none()).build() {
        Ok(c) => c,
        Err(e) => return Ok(mf_saves::cloud::offline(&format!("Could not start the check: {e}"), &now_iso)),
    };
    let resp = match client.get(&url).header("accept", "application/json").send().await {
        Ok(r) => r,
        Err(_) => return Ok(mf_saves::cloud::offline("The service could not be reached.", &now_iso)),
    };
    let code = resp.status().as_u16();
    if resp.content_length().map(|n| n as usize > mf_saves::cloud::MAX_STATUS_BYTES).unwrap_or(false) {
        return Ok(mf_saves::cloud::interpret(code, &vec![0u8; mf_saves::cloud::MAX_STATUS_BYTES + 1], 0, &now_iso));
    }
    let body = resp.bytes().await.map(|b| b.to_vec()).unwrap_or_default();
    Ok(mf_saves::cloud::interpret(code, &body, mf_core::time::unix_now(), &now_iso))
}

// ----- Cloud processing: consent-gated upload -----

fn cloud_base(st: &AppState) -> CmdResult<String> {
    let b = st.0.db.get_setting("cloud_api_url")?.unwrap_or_default();
    if b.trim().is_empty() {
        return Err(Error::Invalid("No Save Cloud address is set (Save Studio → Settings).".into()));
    }
    Ok(b.trim_end_matches('/').to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudCaps {
    host: String,
    operations: Vec<mf_saves::upload::CapabilityView>,
}

#[tauri::command]
pub async fn cloud_capabilities(state: State<'_, AppState>) -> CmdResult<CloudCaps> {
    let base = cloud_base(&state)?;
    let c = mf_saves::upload::http().map_err(Error::Other)?;
    let doc = mf_saves::upload::capabilities(&c, &base).await.map_err(Error::Other)?;
    Ok(CloudCaps { host: mf_saves::upload::host_of(&base), operations: mf_saves::upload::capabilities_from(&doc) })
}

/// What the user must see before anything leaves this PC. Refuses outright if the capability is not operational.
#[tauri::command]
pub async fn cloud_consent_preview(state: State<'_, AppState>, id: String, operation: String) -> CmdResult<mf_saves::upload::Consent> {
    let base = cloud_base(&state)?;
    let rec = state.0.db.get_save(&id)?;
    let c = mf_saves::upload::http().map_err(Error::Other)?;
    let doc = mf_saves::upload::capabilities(&c, &base).await.map_err(Error::Other)?;
    mf_saves::upload::gate(&doc, &operation).map_err(Error::Blocked)?;
    Ok(mf_saves::upload::consent(&rec, &operation, &base, &doc))
}

#[tauri::command]
pub async fn cloud_submit(state: State<'_, AppState>, id: String, operation: String, confirmed_blake3: String) -> CmdResult<serde_json::Value> {
    let st = state.inner().clone();
    let base = cloud_base(&st)?;
    let rec = st.0.db.get_save(&id)?;
    let c = mf_saves::upload::http().map_err(Error::Other)?;
    // Re-check the gate and rebuild the consent now, so a stale preview cannot authorise an upload.
    let doc = mf_saves::upload::capabilities(&c, &base).await.map_err(Error::Other)?;
    mf_saves::upload::gate(&doc, &operation).map_err(Error::Blocked)?;
    let consent = mf_saves::upload::consent(&rec, &operation, &base, &doc);
    let path = rec.path.clone();
    let (bytes, hash) = tauri::async_runtime::spawn_blocking(move || -> CmdResult<(Vec<u8>, String)> {
        let b = std::fs::read(&path).map_err(|e| Error::Other(format!("Could not read the save: {e}")))?;
        let h = blake3::hash(&b).to_hex().to_string();
        Ok((b, h))
    }).await.map_err(|e| Error::Other(e.to_string()))??;
    mf_saves::upload::check_ready(&rec, &consent, &confirmed_blake3, &hash, bytes.len() as u64).map_err(Error::Blocked)?;
    let identity = mf_saves::upload::Identity::load_or_create(&st.0.paths.data_dir.join("cloud")).map_err(|e| Error::Other(e.to_string()))?;
    let session = mf_saves::upload::login(c, &base, &identity).await.map_err(Error::Other)?;
    let job = session.submit(&operation, &rec.game_id, &rec.platform, bytes).await.map_err(Error::Other)?;
    // The log records that an upload happened and where, never contents.
    st.0.activity("info", "saves", &format!("Uploaded {} ({} bytes) to {} for {}", rec.name, rec.size, consent.host, operation));
    st.0.db.add_save_event(Some(&id), "export", &format!("Uploaded to Save Cloud ({}) after consent", consent.host))?;
    Ok(job)
}

#[tauri::command]
pub async fn cloud_job_status(state: State<'_, AppState>, job_id: String) -> CmdResult<serde_json::Value> {
    let base = cloud_base(&state)?;
    let identity = mf_saves::upload::Identity::load_or_create(&state.0.paths.data_dir.join("cloud")).map_err(|e| Error::Other(e.to_string()))?;
    let s = mf_saves::upload::login(mf_saves::upload::http().map_err(Error::Other)?, &base, &identity).await.map_err(Error::Other)?;
    s.job(&job_id).await.map_err(Error::Other)
}

/// Cancels and deletes the job and its uploaded data on the service.
#[tauri::command]
pub async fn cloud_job_delete(state: State<'_, AppState>, job_id: String) -> CmdResult<()> {
    let base = cloud_base(&state)?;
    let identity = mf_saves::upload::Identity::load_or_create(&state.0.paths.data_dir.join("cloud")).map_err(|e| Error::Other(e.to_string()))?;
    let s = mf_saves::upload::login(mf_saves::upload::http().map_err(Error::Other)?, &base, &identity).await.map_err(Error::Other)?;
    s.delete(&job_id).await.map_err(Error::Other)?;
    state.0.activity("info", "saves", "Deleted a cloud processing job and its uploaded data");
    Ok(())
}

// ----- Detection report (metadata only) -----

#[tauri::command]
pub async fn saves_report(app: AppHandle, state: State<'_, AppState>, dest_dir: String) -> CmdResult<String> {
    let st = state.inner().clone();
    let blocked: Vec<PathBuf> = app.path().document_dir().ok().map(|d| mf_saves::pc::rockstar_root(&d)).into_iter().collect();
    let version = app.package_info().version.to_string();
    blocking(move || {
        let dest = PathBuf::from(&dest_dir);
        mf_core::safety::require_clean_absolute(&dest, "The report folder")?;
        if blocked.iter().any(|b| dest.starts_with(b)) || mf_core::safety::protected_write_reason(&dest).is_some() {
            return Err(Error::Blocked("Choose a normal folder, not a game or system folder.".into()));
        }
        let text = mf_saves::report::build(&st.0.db, &version, &mf_core::time::now_iso())?;
        let name = format!("modforge-save-report-{}.txt", mf_core::time::now_iso().replace(':', "-"));
        let file = dest.join(name);
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&file)
            .map_err(|e| Error::Other(format!("Could not create the report: {e}")))?;
        f.write_all(text.as_bytes()).map_err(|e| Error::Other(e.to_string()))?;
        Ok(file.to_string_lossy().into_owned())
    }).await
}

// ----- Consoles (local labels) and history -----

fn clean_console(label: &str, model: &str, note: &str) -> CmdResult<(String, String, String)> {
    let label = label.trim();
    if label.is_empty() || label.chars().count() > 60 || label.chars().any(|c| c.is_control()) {
        return Err(Error::Invalid("Give the console a name of up to 60 characters.".into()));
    }
    let model = match model { "PS5" | "PS5 Digital" | "PS5 Pro" | "unspecified" => model, _ => return Err(Error::Invalid("Unknown console model".into())) };
    let note = note.trim();
    if note.chars().count() > 300 || note.chars().any(|c| c.is_control() && c != '\n') {
        return Err(Error::Invalid("Notes can be up to 300 characters.".into()));
    }
    Ok((label.to_string(), model.to_string(), note.to_string()))
}

#[tauri::command]
pub fn consoles_list(state: State<'_, AppState>) -> CmdResult<Vec<mf_db::ConsoleRecord>> {
    Ok(state.0.db.list_consoles()?)
}
#[tauri::command]
pub fn consoles_add(state: State<'_, AppState>, label: String, model: String, note: String) -> CmdResult<mf_db::ConsoleRecord> {
    let (l, m, n) = clean_console(&label, &model, &note)?;
    Ok(state.0.db.add_console(&l, &m, &n)?)
}
#[tauri::command]
pub fn consoles_update(state: State<'_, AppState>, id: String, label: String, model: String, note: String) -> CmdResult<()> {
    let (l, m, n) = clean_console(&label, &model, &note)?;
    Ok(state.0.db.update_console(&id, &l, &m, &n)?)
}
#[tauri::command]
pub fn consoles_delete(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    Ok(state.0.db.delete_console(&id)?)
}
#[tauri::command]
pub fn saves_set_console(state: State<'_, AppState>, save_id: String, console_id: Option<String>) -> CmdResult<()> {
    Ok(state.0.db.set_save_console(&save_id, console_id.as_deref())?)
}
#[tauri::command]
pub fn saves_console_links(state: State<'_, AppState>) -> CmdResult<Vec<(String, String)>> {
    Ok(state.0.db.save_console_links()?)
}
#[tauri::command]
pub fn saves_history(state: State<'_, AppState>) -> CmdResult<Vec<SaveEvent>> {
    Ok(state.0.db.recent_save_events(&[], 200)?)
}
