//! Runtime Centre commands (Phase 4.1). Minimal on purpose: status, install from a file, remove, safe mode.
//! Nothing here touches game memory. The only contact with a running game is the local named pipe.
use crate::state::AppState;
use mf_core::Error;
use mf_runtime::bundle::Bundle;
use mf_runtime::installer::{self, Action, Inspection, Plan, VerifyItem};
use mf_runtime::loaded::{self, Connection};
use mf_runtime::protocol::{call, Identity, Request, Response, PIPE_NAME, PROTOCOL_VERSION};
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
    /// ModForge itself is running with administrator rights.
    elevated: bool,
    /// What the runtime inside GTA V says about itself (version + file hash), compared with the bundled and installed files.
    loaded: Option<loaded::Verdict>,
    loaded_text: String,
    loaded_needs_attention: bool,
    loaded_identity: Option<Identity>,
    /// What the last GTA V session recorded in loaded.json (the runtime writes it when it starts).
    last_session: Option<Identity>,
    /// The loader in the game folder, classified (missing / current / older ModForge build / third-party).
    loader: Option<mf_runtime::loader_switch::Status>,
    /// What the single Install or update action would do right now.
    auto_label: String,
    auto_up_to_date: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BundleInfo { version: String, asi_sha256: String, loader_version: Option<String>, loader_sha256: Option<String>, native_access: bool, editions: Vec<String>, known_builds: usize, commit: Option<String> }

