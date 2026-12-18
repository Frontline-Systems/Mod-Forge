//! Runtime Centre commands (Phase 4.1). Minimal on purpose: status, install from a file, remove, safe mode.
//! Nothing here touches game memory. The only contact with a running game is the local named pipe.
use crate::state::AppState;
use mf_core::Error;
use mf_runtime::bundle::Bundle;
use mf_runtime::installer::{self, Action, Inspection, Plan, VerifyItem};
use mf_runtime::protocol::{call, Request, Response, PIPE_NAME, PROTOCOL_VERSION};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State};

type CmdResult<T> = Result<T, Error>;
const ASI_NAME: &str = installer::ASI_NAME;
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeStatus {
    game_folder: Option<String>,
    game_running: Option<String>,
    asi_loader_present: bool,
    runtime_installed: bool,
    installed_hash: Option<String>,
    app_runtime_version: String,
    /// "gameNotRunning" | "noRuntime" | "connected" | "error"
    connection: String,
    connection_detail: String,
    status: Option<serde_json::Value>,
    diagnostics: Vec<String>,
    log_tail: Vec<String>,
    log_path: String,
    bundle: Option<BundleInfo>,
    bundle_error: Option<String>,
    inspection: Option<Inspection>,
    /// Bundled runtime differs from what ModForge installed earlier.
    update_available: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BundleInfo { version: String, asi_sha256: String, loader_bundled: bool, loader_version: Option<String>, loader_licence: Option<String>, loader_sha256: Option<String>, native_access: bool, editions: Vec<String>, known_builds: usize, commit: Option<String> }

fn runtime_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("ModForge").join("runtime")
}

#[cfg(windows)]
fn running_processes() -> Vec<String> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("tasklist").args(["/FO", "CSV", "/NH"]).creation_flags(0x0800_0000).output();
    match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout).lines().filter_map(|l| l.trim_start_matches('"').split('"').next().map(str::to_string)).collect(),
        Err(_) => vec![],
    }
}
#[cfg(not(windows))]
fn running_processes() -> Vec<String> { vec![] }

#[cfg(windows)]
fn connect() -> std::io::Result<std::fs::File> { std::fs::OpenOptions::new().read(true).write(true).open(PIPE_NAME) }
#[cfg(not(windows))]
fn connect() -> std::io::Result<std::fs::File> { let _ = PIPE_NAME; Err(std::io::Error::new(std::io::ErrorKind::NotFound, "Named pipes are only available on Windows.")) }

fn legacy_folder(st: &AppState) -> Option<PathBuf> {
    st.0.db.list_installations().ok()?.into_iter().find(|i| i.game_id == "gta5-legacy" && i.validated).map(|i| PathBuf::from(i.path))
}

