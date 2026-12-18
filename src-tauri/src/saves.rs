//! Save Studio commands (Phase 3). Narrow and validated, like the rest. Saves are referenced by id.
//! Backup and restore reuse the Phase 1 engine through the existing commands.

use crate::commands;
use crate::state::AppState;
use mf_backup::{BackupPlan, BackupResult, RestoreResult};
use mf_core::Error;
use mf_db::{BackupRecord, SaveEvent, SaveRecord, SaveStats};
use mf_saves::compare::Comparison;
use mf_saves::{Inspection, ScanReport};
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
    recent_imports: Vec<SaveEvent>,
    recent_exports: Vec<SaveEvent>,
    recent_activity: Vec<SaveEvent>,
}

#[tauri::command]
pub fn saves_overview(state: State<'_, AppState>) -> CmdResult<SavesOverview> {
    let db = &state.0.db;
    Ok(SavesOverview {
        stats: db.save_stats()?,
        recent_imports: db.recent_save_events(&["import"], 5)?,
        recent_exports: db.recent_save_events(&["export"], 5)?,
        recent_activity: db.recent_save_events(&[], 8)?,
    })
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
pub async fn saves_import(state: State<'_, AppState>, path: String, game_id: Option<String>) -> CmdResult<SaveRecord> {
    let st = state.inner().clone();
    blocking(move || {
        let rec = mf_saves::import(&st.0.db, &st.0.saves_imports_root(), Path::new(&path), game_id.as_deref())?;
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

// ----- history -----
#[tauri::command]
pub fn saves_history(state: State<'_, AppState>) -> CmdResult<Vec<SaveEvent>> {
    Ok(state.0.db.recent_save_events(&[], 200)?)
}

// ----- opened tracking -----
/// Record that the user opened a save in Save Studio (ModForge history only; never touches the save).
#[tauri::command]
pub fn saves_touch(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    Ok(state.0.db.touch_save(&id)?)
}

#[tauri::command]
pub fn saves_recently_opened(state: State<'_, AppState>, limit: Option<usize>) -> CmdResult<Vec<mf_db::OpenedSave>> {
    Ok(state.0.db.recently_opened(limit.unwrap_or(8).min(50))?)
}

// ----- decoding (experimental, read-only, user-supplied key) -----
// The key is never bundled, logged, stored in the database or sent to the interface. It lives in one file in the app data folder.
fn key_path(st: &AppState) -> PathBuf { st.0.paths.data_dir.join("keys").join("gtav-pc.key") }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyStatus { present: bool, folder: String }

#[tauri::command]
pub fn saves_key_status(state: State<'_, AppState>) -> CmdResult<KeyStatus> {
    let p = key_path(&state);
    Ok(KeyStatus { present: p.is_file(), folder: p.parent().map(|d| d.display().to_string()).unwrap_or_default() })
}

/// Test a key file against a save you already have in ModForge, and keep it only if the save decodes as a block container.
#[tauri::command]
pub async fn saves_key_import(state: State<'_, AppState>, path: String) -> CmdResult<mf_saves::decode::DecodeReport> {
    let st = state.inner().clone();
    blocking(move || {
        let key = mf_saves::sgta::load_key_file(Path::new(&path))?;
        let sample = st.0.db.list_saves()?.into_iter().find(|s| s.game_id == "gta5-legacy" && !s.missing)
            .ok_or_else(|| Error::Invalid("Scan for a GTA V Legacy save first, so the key can be tested against it.".into()))?;
        let report = mf_saves::decode::decode(Path::new(&sample.path), &key)?;
        if !report.structure_ok {
            return Err(Error::Invalid("That key did not decode your save, so it was not kept.".into()));
        }
        let dest = key_path(&st);
        if let Some(dir) = dest.parent() { std::fs::create_dir_all(dir).map_err(|e| Error::Io { context: "Could not create the key folder".into(), source: e })?; }
        std::fs::write(&dest, &key).map_err(|e| Error::Io { context: "Could not store the key".into(), source: e })?;
        st.0.activity("info", "saves", "A save key was added (the key itself is never logged)");
        Ok(report)
    })
    .await
}

#[tauri::command]
pub fn saves_key_remove(state: State<'_, AppState>) -> CmdResult<()> {
    let p = key_path(&state);
    if p.is_file() { std::fs::remove_file(&p).map_err(|e| Error::Io { context: "Could not remove the key".into(), source: e })?; }
    state.0.activity("info", "saves", "The save key was removed");
    Ok(())
}

/// Decode a save read-only and report structure and integrity checks. No values are returned and nothing is written.
#[tauri::command]
pub async fn saves_decode(state: State<'_, AppState>, id: String) -> CmdResult<mf_saves::decode::DecodeReport> {
    let st = state.inner().clone();
    blocking(move || {
        let rec = st.0.db.get_save(&id)?;
        if rec.game_id != "gta5-legacy" { return Err(Error::Invalid("Decoding is only being developed for GTA V Legacy.".into())); }
        let key = mf_saves::sgta::load_key_file(&key_path(&st)).map_err(|_| Error::Invalid("No save key has been added yet (Save Studio Settings).".into()))?;
        mf_saves::decode::decode(Path::new(&rec.path), &key)
    })
    .await
}
