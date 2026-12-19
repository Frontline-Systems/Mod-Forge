//! Windows glue: snapshot, log file, token file and the named-pipe server. UNTESTED in a real game.
use crate::detect::{edition_of, looks_like_anticheat, IngameBackend, Snapshot};
use crate::{PIPE_NAME, RUNTIME_VERSION};
use mf_runtime::{compat::BuildRegistry, session::Runtime};
use std::io::{Read, Write};
use std::path::PathBuf;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
use windows_sys::Win32::Storage::FileSystem::{ReadFile, WriteFile, PIPE_ACCESS_DUPLEX};
use windows_sys::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT};
use windows_sys::Win32::System::Pipes::*;
use windows_sys::Win32::System::ProcessStatus::{K32EnumProcessModules, K32GetModuleBaseNameW};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("ModForge").join("runtime")
}

/// The log is kept small: past this size the current file becomes runtime.log.1 (replacing the previous one) and a new one starts.
const LOG_MAX_BYTES: u64 = 512 * 1024;

/// "YYYY-MM-DD HH:MM:SS" in UTC, from the system clock (no extra dependency).
fn utc_stamp() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // civil-from-days (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}", rem / 3600, (rem % 3600) / 60, rem % 60)
}

/// Each game launch starts a fresh runtime.log. The previous two launches are kept as runtime.log.1 and runtime.log.2 (bounded, and
/// a crash in the last launch is still readable after the next one starts).
fn start_launch_log() {
    let _ = std::fs::create_dir_all(data_dir());
    let (cur, one, two) = (data_dir().join("runtime.log"), data_dir().join("runtime.log.1"), data_dir().join("runtime.log.2"));
    let _ = std::fs::remove_file(&two);
    let _ = std::fs::rename(&one, &two);
    let _ = std::fs::rename(&cur, &one);
}