/// The runtime bundle inside the installed app (or the source tree in development).
fn load_bundle(app: &AppHandle) -> std::result::Result<Bundle, String> {
    let dir = app.path().resolve("resources/runtime", tauri::path::BaseDirectory::Resource).ok().filter(|d| d.join("manifest.json").is_file())
        .or_else(|| Some(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/resources/runtime"))).filter(|d| d.join("manifest.json").is_file()))
        .ok_or_else(|| "This build of ModForge does not include the runtime.".to_string())?;
    Bundle::load(&dir, APP_VERSION).map_err(|e| e.to_string())
}

fn game_running() -> bool { running_processes().iter().any(|p| p.eq_ignore_ascii_case("GTA5.exe") || p.eq_ignore_ascii_case("GTA5_Enhanced.exe")) }

fn file_hash(p: &Path) -> Option<String> { std::fs::read(p).ok().map(|b| blake3::hash(&b).to_hex().to_string()) }

/// One short conversation with the in-game runtime. Returns the status JSON and diagnostics.
fn talk(set_safe: Option<bool>) -> Result<(serde_json::Value, Vec<String>), String> {
    let token = std::fs::read_to_string(runtime_dir().join("token")).map_err(|_| "The runtime has not written its connection token yet (start GTA V with the runtime installed).".to_string())?;
    let mut s = connect().map_err(|e| format!("No runtime is listening ({e})."))?;
    match call(&mut s, &Request::Hello { protocol: PROTOCOL_VERSION, token: token.trim().to_string() }).map_err(|e| e.to_string())? {
        Response::Hello { .. } => {}
        Response::Error { message, .. } => return Err(message),
        _ => return Err("Unexpected reply to hello.".into()),
    }
    if let Some(on) = set_safe { call(&mut s, &Request::SafeMode { on }).map_err(|e| e.to_string())?; }
    let st = call(&mut s, &Request::Status).map_err(|e| e.to_string())?;
    let status = match st { Response::Status { .. } => serde_json::to_value(&st).map_err(|e| e.to_string())?, Response::Error { message, .. } => return Err(message), _ => return Err("Unexpected reply to status.".into()) };
    let diag = match call(&mut s, &Request::Diagnostics).map_err(|e| e.to_string())? { Response::Diagnostics { lines } => lines, _ => vec![] };
    Ok((status, diag))
}

fn tail(p: &Path, n: usize) -> Vec<String> {
    std::fs::read_to_string(p).map(|t| { let v: Vec<String> = t.lines().map(str::to_string).collect(); v[v.len().saturating_sub(n)..].to_vec() }).unwrap_or_default()
}

#[tauri::command]
pub async fn runtime_status(app: AppHandle, state: State<'_, AppState>) -> CmdResult<RuntimeStatus> {
    let folder = legacy_folder(&state);
    let bundle = load_bundle(&app);
    tauri::async_runtime::spawn_blocking(move || {
        let mut r = RuntimeStatus { app_runtime_version: env!("CARGO_PKG_VERSION").into(), log_path: runtime_dir().join("runtime.log").display().to_string(), ..Default::default() };
        r.log_tail = tail(&runtime_dir().join("runtime.log"), 40);
        match &bundle {
            Ok(b) => r.bundle = Some(BundleInfo { version: b.manifest.runtime_version.clone(), asi_sha256: b.manifest.asi.sha256.clone(), loader_bundled: b.loader.is_some(), loader_version: b.manifest.loader.as_ref().map(|l| l.version.clone()), loader_licence: b.manifest.loader.as_ref().map(|l| l.licence.clone()), loader_sha256: b.manifest.loader.as_ref().map(|l| l.file.sha256.clone()), native_access: b.manifest.compat.native_access, editions: b.manifest.compat.editions.clone(), known_builds: b.manifest.compat.known_builds.len(), commit: b.manifest.commit.clone() }),
            Err(e) => r.bundle_error = Some(e.clone()),
        }
        if let (Some(f), Ok(b)) = (&folder, &bundle) {
            let ins = installer::inspect(f, b, &runtime_dir());
            r.update_available = ins.runtime == installer::FileState::OlderOurs;
            r.inspection = Some(ins);
        }
        if let Some(f) = &folder {
            r.game_folder = Some(f.display().to_string());
            r.asi_loader_present = f.join("dinput8.dll").is_file();
            r.runtime_installed = f.join(ASI_NAME).is_file();
            r.installed_hash = file_hash(&f.join(ASI_NAME)).map(|h| h.chars().take(24).collect());
        }
        r.game_running = running_processes().into_iter().find(|p| p.eq_ignore_ascii_case("GTA5.exe") || p.eq_ignore_ascii_case("GTA5_Enhanced.exe"));
        if r.game_running.is_none() { r.connection = "gameNotRunning".into(); r.connection_detail = "GTA V is not running.".into(); return Ok(r); }
        match talk(None) {
            Ok((s, d)) => { r.connection = "connected".into(); r.status = Some(s); r.diagnostics = d; }
            Err(e) if !r.runtime_installed => { r.connection = "noRuntime".into(); r.connection_detail = format!("The runtime is not installed. ({e})"); }
            Err(e) => { r.connection = "error".into(); r.connection_detail = e; }
        }
        Ok(r)
    }).await.map_err(|e| Error::Other(e.to_string()))?
}

#[tauri::command]
pub async fn runtime_safe_mode(on: bool) -> CmdResult<()> {
    tauri::async_runtime::spawn_blocking(move || talk(Some(on)).map(|_| ()).map_err(Error::Other)).await.map_err(|e| Error::Other(e.to_string()))?
}

/// What an action would do, shown to the user before anything is changed.
#[tauri::command]
pub async fn runtime_plan(app: AppHandle, state: State<'_, AppState>, action: Action) -> CmdResult<Plan> {
    let folder = legacy_folder(&state).ok_or_else(|| Error::Invalid("GTA V Legacy was not found. Add it under Games first.".into()))?;
    let bundle = load_bundle(&app).map_err(Error::Invalid)?;
    tauri::async_runtime::spawn_blocking(move || Ok(installer::plan(action, &folder, &bundle, &runtime_dir(), game_running()))).await.map_err(|e| Error::Other(e.to_string()))?
}

/// Apply an action the user has approved. Re-plans, backs up, verifies and rolls back on failure.
#[tauri::command]
pub async fn runtime_apply(app: AppHandle, state: State<'_, AppState>, action: Action, approved: bool) -> CmdResult<String> {
    let folder = legacy_folder(&state).ok_or_else(|| Error::Invalid("GTA V Legacy was not found. Add it under Games first.".into()))?;
    let bundle = load_bundle(&app).map_err(Error::Invalid)?;
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let noop = |_: &Path| -> mf_core::Result<()> { Ok(()) };
        match installer::apply(action, approved, &folder, &bundle, &runtime_dir(), game_running(), &noop) {
            Ok(a) => { st.0.activity("info", "runtime", &format!("Runtime {action:?}: {}", a.message)); Ok(a.message) }
            Err(e) => { st.0.activity("warn", "runtime", &format!("Runtime {action:?} did not complete: {e}")); Err(e) }
        }
    }).await.map_err(|e| Error::Other(e.to_string()))?
}

#[tauri::command]
pub async fn runtime_verify(app: AppHandle, state: State<'_, AppState>) -> CmdResult<Vec<VerifyItem>> {
    let folder = legacy_folder(&state).ok_or_else(|| Error::Invalid("GTA V Legacy was not found.".into()))?;
    let bundle = load_bundle(&app).map_err(Error::Invalid)?;
    tauri::async_runtime::spawn_blocking(move || Ok(installer::verify(&folder, &bundle))).await.map_err(|e| Error::Other(e.to_string()))?
}

/// Licence and attribution text for the bundled ASI loader.
#[tauri::command]
pub fn runtime_notices(app: AppHandle) -> CmdResult<String> {
    let b = load_bundle(&app).map_err(Error::Invalid)?;
    b.notices.ok_or_else(|| Error::Invalid("This build does not bundle a third-party component.".into()))
}

/// Open the runtime log folder in Explorer.
#[tauri::command]
pub fn runtime_open_logs() -> CmdResult<()> {
    let dir = runtime_dir();
    std::fs::create_dir_all(&dir).map_err(|e| Error::Io { context: "Could not create the folder".into(), source: e })?;
    #[cfg(windows)]
    { std::process::Command::new("explorer").arg(&dir).spawn().map_err(|e| Error::Io { context: "Could not open Explorer".into(), source: e })?; Ok(()) }
    #[cfg(not(windows))]
    { let _ = dir; Err(Error::Other("Opening folders is only supported on Windows".into())) }
}
