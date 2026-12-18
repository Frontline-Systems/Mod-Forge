//! Windows glue. Everything here is written from Microsoft's public documentation (LoadLibraryExW, GetProcAddress,
//! GetSystemDirectoryW, DirectInput8Create). No hooking, no memory patching, no module hiding.
use crate::plan::{self, Decision};
use crate::report::{skipped, PluginRecord, Report};
use crate::safe::{self, Facts, Mode};
use std::ffi::c_void;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Once, OnceLock};
use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::System::LibraryLoader::{GetModuleFileNameW, GetProcAddress, LoadLibraryExW};
use windows_sys::Win32::System::ProcessStatus::{K32EnumProcessModules, K32GetModuleBaseNameW};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_SHIFT};

const E_FAIL: i32 = 0x8000_4005u32 as i32;
const LOG_MAX: u64 = 256 * 1024;
const MARKER_GRACE_SECS: u64 = 60;
const LOAD_WITH_ALTERED_SEARCH_PATH: u32 = 0x0000_0008;

static INIT: Once = Once::new();
static REAL: OnceLock<Real> = OnceLock::new();

// There is deliberately no DllMain: the loader lock is never held by code of ours, and nothing needs the module handle.

// ---------- the real system dinput8.dll ----------
type Create = unsafe extern "system" fn(*mut c_void, u32, *const c_void, *mut *mut c_void, *mut c_void) -> i32;
type CanUnload = unsafe extern "system" fn() -> i32;
type GetClass = unsafe extern "system" fn(*const c_void, *const c_void, *mut *mut c_void) -> i32;
type NoArgs = unsafe extern "system" fn() -> i32;
type DfJoy = unsafe extern "system" fn() -> *const c_void;

struct Real { create: Option<Create>, can_unload: Option<CanUnload>, get_class: Option<GetClass>, reg: Option<NoArgs>, unreg: Option<NoArgs>, df_joy: Option<DfJoy>, error: String }

fn wide(s: &std::ffi::OsStr) -> Vec<u16> { use std::os::windows::ffi::OsStrExt; s.encode_wide().chain(std::iter::once(0)).collect() }

/// Absolute path of the real library: `<GetSystemDirectoryW>\dinput8.dll`. Never a relative name, so we cannot load ourselves.
pub fn system_dinput8() -> PathBuf {
    let mut buf = [0u16; 520];
    let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    PathBuf::from(String::from_utf16_lossy(&buf[..n.min(buf.len())])).join("dinput8.dll")
}

fn real() -> &'static Real {
    REAL.get_or_init(|| {
        let path = system_dinput8();
        let w = wide(path.as_os_str());
        let h = unsafe { LoadLibraryExW(w.as_ptr(), std::ptr::null_mut(), 0) };
        if h.is_null() { return Real { create: None, can_unload: None, get_class: None, reg: None, unreg: None, df_joy: None, error: format!("could not load {} (error {})", path.display(), unsafe { GetLastError() }) }; }
        macro_rules! sym { ($n:literal, $t:ty) => {{ let p = unsafe { GetProcAddress(h, concat!($n, "\0").as_ptr()) }; p.map(|f| unsafe { std::mem::transmute::<_, $t>(f) }) }}; }
        Real { create: sym!("DirectInput8Create", Create), can_unload: sym!("DllCanUnloadNow", CanUnload), get_class: sym!("DllGetClassObject", GetClass), reg: sym!("DllRegisterServer", NoArgs), unreg: sym!("DllUnregisterServer", NoArgs), df_joy: sym!("GetdfDIJoystick", DfJoy), error: String::new() }
    })
}