pub(crate) fn runtime_dir() -> PathBuf {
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

pub(crate) fn legacy_folder(st: &AppState) -> Option<PathBuf> {
    st.0.db.list_installations().ok()?.into_iter().find(|i| i.game_id == "gta5-legacy" && i.validated).map(|i| PathBuf::from(i.path))
}

/// The runtime bundle inside the installed app (or the source tree in development).
fn load_bundle(app: &AppHandle) -> std::result::Result<Bundle, String> { load_bundle_in(app.path().resolve("resources/runtime", tauri::path::BaseDirectory::Resource).ok()) }

/// Same, from a known resource folder. The elevated helper has no app window, so it looks beside its own program file (which it shares with the app).
pub(crate) fn load_bundle_in(resource_dir: Option<PathBuf>) -> std::result::Result<Bundle, String> {
    let dir = resource_dir.filter(|d| d.join("manifest.json").is_file())
        .or_else(|| Some(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/resources/runtime"))).filter(|d| d.join("manifest.json").is_file()))
        .ok_or_else(|| "This build of ModForge does not include the runtime.".to_string())?;
    Bundle::load(&dir, APP_VERSION).map_err(|e| e.to_string())
}

pub(crate) fn game_running() -> bool { running_processes().iter().any(|p| p.eq_ignore_ascii_case("GTA5.exe") || p.eq_ignore_ascii_case("GTA5_Enhanced.exe")) }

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

/// loaded.json: written by the runtime when it starts inside GTA V (absent for runtimes older than 0.4.27).
fn read_loaded_json() -> Option<Identity> { serde_json::from_slice(&std::fs::read(runtime_dir().join("loaded.json")).ok()?).ok() }

#[tauri::command]
pub async fn runtime_status(app: AppHandle, state: State<'_, AppState>) -> CmdResult<RuntimeStatus> {
    let folder = legacy_folder(&state);
    let bundle = load_bundle(&app);
    tauri::async_runtime::spawn_blocking(move || {
        let mut r = RuntimeStatus { app_runtime_version: env!("CARGO_PKG_VERSION").into(), log_path: runtime_dir().join("runtime.log").display().to_string(), ..Default::default() };
        r.log_tail = tail(&runtime_dir().join("runtime.log"), 40);
        r.elevated = is_elevated();
        match &bundle {
            Ok(b) => r.bundle = Some(BundleInfo { version: b.manifest.runtime_version.clone(), asi_sha256: b.manifest.asi.sha256.clone(), loader_version: b.manifest.modforge_loader.as_ref().map(|l| l.version.clone()), loader_sha256: b.manifest.modforge_loader.as_ref().map(|l| l.file.sha256.clone()), native_access: b.manifest.compat.native_access, editions: b.manifest.compat.editions.clone(), known_builds: b.manifest.compat.known_builds.len(), commit: b.manifest.commit.clone() }),
            Err(e) => r.bundle_error = Some(e.clone()),
        }
        if let (Some(f), Ok(b)) = (&folder, &bundle) {
            // No write probe here: this runs every few seconds and must not create files in the game folder. Writability is checked when a plan is made.
            let ins = installer::inspect_with(f, b, &runtime_dir(), &|_| Ok(()));
            r.update_available = ins.runtime_outdated;
            r.inspection = Some(ins);
            r.loader = Some(mf_runtime::loader_switch::status(f, b, &runtime_dir()));
            let ap = installer::plan_auto_with(f, b, &runtime_dir(), false, &|_| Ok(()));
            r.auto_label = ap.label; r.auto_up_to_date = ap.up_to_date;
        }
        if let Some(f) = &folder {
            r.game_folder = Some(f.display().to_string());
            r.asi_loader_present = f.join("dinput8.dll").is_file();
            r.runtime_installed = f.join(ASI_NAME).is_file();
            r.installed_hash = file_hash(&f.join(ASI_NAME)).map(|h| h.chars().take(24).collect());
        }
        r.game_running = running_processes().into_iter().find(|p| p.eq_ignore_ascii_case("GTA5.exe") || p.eq_ignore_ascii_case("GTA5_Enhanced.exe"));
        if r.game_running.is_none() {
            r.connection = "gameNotRunning".into(); r.connection_detail = "GTA V is not running.".into();
            r.last_session = read_loaded_json();
            let installed_sha = folder.as_ref().and_then(|f| std::fs::read(f.join(ASI_NAME)).ok()).map(|b| mf_runtime::bundle::sha256_hex(&b));
            if let Ok(b) = &bundle { let v = loaded::judge(installed_sha.as_deref(), &b.manifest.asi.sha256, &Connection::GameClosed, r.last_session.as_ref()); r.loaded_text = v.sentence(&b.manifest.runtime_version); r.loaded_needs_attention = v.needs_attention(); r.loaded = Some(v); }
            return Ok(r);
        }
        r.last_session = read_loaded_json();
        let installed_sha = folder.as_ref().and_then(|f| std::fs::read(f.join(ASI_NAME)).ok()).map(|b| mf_runtime::bundle::sha256_hex(&b));
        let conn = match talk(None) {
            Ok((s, d)) => {
                r.connection = "connected".into(); r.diagnostics = d;
                let ident = s.get("identity").filter(|v| !v.is_null()).and_then(|v| serde_json::from_value::<Identity>(v.clone()).ok());
                r.status = Some(s);
                match ident { Some(i) => { r.loaded_identity = Some(i.clone()); Connection::Reported(i) } None => Connection::Unreported }
            }
            Err(e) if !r.runtime_installed => { r.connection = "noRuntime".into(); r.connection_detail = format!("The runtime is not installed. ({e})"); Connection::Silent }
            Err(e) => { r.connection = "error".into(); r.connection_detail = e; Connection::Silent }
        };
        if let Ok(b) = &bundle { let v = loaded::judge(installed_sha.as_deref(), &b.manifest.asi.sha256, &conn, r.last_session.as_ref()); r.loaded_text = v.sentence(&b.manifest.runtime_version); r.loaded_needs_attention = v.needs_attention(); r.loaded = Some(v); }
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
    if !approved { return Err(Error::Blocked("This needs your approval first.".into())); }
    let folder = legacy_folder(&state).ok_or_else(|| Error::Invalid("GTA V Legacy was not found. Add it under Games first.".into()))?;
    let bundle = load_bundle(&app).map_err(Error::Invalid)?;
    let st = state.inner().clone();
    let first = tauri::async_runtime::spawn_blocking(move || exec_action(&st, &bundle, &folder, action)).await.map_err(|e| Error::Other(e.to_string()))?;
    crate::elevate::retry(&app, state.inner(), mf_core::elevate::Op::RuntimeAction { action: action_word(action).into() }, first).await
}

pub(crate) fn action_word(a: Action) -> &'static str { match a { Action::Install => "install", Action::Update => "update", Action::Repair => "repair", Action::Uninstall => "uninstall" } }
pub(crate) fn action_from(w: &str) -> Option<Action> { match w { "install" => Some(Action::Install), "update" => Some(Action::Update), "repair" => Some(Action::Repair), "uninstall" => Some(Action::Uninstall), _ => None } }

pub(crate) fn exec_action(st: &AppState, bundle: &Bundle, folder: &Path, action: Action) -> CmdResult<String> {
    let noop = |_: &Path| -> mf_core::Result<()> { Ok(()) };
    match installer::apply(action, true, folder, bundle, &runtime_dir(), game_running(), &noop) {
        Ok(a) => { st.0.activity("info", "runtime", &format!("Runtime {action:?}: {}", a.message)); Ok(a.message) }
        Err(e) => { if !mf_core::elevate::is_permission_denied(&e) { st.0.activity("warn", "runtime", &format!("Runtime {action:?} did not complete: {e}")); } Err(e) }
    }
}

pub(crate) fn exec_auto(st: &AppState, bundle: &Bundle, folder: &Path, typed: &str) -> CmdResult<String> {
    let noop = |_: &Path| -> mf_core::Result<()> { Ok(()) };
    match installer::apply_auto(true, typed, folder, bundle, &runtime_dir(), game_running(), &noop) {
        Ok(a) => { st.0.activity("info", "runtime", &format!("Install or update: {}", a.message)); Ok(a.message) }
        Err(e) => { if !mf_core::elevate::is_permission_denied(&e) { st.0.activity("warn", "runtime", &format!("Install or update did not complete: {e}")); } Err(e) }
    }
}

pub(crate) fn exec_loader_restore(st: &AppState) -> CmdResult<String> {
    let folder = legacy_folder(st).ok_or_else(|| Error::Invalid("GTA V Legacy was not found.".into()))?;
    let r = loader_switch::restore_previous(&folder, &runtime_dir(), game_running());
    match &r { Ok(m) => st.0.activity("info", "runtime", &format!("Loader restore: {m}")), Err(e) => st.0.activity("warn", "runtime", &format!("Loader restore did not complete: {e}")) }
    r
}

#[tauri::command]
pub async fn runtime_verify(app: AppHandle, state: State<'_, AppState>) -> CmdResult<Vec<VerifyItem>> {
    let folder = legacy_folder(&state).ok_or_else(|| Error::Invalid("GTA V Legacy was not found.".into()))?;
    let bundle = load_bundle(&app).map_err(Error::Invalid)?;
    tauri::async_runtime::spawn_blocking(move || Ok(installer::verify(&folder, &bundle, &runtime_dir()))).await.map_err(|e| Error::Other(e.to_string()))?
}

/// What the single Install or update action would do, shown before anything is changed.
#[tauri::command]
pub async fn runtime_auto_plan(app: AppHandle, state: State<'_, AppState>) -> CmdResult<installer::AutoPlan> {
    let folder = legacy_folder(&state).ok_or_else(|| Error::Invalid("GTA V Legacy was not found. Add it under Games first.".into()))?;
    let bundle = load_bundle(&app).map_err(Error::Invalid)?;
    tauri::async_runtime::spawn_blocking(move || Ok(installer::plan_auto(&folder, &bundle, &runtime_dir(), game_running()))).await.map_err(|e| Error::Other(e.to_string()))?
}

/// Install or update the ModForge Loader and runtime together. A third-party loader is migrated only when `typed` is the confirm word.
#[tauri::command]
pub async fn runtime_auto_apply(app: AppHandle, state: State<'_, AppState>, approved: bool, typed: String) -> CmdResult<String> {
    if !approved { return Err(Error::Blocked("This needs your approval first.".into())); }
    let folder = legacy_folder(&state).ok_or_else(|| Error::Invalid("GTA V Legacy was not found. Add it under Games first.".into()))?;
    let bundle = load_bundle(&app).map_err(Error::Invalid)?;
    let st = state.inner().clone();
    let t2 = typed.clone();
    let first = tauri::async_runtime::spawn_blocking(move || exec_auto(&st, &bundle, &folder, &t2)).await.map_err(|e| Error::Other(e.to_string()))?;
    crate::elevate::retry(&app, state.inner(), mf_core::elevate::Op::RuntimeAuto { typed }, first).await
}

/// Whether ModForge is running as administrator (High integrity level). Computed once.
pub(crate) fn is_elevated() -> bool {
    static E: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *E.get_or_init(|| {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            std::process::Command::new("whoami").arg("/groups").creation_flags(0x0800_0000).output()
                .map(|o| String::from_utf8_lossy(&o.stdout).contains("S-1-16-12288")).unwrap_or(false)
        }
        #[cfg(not(windows))]
        { false }
    })
}

fn redact(s: &str) -> String {
    let mut out = s.to_string();
    for var in ["USERPROFILE", "LOCALAPPDATA"] {
        if let Some(v) = std::env::var_os(var) { let v = v.to_string_lossy().to_string(); if v.len() > 3 { out = out.replace(&v, &format!("%{var}%")); } }
    }
    if let Some(u) = std::env::var_os("USERNAME") { let u = u.to_string_lossy().to_string(); if u.len() > 2 { out = out.replace(&u, "<user>"); } }
    out
}

/// Write a plain-text diagnostics report (versions, hashes, state, recent log) next to the runtime log and show it in Explorer.
/// Personal folder and user names are replaced with placeholders. Nothing is sent anywhere.
#[tauri::command]
pub async fn runtime_export_diagnostics(app: AppHandle, state: State<'_, AppState>) -> CmdResult<String> {
    let folder = legacy_folder(&state);
    let bundle = load_bundle(&app);
    tauri::async_runtime::spawn_blocking(move || {
        let mut t = String::new();
        let mut line = |s: String| { t.push_str(&s); t.push('\n'); };
        line(format!("ModForge runtime diagnostics, app {APP_VERSION}"));
        line(format!("Windows: {}", windows_version()));
        line(format!("ModForge running as administrator: {}", is_elevated()));
        line(format!("GTA V process: {}", running_processes().into_iter().find(|p| p.eq_ignore_ascii_case("GTA5.exe") || p.eq_ignore_ascii_case("GTA5_Enhanced.exe")).unwrap_or_else(|| "not running".into())));
        match &bundle {
            Ok(b) => {
                line(format!("Bundled runtime {} (protocol {}), asi sha256 {}", b.manifest.runtime_version, b.manifest.protocol, b.manifest.asi.sha256));
                match &b.manifest.modforge_loader { Some(l) => line(format!("Bundled ModForge Loader (experimental) {}, sha256 {}", l.version, l.file.sha256)), None => line("Bundled ModForge Loader: MISSING".into()) }
                line(format!("Compat: editions {:?}, verified builds {}, native access {}", b.manifest.compat.editions, b.manifest.compat.known_builds.len(), b.manifest.compat.native_access));
                if let Some(f) = &folder {
                    line(format!("Game folder: {}", f.display()));
                    let ins = installer::inspect(f, b, &runtime_dir());
                    line(format!("Inspection: {}", serde_json::to_string(&ins).unwrap_or_default()));
                    for v in installer::verify(f, b, &runtime_dir()) { line(format!("Verify {}: {} ({})", v.name, v.status, v.detail)); }
                    line(format!("Loader: {}", serde_json::to_string(&mf_runtime::loader_switch::status(f, b, &runtime_dir())).unwrap_or_default()));
                    let ap = installer::plan_auto_with(f, b, &runtime_dir(), false, &|_| Ok(()));
                    line(format!("Install or update would: {} (up to date: {})", ap.label, ap.up_to_date));
                } else { line("Game folder: not found".into()); }
            }
            Err(e) => line(format!("Bundle problem: {e}")),
        }
        match talk(None) {
            Ok((s, d)) => { line(format!("Runtime status: {s}")); for l in d { line(format!("  runtime note: {l}")); } }
            Err(e) => line(format!("Runtime not reachable: {e}")),
        }
        match read_loaded_json() { Some(i) => line(format!("Last session loaded runtime: {}", serde_json::to_string(&i).unwrap_or_default())), None => line("Last session loaded runtime: no loaded.json (no session yet, or a runtime older than 0.4.27)".into()) }
        let live = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("ModForge").join("live");
        for (f, label) in [("status.json", "in-game overlay status"), ("overlay-disabled.json", "overlay recovery record (present = the overlay switched itself off)")] {
            match std::fs::read_to_string(live.join(f)) { Ok(c) => { line(format!("---- {f}: {label} ----")); for l in c.lines() { line(l.to_string()); } } Err(_) => line(format!("{f}: not present")) }
        }
        for l in loader_switch::read_log_tail(&loader_dir(), 60) { line(format!("loader.log: {l}")); }
        if let Some(r) = loader_switch::read_last_run(&loader_dir()) { line("---- loader last-run.json ----".into()); for l in r.lines() { line(l.to_string()); } }
        line("---- runtime.log (last 300 lines) ----".into());
        for l in tail(&runtime_dir().join("runtime.log"), 300) { line(l); }
        for (n, label) in [(1, "previous launch"), (2, "the launch before that")] {
            let p = runtime_dir().join(format!("runtime.log.{n}"));
            if p.is_file() { line(format!("---- runtime.log.{n} ({label}, last 150 lines) ----")); for l in tail(&p, 150) { line(l); } }
        }
        let dir = runtime_dir();
        std::fs::create_dir_all(&dir).map_err(|e| Error::Io { context: "Could not create the folder".into(), source: e })?;
        let name = format!("diagnostics-{}.txt", chrono_stamp());
        let path = dir.join(&name);
        std::fs::write(&path, redact(&t)).map_err(|e| Error::Io { context: "Could not write the diagnostics file".into(), source: e })?;
        #[cfg(windows)]
        { let _ = std::process::Command::new("explorer").arg(format!("/select,{}", path.display())).spawn(); }
        Ok(redact(&path.display().to_string()))
    }).await.map_err(|e| Error::Other(e.to_string()))?
}

fn chrono_stamp() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    format!("{secs}")
}

fn windows_version() -> String {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        return std::process::Command::new("cmd").args(["/C", "ver"]).creation_flags(0x0800_0000).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_else(|_| "unknown".into());
    }
    #[cfg(not(windows))]
    { "not Windows".into() }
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

// ---------------------------------------------------------------------------------------------------------------------
// The ModForge Loader: status, safe mode and undo. (Installing and migrating go through runtime_auto_apply.) Engine: mf_runtime::loader_switch.
// ---------------------------------------------------------------------------------------------------------------------
use mf_runtime::loader_switch::{self, Status as LoaderStatus};

fn loader_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("ModForge").join("loader")
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderInfo {
    status: Option<LoaderStatus>,
    folder: Option<String>,
    game_running: bool,
    /// "" (normal) | "modforge-only" | "pass-through" when safe.flag exists.
    safe_flag: Option<String>,
    /// Raw last-run.json written by the loader, if it has run.
    last_run: Option<serde_json::Value>,
    log_tail: Vec<String>,
    loader_dir: String,
    bundle_error: Option<String>,
}

#[tauri::command]
pub async fn loader_status(app: AppHandle, state: State<'_, AppState>) -> CmdResult<LoaderInfo> {
    let folder = legacy_folder(&state);
    let bundle = load_bundle(&app);
    tauri::async_runtime::spawn_blocking(move || {
        let ld = loader_dir();
        let (status, bundle_error) = match (&folder, &bundle) {
            (Some(f), Ok(b)) => (Some(loader_switch::status(f, b, &runtime_dir())), None),
            (_, Err(e)) => (None, Some(e.clone())),
            _ => (None, None),
        };
        Ok(LoaderInfo {
            status, folder: folder.map(|f| f.display().to_string()), game_running: game_running(), safe_flag: loader_switch::read_safe_flag(&ld),
            last_run: loader_switch::read_last_run(&ld).and_then(|s| serde_json::from_str(&s).ok()), log_tail: loader_switch::read_log_tail(&ld, 40), loader_dir: ld.display().to_string(), bundle_error,
        })
    }).await.map_err(|e| Error::Other(e.to_string()))?
}

#[tauri::command]
pub async fn loader_restore(app: AppHandle, state: State<'_, AppState>) -> CmdResult<String> {
    let st = state.inner().clone();
    let first = tauri::async_runtime::spawn_blocking(move || exec_loader_restore(&st)).await.map_err(|e| Error::Other(e.to_string()))?;
    crate::elevate::retry(&app, state.inner(), mf_core::elevate::Op::LoaderRestore, first).await
}

/// Set (or clear, with `mode = null`) the loader's safe mode: "normal" | "modforge-only" | "pass-through". Takes effect on the next game start.
#[tauri::command]
pub fn loader_set_safe_mode(mode: Option<String>) -> CmdResult<()> { loader_switch::set_safe_mode(&loader_dir(), mode.as_deref()) }

/// Forget earlier unclean launches after a crash loop has been dealt with.
#[tauri::command]
pub fn loader_reset_crash_history() -> CmdResult<usize> { Ok(loader_switch::reset_crash_markers(&loader_dir())) }
