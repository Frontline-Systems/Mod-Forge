//! Runtime Centre commands (Phase 4.1). Minimal on purpose: status, install from a file, remove, safe mode.
//! Nothing here touches game memory. The only contact with a running game is the local named pipe.
use crate::state::AppState;
use mf_core::Error;
use mf_runtime::protocol::{call, Request, Response, PIPE_NAME, PROTOCOL_VERSION};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::State;

type CmdResult<T> = Result<T, Error>;
const ASI_NAME: &str = "modforge_runtime.asi";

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
}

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
pub async fn runtime_status(state: State<'_, AppState>) -> CmdResult<RuntimeStatus> {
    let folder = legacy_folder(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let mut r = RuntimeStatus { app_runtime_version: env!("CARGO_PKG_VERSION").into(), log_path: runtime_dir().join("runtime.log").display().to_string(), ..Default::default() };
        r.log_tail = tail(&runtime_dir().join("runtime.log"), 40);
        if let Some(f) = &folder {
            r.game_folder = Some(f.display().to_string());
            r.asi_loader_present = f.join("dinput8.dll").is_file();
            r.runtime_installed = f.join(ASI_NAME).is_file();
            r.installed_hash = file_hash(&f.join(ASI_NAME));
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

/// Copy a runtime file you point at into the game folder. Refuses while the game runs; keeps any previous file.
#[tauri::command]
pub async fn runtime_install(state: State<'_, AppState>, source: String) -> CmdResult<String> {
    let folder = legacy_folder(&state).ok_or_else(|| Error::Invalid("GTA V Legacy was not found. Add it under Games first.".into()))?;
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        if running_processes().iter().any(|p| p.eq_ignore_ascii_case("GTA5.exe")) { return Err(Error::Blocked("Close GTA V first.".into())); }
        let src = PathBuf::from(&source);
        if src.extension().map(|e| !e.eq_ignore_ascii_case("asi")).unwrap_or(true) { return Err(Error::Invalid("Choose the modforge_runtime.asi file.".into())); }
        let bytes = std::fs::read(&src).map_err(|e| Error::Io { context: "Could not read that file".into(), source: e })?;
        if bytes.len() < 1024 || &bytes[..2] != b"MZ" { return Err(Error::Invalid("That does not look like a Windows library.".into())); }
        let dest = folder.join(ASI_NAME);
        if dest.is_file() { let _ = std::fs::copy(&dest, folder.join(format!("{ASI_NAME}.previous"))); }
        std::fs::write(&dest, &bytes).map_err(|e| Error::Io { context: "Could not write into the game folder".into(), source: e })?;
        st.0.activity("info", "runtime", "ModForge runtime file installed");
        let note = if folder.join("dinput8.dll").is_file() { "Installed." } else { "Installed, but no ASI loader (dinput8.dll) was found in the game folder, so GTA V will not load it yet." };
        Ok(note.to_string())
    }).await.map_err(|e| Error::Other(e.to_string()))?
}

/// Move the runtime file out of the game folder (kept in the ModForge data folder, not deleted).
#[tauri::command]
pub async fn runtime_remove(state: State<'_, AppState>) -> CmdResult<String> {
    let folder = legacy_folder(&state).ok_or_else(|| Error::Invalid("GTA V Legacy was not found.".into()))?;
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        if running_processes().iter().any(|p| p.eq_ignore_ascii_case("GTA5.exe")) { return Err(Error::Blocked("Close GTA V first.".into())); }
        let f = folder.join(ASI_NAME);
        if !f.is_file() { return Ok("The runtime is not installed.".into()); }
        let keep = runtime_dir().join("removed"); std::fs::create_dir_all(&keep).map_err(|e| Error::Io { context: "Could not create the keep folder".into(), source: e })?;
        let to = keep.join(format!("{}-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0), ASI_NAME));
        std::fs::copy(&f, &to).and_then(|_| std::fs::remove_file(&f)).map_err(|e| Error::Io { context: "Could not move the runtime file".into(), source: e })?;
        st.0.activity("info", "runtime", "ModForge runtime file removed");
        Ok(format!("Removed. A copy is kept at {}.", to.display()))
    }).await.map_err(|e| Error::Other(e.to_string()))?
}