// ---------- the exports (names must equal the system dinput8.dll; checked by tests/exports.rs on Windows) ----------
/// Forwards unchanged. The first call also starts the loader's own work, after the real call's arguments are untouched.
#[no_mangle]
pub unsafe extern "system" fn DirectInput8Create(hinst: *mut c_void, version: u32, riid: *const c_void, out: *mut *mut c_void, outer: *mut c_void) -> i32 {
    INIT.call_once(|| { let _ = std::panic::catch_unwind(init); });
    match real().create { Some(f) => f(hinst, version, riid, out, outer), None => E_FAIL }
}
#[no_mangle]
pub unsafe extern "system" fn DllCanUnloadNow() -> i32 { match real().can_unload { Some(f) => f(), None => 1 /* S_FALSE */ } }
#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(a: *const c_void, b: *const c_void, c: *mut *mut c_void) -> i32 { match real().get_class { Some(f) => f(a, b, c), None => E_FAIL } }
#[no_mangle]
pub unsafe extern "system" fn DllRegisterServer() -> i32 { match real().reg { Some(f) => f(), None => E_FAIL } }
#[no_mangle]
pub unsafe extern "system" fn DllUnregisterServer() -> i32 { match real().unreg { Some(f) => f(), None => E_FAIL } }
#[no_mangle]
pub unsafe extern "system" fn GetdfDIJoystick() -> *const c_void { match real().df_joy { Some(f) => f(), None => std::ptr::null() } }

// ---------- diagnostics ----------
fn data_dir() -> PathBuf { std::env::var_os("MODFORGE_LOADER_DIR").map(PathBuf::from).unwrap_or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("ModForge").join("loader")) }

fn log(line: &str) {
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let p = dir.join("loader.log");
    if std::fs::metadata(&p).map(|m| m.len() > LOG_MAX).unwrap_or(false) { let _ = std::fs::remove_file(dir.join("loader.log.1")); let _ = std::fs::rename(&p, dir.join("loader.log.1")); }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "[{secs}] {line}");
    }
}

fn exe_dir() -> PathBuf {
    let mut buf = [0u16; 1024];
    let n = unsafe { GetModuleFileNameW(std::ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
    PathBuf::from(String::from_utf16_lossy(&buf[..n])).parent().map(Path::to_path_buf).unwrap_or_default()
}

fn module_names() -> Vec<String> {
    let mut mods = [std::ptr::null_mut(); 1024];
    let mut needed = 0u32;
    let p = unsafe { GetCurrentProcess() };
    if unsafe { K32EnumProcessModules(p, mods.as_mut_ptr(), std::mem::size_of_val(&mods) as u32, &mut needed) } == 0 { return vec![]; }
    let n = (needed as usize / std::mem::size_of::<*mut c_void>()).min(mods.len());
    let mut out = vec![];
    for m in &mods[..n] { let mut name = [0u16; 260]; let len = unsafe { K32GetModuleBaseNameW(p, *m, name.as_mut_ptr(), 260) } as usize; if len > 0 { out.push(String::from_utf16_lossy(&name[..len])); } }
    out
}

// ---------- safe-mode facts ----------
fn read_facts(dir: &Path) -> (Facts, Vec<PathBuf>) {
    let mut f = Facts::default();
    match std::fs::read_to_string(dir.join("safe.flag")) { Ok(s) => match Mode::parse(&s) { Some(m) => f.flag = Some(m), None => f.flag_invalid = true }, Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}, Err(_) => f.flag_invalid = true }
    f.shift_held = unsafe { GetAsyncKeyState(VK_SHIFT as i32) } as u16 & 0x8000 != 0;
    let mut stale = vec![];
    if let Ok(rd) = std::fs::read_dir(dir) { for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().to_ascii_lowercase();
        if n.starts_with("launch-") && n.ends_with(".marker") {
            let age = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map(|d| d.as_secs()).unwrap_or(u64::MAX);
            if safe::marker_counts(age, MARKER_GRACE_SECS) { f.uncleared_markers += 1; stale.push(e.path()); }
        }
    } }
    (f, stale)
}

