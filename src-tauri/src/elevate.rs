//! Administrator permission on demand, without ever running ModForge itself as administrator.
//!
//! * ModForge always starts with standard Windows permissions.
//! * An approved operation first runs normally. Only if Windows then says "access denied" does [`retry`] ask Windows (UAC) to
//!   start this same program once in helper mode, which performs that one operation and exits. The window never restarts, so the
//!   screen the person is on stays exactly as it was and the result arrives as if nothing special happened.
//! * The protocol, its limits and its tests live in `mf_core::elevate`. The helper only runs the closed list of operations in
//!   `Op`, re-planned from database ids, so no path or command ever crosses the boundary.
//! * Declining the prompt cancels the operation. ModForge never bypasses UAC or changes any Windows security setting.
use crate::state::AppState;
use mf_core::elevate::{self as proto, ErrorInfo, Op, Reply};
use mf_core::Error;
use serde::{de::DeserializeOwned, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::AppHandle;

type CmdResult<T> = Result<T, Error>;
static HELPER: AtomicBool = AtomicBool::new(false);

/// How long one elevated operation may take before the asking side gives up waiting (the helper keeps rolling back on its own if cut off).
const WAIT_MS: u32 = 15 * 60 * 1000;

/// Called by the standard-permission side after an operation failed. If (and only if) the failure was Windows denying permission,
/// this runs the same operation elevated and returns its result; any other outcome is returned untouched.
pub(crate) async fn retry<T: Serialize + DeserializeOwned + Send + 'static>(_app: &AppHandle, st: &AppState, op: Op, first: CmdResult<T>) -> CmdResult<T> {
    let denied = matches!(&first, Err(e) if proto::is_permission_denied(e));
    if !denied || HELPER.load(Ordering::Relaxed) || crate::runtime::is_elevated() { return first; }
    let data_dir = st.0.paths.data_dir.clone();
    st.0.activity("info", "elevate", &format!("Windows protects this folder. Asking for permission to {}.", op.describe()));
    let describe = op.describe();
    let reply = tauri::async_runtime::spawn_blocking(move || run_helper(&data_dir, op)).await.map_err(|e| Error::Other(e.to_string()))?;
    match reply {
        Ok(Reply { error: Some(e), .. }) => { st.0.activity("warn", "elevate", &format!("Could not {describe}: {}", e.message)); Err(e.into_error()) }
        Ok(Reply { ok: Some(v), .. }) => serde_json::from_value(v).map_err(|e| Error::Other(format!("The elevated helper's answer could not be read: {e}"))),
        Ok(_) => Err(Error::Other("The elevated helper finished without an answer. Check the operation's state before trying again.".into())),
        Err(Declined) => { st.0.activity("info", "elevate", &format!("Permission was declined; nothing was changed ({describe})")); Err(Error::Blocked(proto::DECLINED.into())) }
    }
}

struct Declined;

/// Write the request, run the helper through the Windows permission prompt, wait, read the reply.
fn run_helper(data_dir: &std::path::Path, op: Op) -> Result<Reply, Declined> {
    let req = proto::new_request(data_dir, op);
    let nonce = req.nonce.clone();
    if proto::write_request(data_dir, &req).is_err() {
        return Ok(Reply { nonce, ok: None, error: Some(ErrorInfo { kind: "other".into(), message: "ModForge could not prepare the request for the permission prompt. Nothing was changed.".into() }) });
    }
    let launched = launch(&nonce);
    let reply = match launched {
        Launch::Declined => { proto::cleanup(data_dir, &nonce); return Err(Declined); }
        Launch::Failed(m) => { proto::cleanup(data_dir, &nonce); return Ok(Reply { nonce, ok: None, error: Some(ErrorInfo { kind: "other".into(), message: m }) }); }
        Launch::Exited(_code) => proto::take_reply(data_dir, &nonce),
    };
    Ok(reply.unwrap_or(Reply { nonce, ok: None, error: Some(ErrorInfo { kind: "other".into(), message: "The elevated helper ended without reporting a result. Nothing is assumed: check the operation's state before trying again.".into() }) }))
}

enum Launch { Declined, Failed(String), Exited(u32) }

#[cfg(windows)]
fn launch(nonce: &str) -> Launch {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    let exe = match std::env::current_exe() { Ok(e) => e, Err(e) => return Launch::Failed(format!("Could not find ModForge's own program: {e}")) };
    let wide = |s: &std::ffi::OsStr| -> Vec<u16> { s.encode_wide().chain(std::iter::once(0)).collect() };
    let verb = wide("runas".as_ref());
    let file = wide(exe.as_os_str());
    let params = wide(format!("{} {}", proto::HELPER_FLAG, nonce).as_ref());
    // SAFETY: plain Win32 call with NUL-terminated buffers that outlive it; the process handle is closed below.
    unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = params.as_ptr();
        info.nShow = 0; // SW_HIDE: the helper has no window of its own
        if ShellExecuteExW(&mut info) == 0 {
            return if GetLastError() == proto::ERROR_CANCELLED { Launch::Declined } else { Launch::Failed(format!("Windows could not start the permission prompt (error {}). Nothing was changed.", GetLastError())) };
        }
        let h = info.hProcess;
        if h.is_null() { return Launch::Failed("Windows started the helper but gave no handle to wait on. Nothing is assumed: check the operation's state before trying again.".into()); }
        let w = WaitForSingleObject(h, WAIT_MS);
        let mut code = 0u32;
        GetExitCodeProcess(h, &mut code);
        CloseHandle(h);
        if w != WAIT_OBJECT_0 { return Launch::Failed("The elevated helper is taking too long, so ModForge stopped waiting. It rolls back by itself if it fails; check the operation's state before trying again.".into()); }
        Launch::Exited(code)
    }
}

