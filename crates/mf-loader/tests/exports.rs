//! The built `dinput8.dll` must export exactly the names of the system library. Runs wherever the DLL has been built
//! (any OS, cross-built is fine); on Windows CI it also compares against the real `System32\dinput8.dll`.
use dinput8::pe;
use std::path::PathBuf;

/// The names the system dinput8.dll exports (documented; the Windows CI test below checks the live file).
const EXPECTED: [&str; 6] = ["DirectInput8Create", "DllCanUnloadNow", "DllGetClassObject", "DllRegisterServer", "DllUnregisterServer", "GetdfDIJoystick"];

pub fn find_built() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("MF_LOADER_DLL") { return Some(PathBuf::from(p)); }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target");
    let mut found = vec![];
    for sub in ["", "x86_64-pc-windows-msvc", "x86_64-pc-windows-gnu"] {
        for prof in ["release", "debug"] { let p = root.join(sub).join(prof).join("dinput8.dll"); if p.is_file() { found.push(p); } }
    }
    found.into_iter().max_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
}

fn names(b: &[u8]) -> Vec<String> { let mut v: Vec<String> = pe::parse(b).unwrap().exports.into_iter().filter_map(|e| e.name).collect(); v.sort(); v }

#[test]
fn built_dll_exports_exactly_the_dinput8_names() {
    let Some(p) = find_built() else {
        assert!(std::env::var_os("MF_REQUIRE_LOADER_ARTIFACT").is_none(), "dinput8.dll was not built but is required");
        eprintln!("dinput8.dll not built here; skipping");
        return;
    };
    let b = std::fs::read(&p).unwrap();
    let info = pe::parse(&b).unwrap();
    assert!(info.is_dll && info.is_pe32_plus && info.machine == pe::MACHINE_AMD64, "must be an x64 DLL");
    let mut want: Vec<String> = EXPECTED.iter().map(|s| s.to_string()).collect();
    want.sort();
    assert_eq!(names(&b), want, "export names of {}", p.display());
}

#[cfg(windows)]
#[test]
fn matches_the_live_system_library() {
    let sys = dinput8::win::system_dinput8();
    let real = std::fs::read(&sys).unwrap();
    let ours = std::fs::read(find_built().expect("dinput8.dll must be built before this test")).unwrap();
    assert_eq!(names(&ours), names(&real), "export names must equal {}", sys.display());
}