// ---------- the loader's own work, once ----------
fn init() {
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let started = std::time::Instant::now();
    let mut rep = Report { loader_version: crate::LOADER_VERSION.into(), ..Default::default() };
    let r = real();
    rep.forwarded = r.create.is_some();
    rep.forward_error = r.error.clone();
    log(&format!("---- ModForge Loader {} (experimental) ----", crate::LOADER_VERSION));
    if !r.error.is_empty() { log(&r.error); }

    let (facts, stale) = read_facts(&dir);
    let d = safe::decide(facts);
    rep.mode = d.mode.name().into(); rep.mode_reason = d.reason.clone();
    log(&format!("mode: {} ({})", rep.mode, d.reason));

    let modules = module_names();
    rep.battleye = plan::battleye_in(&modules);
    if rep.battleye { log("BattlEye is present: loading nothing"); }

    // Launch marker (see safe.rs). Cleared after the grace period by a short-lived thread; a crash before that leaves it behind.
    let marker = dir.join(format!("launch-{}.marker", unsafe { GetCurrentProcessId() }));
    let _ = std::fs::write(&marker, b"1");
    { let (m, st) = (marker.clone(), stale); let _ = std::thread::Builder::new().name("modforge-marker".into()).spawn(move || { std::thread::sleep(std::time::Duration::from_secs(MARKER_GRACE_SECS)); let _ = std::fs::remove_file(m); for s in st { let _ = std::fs::remove_file(s); } }); }

    let root = exe_dir();
    let mut listing = vec![];
    for sub in plan::FOLDERS {
        let d = if sub.is_empty() { root.clone() } else { root.join(sub) };
        if let Ok(rd) = std::fs::read_dir(&d) { for e in rd.flatten() { if e.file_type().map(|t| t.is_file()).unwrap_or(false) { listing.push((sub.to_string(), e.file_name().to_string_lossy().into_owned())); } } }
    }
    for e in plan::plan(&listing, d.mode, rep.battleye) {
        match &e.decision {
            Decision::Skip(why) => { log(&format!("skip {}\\{}: {why}", e.dir, e.file)); rep.plugins.push(skipped(&e)); }
            Decision::Load => { let rec = load_plugin(&root, &e.dir, &e.file); log(&format!("{}\\{}: {} {}", e.dir, e.file, rec.outcome, rec.detail)); rep.plugins.push(rec); }
        }
    }
    log(&format!("loader finished in {} ms", started.elapsed().as_millis()));
    let _ = std::fs::write(dir.join("last-run.json"), rep.to_json());
}

fn load_plugin(root: &Path, sub: &str, file: &str) -> PluginRecord {
    use sha2::{Digest, Sha256};
    let t = std::time::Instant::now();
    let path = if sub.is_empty() { root.join(file) } else { root.join(sub).join(file) };
    let mut rec = PluginRecord { dir: sub.into(), file: file.into(), ..Default::default() };
    let bytes = match std::fs::read(&path) { Ok(b) => b, Err(e) => { rec.outcome = "failed".into(); rec.detail = format!("could not read: {e}"); return rec; } };
    rec.size = bytes.len() as u64;
    rec.sha256 = Sha256::digest(&bytes).iter().map(|x| format!("{x:02x}")).collect();
    if let Err(why) = crate::pe::check_plugin(&bytes) { rec.outcome = "rejected".into(); rec.detail = why; return rec; }
    drop(bytes);
    let w = wide(path.as_os_str());
    let h = unsafe { LoadLibraryExW(w.as_ptr(), std::ptr::null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH) };
    if h.is_null() { rec.outcome = "failed".into(); rec.detail = format!("LoadLibrary error {}", unsafe { GetLastError() }); rec.millis = t.elapsed().as_millis() as u64; return rec; }
    let init = unsafe { GetProcAddress(h, b"InitializeASI\0".as_ptr()) };
    match init {
        None => { rec.outcome = "loaded".into(); rec.detail = "no InitializeASI export".into(); }
        Some(f) => {
            let f: unsafe extern "system" fn() = unsafe { std::mem::transmute(f) };
            match std::panic::catch_unwind(|| unsafe { f() }) { Ok(()) => rec.outcome = "initialised".into(), Err(_) => { rec.outcome = "panicked".into(); rec.detail = "InitializeASI panicked; the game continues".into(); } }
        }
    }
    rec.millis = t.elapsed().as_millis() as u64;
    rec
}