#[cfg(not(windows))]
fn launch(_nonce: &str) -> Launch { Launch::Failed("Administrator permission prompts are only available on Windows.".into()) }

// ---------------------------------------------------------------------------------------------------------------------
// Helper mode
// ---------------------------------------------------------------------------------------------------------------------

/// If this process was started as the elevated helper, run it and return its exit code. `None` means this is a normal start.
pub fn helper_entry() -> Option<i32> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some(proto::HELPER_FLAG) { return None; }
    let nonce = args.next().unwrap_or_default();
    HELPER.store(true, Ordering::Relaxed);
    Some(helper_main(&nonce))
}

fn own_data_dir() -> PathBuf {
    #[cfg(windows)]
    { std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("ModForge") }
    #[cfg(not(windows))]
    { std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join(".local/share/ModForge") }
}

fn helper_main(nonce: &str) -> i32 {
    let dd = own_data_dir();
    let fail = |msg: &str, kind: &str| { let _ = proto::write_reply(&dd, &Reply { nonce: nonce.to_string(), ok: None, error: Some(ErrorInfo { kind: kind.into(), message: msg.into() }) }); 1 };
    let req = match proto::load_request(&dd, nonce, proto::now()) { Ok(r) => r, Err(m) => return fail(&m, "blocked") };
    let paths = mf_core::paths::AppPaths::new(dd.clone());
    let db = match mf_db::Db::open(&paths.db_path) { Ok(d) => d, Err(e) => return fail(&format!("The elevated helper could not open ModForge's data: {e}"), "database") };
    let st = AppState(std::sync::Arc::new(crate::state::Inner {
        db, paths,
        backup_plans: Default::default(), restore_plans: Default::default(), studio_plans: Default::default(), log_guard: Default::default(),
    }));
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| exec(&st, &req.op)));
    let reply = match outcome {
        Ok(Ok(v)) => Reply { nonce: nonce.to_string(), ok: Some(v), error: None },
        Ok(Err(e)) => Reply { nonce: nonce.to_string(), ok: None, error: Some(ErrorInfo::from_error(&e)) },
        Err(_) => Reply { nonce: nonce.to_string(), ok: None, error: Some(ErrorInfo { kind: "other".into(), message: "The elevated helper stopped unexpectedly. The operation's own rollback protects the files; check its state before trying again.".into() }) },
    };
    let code = if reply.error.is_some() { 1 } else { 0 };
    let _ = proto::write_reply(&dd, &reply);
    code
}

fn json<T: Serialize>(r: CmdResult<T>) -> CmdResult<serde_json::Value> { r.and_then(|v| serde_json::to_value(v).map_err(|e| Error::Other(e.to_string()))) }

/// The closed list. Each arm calls the same engine function the normal window calls.
fn exec(st: &AppState, op: &Op) -> CmdResult<serde_json::Value> {
    use crate::{installer as inst, runtime as rt};
    let exe_res = || std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("resources").join("runtime")));
    let folder = || rt::legacy_folder(st).ok_or_else(|| Error::Invalid("GTA V Legacy was not found. Add it under Games first.".into()));
    let bundle = || rt::load_bundle_in(exe_res()).map_err(Error::Invalid);
    match op {
        Op::RuntimeAuto { typed } => json(rt::exec_auto(st, &bundle()?, &folder()?, typed)),
        Op::RuntimeAction { action } => { let a = rt::action_from(action).ok_or_else(|| Error::Invalid("Unknown runtime action.".into()))?; json(rt::exec_action(st, &bundle()?, &folder()?, a)) }
        Op::LoaderRestore => json(rt::exec_loader_restore(st)),
        Op::ModInstall { mod_id, installation_id } => json(inst::exec_mod_install(st, mod_id, *installation_id)),
        Op::ModUninstall { mod_id } => json(inst::exec_mod_uninstall(st, mod_id)),
        Op::ModUpdate { installation_id, from_id, to_id, kind } => json(inst::exec_mod_update(st, *installation_id, from_id, to_id, kind)),
        Op::ProfileApply { installation_id, profile_id } => json(inst::exec_profile_apply(st, *installation_id, profile_id)),
        Op::RepairExecute { mod_id } => json(inst::exec_repair(st, mod_id)),
        Op::RepairRecover { installation_id } => json(inst::exec_recover(st, *installation_id)),
    }
}