fn log(line: &str) {
    let _ = std::fs::create_dir_all(data_dir());
    let path = data_dir().join("runtime.log");
    if std::fs::metadata(&path).map(|m| m.len() > LOG_MAX_BYTES).unwrap_or(false) {
        let _ = std::fs::remove_file(data_dir().join("runtime.log.1"));
        let _ = std::fs::rename(&path, data_dir().join("runtime.log.1"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{} {line}", utc_stamp());
    }
}

/// The path of this very .asi (the file the loader loaded), found from the address of code inside it.
fn own_module_path() -> Option<PathBuf> {
    let mut h: HMODULE = std::ptr::null_mut();
    let ok = unsafe { GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, own_module_path as *const () as usize as *const u16, &mut h) };
    if ok == 0 || h.is_null() { return None; }
    let mut buf = [0u16; 1024];
    let n = unsafe { GetModuleFileNameW(h, buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 || n >= buf.len() { return None; }
    Some(PathBuf::from(String::from_utf16_lossy(&buf[..n])))
}

/// What this loaded runtime is: version and the SHA-256 of its own file, reported to the app and written to loaded.json.
fn identity() -> mf_runtime::protocol::Identity {
    let path = own_module_path();
    let sha = path.as_ref().and_then(|p| std::fs::read(p).ok()).map(|b| mf_runtime::bundle::sha256_hex(&b)).unwrap_or_default();
    mf_runtime::protocol::Identity {
        version: RUNTIME_VERSION.into(), sha256: sha, path: path.map(|p| p.display().to_string()).unwrap_or_default(), pid: std::process::id(),
        started_at: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0), overlay_build: crate::live::OVERLAY_BUILD.into(),
    }
}

fn exe_path() -> PathBuf {
    let mut buf = [0u16; 1024];
    let n = unsafe { GetModuleFileNameW(std::ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
    PathBuf::from(String::from_utf16_lossy(&buf[..n]))
}

fn module_names() -> Vec<String> {
    let mut mods = [std::ptr::null_mut(); 1024];
    let mut needed = 0u32;
    let p = unsafe { GetCurrentProcess() };
    if unsafe { K32EnumProcessModules(p, mods.as_mut_ptr(), std::mem::size_of_val(&mods) as u32, &mut needed) } == 0 { return vec![]; }
    let n = (needed as usize / std::mem::size_of::<*mut core::ffi::c_void>()).min(mods.len());
    let mut out = vec![];
    for m in &mods[..n] {
        let mut name = [0u16; 260];
        let len = unsafe { K32GetModuleBaseNameW(p, *m, name.as_mut_ptr(), name.len() as u32) } as usize;
        if len > 0 { out.push(String::from_utf16_lossy(&name[..len])); }
    }
    out
}

/// Full paths of the modules that matter for loader design (the DirectInput proxy and our own plugin). Names alone cannot tell two DINPUT8.dll apart.
fn interesting_module_paths() -> Vec<String> {
    let mut mods = [std::ptr::null_mut(); 1024];
    let mut needed = 0u32;
    let p = unsafe { GetCurrentProcess() };
    if unsafe { K32EnumProcessModules(p, mods.as_mut_ptr(), std::mem::size_of_val(&mods) as u32, &mut needed) } == 0 { return vec![]; }
    let n = (needed as usize / std::mem::size_of::<*mut core::ffi::c_void>()).min(mods.len());
    let mut out = vec![];
    for (i, m) in mods[..n].iter().enumerate() {
        let mut buf = [0u16; 1024];
        let len = unsafe { GetModuleFileNameW(*m, buf.as_mut_ptr(), buf.len() as u32) } as usize;
        if len == 0 { continue; }
        let path = String::from_utf16_lossy(&buf[..len]);
        let lower = path.to_lowercase();
        if lower.ends_with("dinput8.dll") || lower.ends_with("modforge_runtime.asi") { out.push(format!("#{} {path}", i + 1)); }
    }
    out
}

fn random_token() -> Option<String> {
    let mut b = [0u8; 16];
    let st = unsafe { BCryptGenRandom(std::ptr::null_mut(), b.as_mut_ptr(), b.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    if st != 0 { return None; }
    Some(b.iter().map(|x| format!("{x:02x}")).collect())
}

/// A fresh token every game start. The app reads it from the user's own profile folder.
fn make_token() -> Option<String> {
    let t = random_token()?;
    std::fs::create_dir_all(data_dir()).ok()?;
    std::fs::write(data_dir().join("token"), &t).ok()?;
    Some(t)
}

struct Pipe(HANDLE);
impl Read for Pipe {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let mut n = 0u32;
        let ok = unsafe { ReadFile(self.0, b.as_mut_ptr(), b.len() as u32, &mut n, std::ptr::null_mut()) };
        if ok == 0 { if unsafe { GetLastError() } == ERROR_BROKEN_PIPE { return Ok(0); } return Err(std::io::Error::last_os_error()); }
        Ok(n as usize)
    }
}
impl Write for Pipe {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        let mut n = 0u32;
        let ok = unsafe { WriteFile(self.0, b.as_ptr(), b.len() as u32, &mut n, std::ptr::null_mut()) };
        if ok == 0 { return Err(std::io::Error::last_os_error()); }
        Ok(n as usize)
    }
    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}

fn run() {
    start_launch_log();
    let path = exe_path();
    let exe_name = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    log(&format!("---- ModForge Core Runtime {RUNTIME_VERSION} starting ----"));
    log(&format!("process image: {exe_name}"));
    let Some(edition) = edition_of(&exe_name) else { log("not a supported GTA V executable; runtime will not start"); return; };
    log(&format!("edition (from file name): {edition}"));
    let modules = module_names();
    log(&format!("loaded modules ({}): {}", modules.len(), modules.join(", ")));
    for p in interesting_module_paths() { log(&format!("module path (position in load order): {p}")); }
    let ident = identity();
    log(&format!("runtime identity: version {}, sha256 {}, file {}, overlay build {}", ident.version, if ident.sha256.is_empty() { "(unreadable)" } else { &ident.sha256 }, ident.path, ident.overlay_build));
    let _ = std::fs::write(data_dir().join("loaded.json"), serde_json::to_vec_pretty(&ident).unwrap_or_default());
    let anticheat = looks_like_anticheat(&modules);
    log(&format!("anti-cheat module present (heuristic): {anticheat}"));
    if anticheat { log("live: the in-game menu is not started while an anti-cheat module is present"); } else { crate::live::start(log); }
    let (size, hash) = match std::fs::read(&path) { Ok(b) => (b.len() as u64, blake3::hash(&b).to_hex().to_string()), Err(e) => { log(&format!("could not read executable for fingerprint: {e}")); (0, String::new()) } };
    log(&format!("executable size {size}, blake3 {hash}"));
    let Some(token) = make_token() else { log("could not create the connection token; runtime will not start"); return; };
    let mut rt = Runtime::new(IngameBackend { snap: Snapshot { exe_name, exe_size: size, build_hash: hash, modules } }, BuildRegistry::default());
    rt.identity = Some(ident);
    rt.log_line(format!("runtime {RUNTIME_VERSION} started; native access unavailable in this build"));
    for l in drain(&mut rt) { log(&l); }

    let wide: Vec<u16> = PIPE_NAME.encode_utf16().chain(std::iter::once(0)).collect();
    loop {
        let h = unsafe { CreateNamedPipeW(wide.as_ptr(), PIPE_ACCESS_DUPLEX, PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, 1, 65536, 65536, 0, std::ptr::null()) };
        if h == INVALID_HANDLE_VALUE { log(&format!("could not create the pipe: {}", std::io::Error::last_os_error())); return; }
        let connected = unsafe { ConnectNamedPipe(h, std::ptr::null_mut()) } != 0 || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
        if connected {
            let mut p = Pipe(h);
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| rt.serve(&mut p, &token)));
            match r { Ok(Ok(())) => {}, Ok(Err(e)) => log(&format!("connection ended: {e}")), Err(_) => log("connection handler panicked; recovered") }
            for l in drain(&mut rt) { log(&l); }
            unsafe { DisconnectNamedPipe(h); }
        }
        unsafe { CloseHandle(h); }
    }
}

/// New runtime log lines since the last call, oldest first, each exactly once.
fn drain(rt: &mut Runtime<IngameBackend>) -> Vec<String> { rt.take_unpersisted() }

/// Entry point called by the ASI loader after the library is loaded, outside the loader lock.
#[no_mangle]
pub extern "system" fn InitializeASI() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| { std::thread::spawn(|| { let _ = std::panic::catch_unwind(run); }); });
}
