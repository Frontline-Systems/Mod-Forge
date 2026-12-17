//! Games Library V2 and per-game dashboard commands. Each works on an installation id and
//! re-validates the folder at the moment of use.

use crate::state::AppState;
use crate::studio::{blocking, progress_to};
use mf_core::{safety, Error};
use mf_db::{Installation, LaunchLogRecord, SettingsChange};
use mf_games::{adapter_for, adapters, SystemLocator};
use mf_manage::{launch, prelaunch, scan, settings};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State};

type CmdResult<T> = Result<T, Error>;

fn lock_err<T>(_: T) -> Error {
    Error::Other("internal lock error".into())
}

fn inst_of(st: &AppState, id: i64) -> CmdResult<Installation> {
    let inst = st.0.db.get_installation(id)?;
    safety::require_clean_absolute(Path::new(&inst.path), "The game folder")?;
    Ok(inst)
}

// ------------------------------------------------------------------ library

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardInstall {
    #[serde(flatten)]
    inst: Installation,
    installed_mods: usize,
    folder_exists: bool,
    /// Live result of validating the folder right now.
    valid: bool,
    /// Short reasons when not valid.
    problems: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardGame {
    id: &'static str,
    name: &'static str,
    description: &'static str,
    installations: Vec<CardInstall>,
}

#[tauri::command]
pub async fn games_overview(state: State<'_, AppState>) -> CmdResult<Vec<CardGame>> {
    let st = state.inner().clone();
    blocking(move || {
        let all = st.0.db.list_installations()?;
        let mut out = Vec::new();
        for a in adapters() {
            let info = a.info();
            let mut installations = Vec::new();
            for inst in all.iter().filter(|i| i.game_id == info.id) {
                let p = Path::new(&inst.path);
                let exists = p.is_dir();
                let v = if exists { Some(a.validate(p)) } else { None };
                let valid = v.as_ref().map(|v| v.valid).unwrap_or(false);
                let problems = match &v {
                    None => vec!["The folder was not found. It may have moved or been uninstalled.".to_string()],
                    Some(v) => v.checks.iter().filter(|c| c.required && !c.passed).map(|c| c.label.clone()).collect(),
                };
                installations.push(CardInstall { installed_mods: scan::installed_mod_count(&st.0.db, inst)?, inst: inst.clone(), folder_exists: exists, valid, problems });
            }
            out.push(CardGame { id: info.id, name: info.name, description: info.description, installations });
        }
        Ok(out)
    })
    .await
}

#[tauri::command]
pub async fn scan_preview(state: State<'_, AppState>) -> CmdResult<Vec<scan::Discovery>> {
    let st = state.inner().clone();
    blocking(move || {
        let r = scan::preview(&st.0.db, &SystemLocator)?;
        st.0.activity("info", "games", &format!("Scan found {} installation(s); none added yet", r.len()));
        Ok(r)
    })
    .await
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanItem {
    game_id: String,
    path: String,
    origin: String,
}

#[tauri::command]
pub async fn scan_add(state: State<'_, AppState>, items: Vec<ScanItem>) -> CmdResult<usize> {
    let st = state.inner().clone();
    blocking(move || {
        let list: Vec<_> = items.into_iter().map(|i| (i.game_id, i.path, i.origin)).collect();
        let added = scan::add_selected(&st.0.db, &list)?;
        st.0.activity("info", "games", &format!("{} game(s) added from the scan", added.len()));
        Ok(added.len())
    })
    .await
}

#[tauri::command]
pub fn identify_folder(state: State<'_, AppState>, path: String) -> CmdResult<scan::Identified> {
    scan::identify(&state.0.db, &path)
}

#[tauri::command]
pub fn add_game(state: State<'_, AppState>, game_id: String, path: String) -> CmdResult<Installation> {
    let i = scan::add_manual(&state.0.db, &game_id, &path)?;
    state.0.activity("info", "games", &format!("{game_id} folder added manually"));
    Ok(i)
}

#[tauri::command]
pub fn locate_folder(state: State<'_, AppState>, installation_id: i64, path: String) -> CmdResult<Installation> {
    let i = scan::relocate(&state.0.db, installation_id, &path)?;
    state.0.activity("info", "games", &format!("{} folder changed (no game files were touched)", i.game_id));
    Ok(i)
}

// ---------------------------------------------------------------- dashboard

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    installation: Installation,
    name: &'static str,
    description: &'static str,
    installed_mods: usize,
    folder_valid: bool,
    /// "verified" when the folder still matches the game's markers; this is not a file-integrity check.
    verification: &'static str,
    verification_note: &'static str,
    /// Executable version is not read; shown as unavailable rather than guessed.
    game_version: Option<String>,
    updates_available: usize,
    graphics_status: &'static str,
}

#[tauri::command]
pub async fn game_summary(state: State<'_, AppState>, installation_id: i64) -> CmdResult<Summary> {
    let st = state.inner().clone();
    blocking(move || {
        let inst = inst_of(&st, installation_id)?;
        let a = adapter_for(&inst.game_id).ok_or_else(|| Error::Invalid("Unknown game".into()))?;
        let p = Path::new(&inst.path);
        let valid = p.is_dir() && a.validate(p).valid;
        let info = a.info();
        let updates = if valid { mf_installer::update::find(&st.0.db, &inst.game_id)?.len() } else { 0 };
        Ok(Summary {
            installed_mods: scan::installed_mod_count(&st.0.db, &inst)?,
            installation: inst.clone(), name: info.name, description: info.description, folder_valid: valid,
            verification: if valid { "markers-match" } else { "failed" },
            verification_note: if valid { "The folder still matches this game and edition. File integrity is not verified." } else { "The folder is missing or no longer matches this game." },
            game_version: None, updates_available: updates,
            graphics_status: settings::adapter_for(&inst.game_id).map(|a| a.status).unwrap_or("research-required"),
        })
    })
    .await
}

// ---------------------------------------------------------------- graphics

fn settings_file(app: &AppHandle, a: &settings::Adapter) -> (Vec<PathBuf>, Option<PathBuf>) {
    let docs = app.path().document_dir().ok();
    let searched: Vec<PathBuf> = docs.map(|d| settings::candidates(a, &d)).unwrap_or_default();
    let found = searched.iter().find(|p| p.is_file()).cloned();
    (searched, found)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphicsView {
    supported: bool,
    status: &'static str,
    summary: String,
    file: Option<String>,
    searched: Vec<String>,
    settings: Vec<settings::SettingView>,
    error: Option<String>,
    restorable: Vec<SettingsChange>,
}

#[tauri::command]
pub async fn graphics_read(app: AppHandle, state: State<'_, AppState>, installation_id: i64) -> CmdResult<GraphicsView> {
    let st = state.inner().clone();
    blocking(move || {
        let inst = inst_of(&st, installation_id)?;
        let Some(a) = settings::adapter_for(&inst.game_id) else {
            return Ok(GraphicsView { supported: false, status: "research-required", summary: settings::unavailable_reason(&inst.game_id).into(), file: None, searched: vec![], settings: vec![], error: None, restorable: vec![] });
        };
        let (searched, found) = settings_file(&app, &a);
        let restorable = st.0.db.list_settings_changes(inst.id, 20)?.into_iter().filter(|c| c.kind == "apply" && c.outcome == "succeeded" && !c.restored).collect();
        let (list, error) = match &found {
            Some(f) => match std::fs::read_to_string(f) {
                Ok(x) => (settings::read_view(&a, &x), None),
                Err(e) => (vec![], Some(format!("The settings file could not be read: {e}"))),
            },
            None => (vec![], Some("The settings file was not found. Start the game once so it creates it, then reopen this page.".into())),
        };
        Ok(GraphicsView {
            supported: true, status: a.status, summary: a.summary.into(), file: found.map(|f| f.to_string_lossy().into_owned()),
            searched: searched.iter().map(|p| p.to_string_lossy().into_owned()).collect(), settings: list, error, restorable,
        })
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphicsPlanView {
    plan_id: String,
    file: String,
    changes: Vec<settings::Change>,
}

#[tauri::command]
pub async fn graphics_plan(app: AppHandle, state: State<'_, AppState>, installation_id: i64, changes: Vec<(String, String)>) -> CmdResult<GraphicsPlanView> {
    let st = state.inner().clone();
    blocking(move || {
        let inst = inst_of(&st, installation_id)?;
        let a = settings::adapter_for(&inst.game_id).ok_or_else(|| Error::Blocked(settings::unavailable_reason(&inst.game_id).into()))?;
        let (_, found) = settings_file(&app, &a);
        let file = found.ok_or_else(|| Error::NotFound("The settings file was not found.".into()))?;
        let plan = settings::plan(&inst, &a, &file, &changes)?;
        let view = GraphicsPlanView { plan_id: plan.id.clone(), file: file.to_string_lossy().into_owned(), changes: plan.changes.clone() };
        let mut plans = st.0.studio_plans.lock().map_err(lock_err)?;
        if plans.graphics.len() >= 10 {
            plans.graphics.clear();
        }
        plans.graphics.insert(plan.id.clone(), plan);
        Ok(view)
    })
    .await
}

#[tauri::command]
pub async fn graphics_apply(app: AppHandle, state: State<'_, AppState>, plan_id: String, confirmed: bool) -> CmdResult<String> {
    if !confirmed {
        return Err(Error::Blocked("Applying settings needs explicit confirmation".into()));
    }
    let st = state.inner().clone();
    let plan = st.0.studio_plans.lock().map_err(lock_err)?.graphics.remove(&plan_id).ok_or_else(|| Error::NotFound("That preview has expired. Preview it again.".into()))?;
    blocking(move || {
        let a = settings::adapter_for(&plan.game_id).ok_or_else(|| Error::Blocked("No adapter for this game".into()))?;
        let mut cb = progress_to(&app);
        let r = settings::apply(&st.0.db, &a, &plan, &st.0.backup_root(), true, &mut cb);
        st.0.activity(if r.is_ok() { "info" } else { "error" }, "games", &format!("Graphics settings apply for {}: {}", plan.game_id, r.as_ref().map(|s| s.as_str()).unwrap_or("failed")));
        r
    })
    .await
}

#[tauri::command]
pub fn graphics_history(state: State<'_, AppState>, installation_id: i64) -> CmdResult<Vec<SettingsChange>> {
    state.0.db.list_settings_changes(installation_id, 50)
}

#[tauri::command]
pub async fn graphics_restore(state: State<'_, AppState>, installation_id: i64, change_id: String, confirmed: bool) -> CmdResult<String> {
    let st = state.inner().clone();
    blocking(move || {
        let inst = inst_of(&st, installation_id)?;
        let r = settings::restore_change(&st.0.db, &inst, &change_id, &st.0.backup_root(), confirmed)?;
        st.0.activity("info", "games", &format!("Graphics settings restored for {}", inst.game_id));
        Ok(r)
    })
    .await
}

// ------------------------------------------------------------------- launch

#[tauri::command]
pub fn launch_config(state: State<'_, AppState>, installation_id: i64) -> CmdResult<launch::LaunchConfig> {
    let inst = inst_of(&state, installation_id)?;
    launch::config(&state.0.db, &inst)
}

#[tauri::command]
pub fn launch_save(state: State<'_, AppState>, installation_id: i64, exe: String, args: Vec<String>, block_on_failed: bool) -> CmdResult<()> {
    let inst = inst_of(&state, installation_id)?;
    launch::save(&state.0.db, &inst, &exe, &args, block_on_failed)
}

fn settings_readable(app: &AppHandle, game_id: &str) -> Option<bool> {
    let a = settings::adapter_for(game_id)?;
    let (_, f) = settings_file(app, &a);
    Some(f.map(|f| std::fs::read_to_string(f).is_ok()).unwrap_or(false))
}

#[tauri::command]
pub async fn prelaunch_run(app: AppHandle, state: State<'_, AppState>, installation_id: i64, pending_settings: bool) -> CmdResult<prelaunch::Report> {
    let st = state.inner().clone();
    blocking(move || {
        let inst = inst_of(&st, installation_id)?;
        let readable = settings_readable(&app, &inst.game_id);
        prelaunch::run(&st.0.db, &inst, readable, pending_settings)
    })
    .await
}

/// Starts the game. `acknowledged` means the user reviewed the pre-launch results and chose to continue.
#[tauri::command]
pub async fn game_launch(app: AppHandle, state: State<'_, AppState>, installation_id: i64, pending_settings: bool, acknowledged: bool) -> CmdResult<launch::LaunchResult> {
    let st = state.inner().clone();
    blocking(move || {
        let inst = inst_of(&st, installation_id)?;
        let readable = settings_readable(&app, &inst.game_id);
        let rep = prelaunch::run(&st.0.db, &inst, readable, pending_settings)?;
        if !rep.can_continue {
            return Err(Error::Blocked(rep.block_reason.unwrap_or_else(|| "The game cannot be launched.".into())));
        }
        if (rep.failed > 0 || rep.warnings > 0) && !acknowledged {
            return Err(Error::Blocked("Review the pre-launch results and choose Continue to Game.".into()));
        }
        let r = launch::launch(&st.0.db, &inst);
        match &r {
            Ok(l) => st.0.activity("info", "games", &format!("Started {} (process {})", inst.game_id, l.pid)),
            Err(e) => st.0.activity("error", "games", &format!("Launching {} failed: {e}", inst.game_id)),
        }
        r
    })
    .await
}

#[tauri::command]
pub fn launch_history(state: State<'_, AppState>, installation_id: i64) -> CmdResult<Vec<LaunchLogRecord>> {
    state.0.db.list_launch_log(installation_id, 30)
}

// ------------------------------------------------------------------- covers
// Game artwork is chosen by the user. ModForge does not download or bundle official artwork.

const COVER_MAX_BYTES: u64 = 8 * 1024 * 1024;

fn covers_dir(st: &AppState) -> PathBuf {
    st.0.paths.data_dir.join("covers")
}

/// Identify an image by its first bytes (never by file name). Returns (extension, mime).
fn sniff_image(head: &[u8]) -> Option<(&'static str, &'static str)> {
    if head.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some(("png", "image/png"))
    } else if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(("jpg", "image/jpeg"))
    } else if head.len() >= 12 && &head[0..4] == b"RIFF" && &head[8..12] == b"WEBP" {
        Some(("webp", "image/webp"))
    } else {
        None
    }
}

fn cover_game_ok(game_id: &str) -> CmdResult<()> {
    if adapters().iter().any(|a| a.info().id == game_id) {
        Ok(())
    } else {
        Err(Error::Other("That is not a supported game.".into()))
    }
}

fn remove_covers(dir: &Path, game_id: &str) {
    for ext in ["png", "jpg", "webp"] {
        let _ = std::fs::remove_file(dir.join(format!("{game_id}.{ext}")));
    }
}

/// Every saved cover as a data URL, keyed by game id.
#[tauri::command]
pub async fn covers_all(state: State<'_, AppState>) -> CmdResult<std::collections::HashMap<String, String>> {
    use base64::Engine;
    let dir = covers_dir(&state);
    blocking(move || {
        let mut out = std::collections::HashMap::new();
        for a in adapters() {
            let id = a.info().id;
            for (ext, mime) in [("png", "image/png"), ("jpg", "image/jpeg"), ("webp", "image/webp")] {
                if let Ok(bytes) = std::fs::read(dir.join(format!("{id}.{ext}"))) {
                    let b = base64::engine::general_purpose::STANDARD.encode(bytes);
                    out.insert(id.to_string(), format!("data:{mime};base64,{b}"));
                    break;
                }
            }
        }
        Ok(out)
    })
    .await
}

/// Copy a user-chosen image in as this game's cover. The original is never changed.
#[tauri::command]
pub async fn cover_set(state: State<'_, AppState>, game_id: String, path: String) -> CmdResult<()> {
    use std::io::Read;
    cover_game_ok(&game_id)?;
    let src = PathBuf::from(&path);
    safety::require_clean_absolute(&src, "The image")?;
    let dir = covers_dir(&state);
    blocking(move || {
        let meta = std::fs::metadata(&src).map_err(|_| Error::Other("That image could not be read.".into()))?;
        if !meta.is_file() {
            return Err(Error::Other("Choose an image file.".into()));
        }
        if meta.len() > COVER_MAX_BYTES {
            return Err(Error::Other("That image is larger than 8 MB. Choose a smaller one.".into()));
        }
        let mut head = [0u8; 16];
        let n = std::fs::File::open(&src).and_then(|mut f| f.read(&mut head)).map_err(|_| Error::Other("That image could not be read.".into()))?;
        let (ext, _) = sniff_image(&head[..n]).ok_or_else(|| Error::Other("That is not a PNG, JPEG or WebP image.".into()))?;
        std::fs::create_dir_all(&dir).map_err(|e| Error::Other(format!("Could not create the covers folder: {e}")))?;
        remove_covers(&dir, &game_id);
        std::fs::copy(&src, dir.join(format!("{game_id}.{ext}"))).map_err(|e| Error::Other(format!("Could not save the image: {e}")))?;
        Ok(())
    })
    .await
}

/// Go back to the built-in placeholder. Only ModForge's own copy is removed.
#[tauri::command]
pub async fn cover_clear(state: State<'_, AppState>, game_id: String) -> CmdResult<()> {
    cover_game_ok(&game_id)?;
    let dir = covers_dir(&state);
    blocking(move || {
        remove_covers(&dir, &game_id);
        Ok(())
    })
    .await
}

#[cfg(test)]
mod cover_tests {
    use super::sniff_image;

    #[test]
    fn recognises_images_by_content_not_name() {
        assert_eq!(sniff_image(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0]).map(|x| x.0), Some("png"));
        assert_eq!(sniff_image(&[0xFF, 0xD8, 0xFF, 0xE0]).map(|x| x.0), Some("jpg"));
        assert_eq!(sniff_image(b"RIFF\0\0\0\0WEBPVP8 ").map(|x| x.0), Some("webp"));
        assert!(sniff_image(b"MZ\x90\0 not an image").is_none());
        assert!(sniff_image(b"<svg xmlns=").is_none());
    }
}
