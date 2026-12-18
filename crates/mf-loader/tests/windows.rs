//! Real-Windows tests (A2–A10 in docs/LOADER_TEST_PLAN.md). A host executable stands in for the game and loads our built
//! `dinput8.dll` from a temporary "game folder". These run on Windows CI; they are NOT a substitute for the in-game tests.
#![cfg(windows)]
use std::path::{Path, PathBuf};
use std::process::Command;

/// The loader under test: `MF_LOADER_DLL` (CI points it at the exact static-CRT build that ships), else the plain build.
fn loader_dll() -> PathBuf {
    if let Some(p) = std::env::var_os("MF_LOADER_DLL") { let p = PathBuf::from(p); assert!(p.is_file(), "MF_LOADER_DLL does not exist: {}", p.display()); return p; }
    let p = profile_dir().join("dinput8.dll");
    assert!(p.is_file(), "build mf-loader first");
    p
}

fn profile_dir() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target");
    let mut best: Option<PathBuf> = None;
    for sub in ["", "x86_64-pc-windows-msvc", "x86_64-pc-windows-gnu"] {
        for prof in ["release", "debug"] {
            let d = root.join(sub).join(prof);
            if d.join("loader_host.exe").is_file() && d.join("fixture_plugin.dll").is_file() {
                let t = std::fs::metadata(d.join("loader_host.exe")).and_then(|m| m.modified()).unwrap();
                if best.as_ref().map(|b| std::fs::metadata(b.join("loader_host.exe")).and_then(|m| m.modified()).unwrap() < t).unwrap_or(true) { best = Some(d); }
            }
        }
    }
    best.expect("build mf-loader and mf-loader-fixture first (cargo build -p mf-loader -p mf-loader-fixture)")
}

struct Game { _tmp: tempfile::TempDir, dir: PathBuf, data: PathBuf, out: PathBuf }

fn game(folder: &str) -> Game {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join(folder);
    std::fs::create_dir_all(&dir).unwrap();
    let p = profile_dir();
    std::fs::copy(p.join("loader_host.exe"), dir.join("GTA5.exe")).unwrap();
    std::fs::copy(loader_dll(), dir.join("dinput8.dll")).unwrap();
    let data = tmp.path().join("data");
    let out = tmp.path().join("plugin-out.txt");
    Game { dir, data, out, _tmp: tmp }
}
impl Game {
    fn plugin(&self, rel: &str) {
        let dest = self.dir.join(rel);
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        std::fs::copy(profile_dir().join("fixture_plugin.dll"), dest).unwrap();
    }
    fn run(&self, mode: &str, calls: u32) -> String {
        let o = Command::new(self.dir.join("GTA5.exe")).arg(self.dir.join("dinput8.dll")).arg(mode).arg(calls.to_string())
            .env("MODFORGE_LOADER_DIR", &self.data).env("MF_FIXTURE_OUT", &self.out).output().unwrap();
        assert!(o.status.success(), "host failed: {}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).into_owned()
    }
    fn inits(&self) -> usize { std::fs::read_to_string(&self.out).map(|s| s.lines().count()).unwrap_or(0) }
    fn last_run(&self) -> String { std::fs::read_to_string(self.data.join("last-run.json")).unwrap_or_default() }
}

fn system_result(mode: &str) -> String {
    let sys = dinput8::win::system_dinput8();
    let o = Command::new(profile_dir().join("loader_host.exe")).arg(sys).arg(mode).output().unwrap();
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn a2_same_result_as_system_library() {
    let g = game("Grand Theft Auto V");
    for mode in ["valid", "invalid"] {
        let ours = g.run(mode, 1);
        let sys = system_result(mode);
        assert_eq!(ours.lines().next(), sys.lines().next(), "{mode}: proxy result must equal the system library's");
        if mode == "invalid" { assert!(!ours.contains("HRESULT=0x00000000"), "sanity: the invalid call must fail on this machine: {ours}"); }
    }
    assert!(system_result("valid").contains("HRESULT=0x00000000"), "sanity: the valid call succeeds on this machine");
}

#[test]
fn a3_runtime_loaded_once_even_after_many_calls() {
    let g = game("game");
    g.plugin("modforge_runtime.asi");
    let out = g.run("valid", 5);
    assert_eq!(out.lines().filter(|l| l.contains("HRESULT=0x00000000")).count(), 5);
    assert_eq!(g.inits(), 1, "InitializeASI must run exactly once");
    let j = g.last_run();
    assert!(j.contains("\"outcome\":\"initialised\"") && j.contains("\"mode\":\"normal\""), "{j}");
    assert!(g.data.join("loader.log").is_file());
}

#[test]
fn a4_only_the_runtime_is_loaded() {
    let g = game("game");
    g.plugin("modforge_runtime.asi"); g.plugin("other.asi"); g.plugin("scripts/third.asi");
    g.run("valid", 1);
    assert_eq!(g.inits(), 1);
    let j = g.last_run();
    assert!(j.contains("third-party plugins are not supported"), "{j}");
}

#[test]
fn a5_pass_through_loads_nothing_but_still_forwards() {
    let g = game("game");
    g.plugin("modforge_runtime.asi");
    std::fs::create_dir_all(&g.data).unwrap();
    std::fs::write(g.data.join("safe.flag"), "pass-through").unwrap();
    let out = g.run("valid", 1);
    assert!(out.contains("HRESULT=0x00000000"));
    assert_eq!(g.inits(), 0);
    assert!(g.last_run().contains("\"mode\":\"pass-through\""));
}

#[test]
fn a5b_unreadable_flag_fails_safe() {
    let g = game("game");
    g.plugin("modforge_runtime.asi");
    std::fs::create_dir_all(&g.data).unwrap();
    std::fs::write(g.data.join("safe.flag"), "gibberish").unwrap();
    g.run("valid", 1);
    assert_eq!(g.inits(), 0);
}

#[test]
fn a5c_crash_loop_markers_escalate_to_pass_through() {
    let g = game("game");
    g.plugin("modforge_runtime.asi");
    std::fs::create_dir_all(&g.data).unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    for i in 0..3 {
        let f = std::fs::File::create(g.data.join(format!("launch-{}.marker", 1000 + i))).unwrap();
        f.set_modified(old).unwrap();
    }
    g.run("valid", 1);
    assert_eq!(g.inits(), 0);
    assert!(g.last_run().contains("repeated unclean launches"));
}

#[test]
fn a6_damaged_runtime_is_rejected_and_the_game_call_still_works() {
    let g = game("game");
    std::fs::write(g.dir.join("modforge_runtime.asi"), b"this is not a library").unwrap();
    let out = g.run("valid", 1);
    assert!(out.contains("HRESULT=0x00000000"), "fail open");
    assert!(g.last_run().contains("\"outcome\":\"rejected\""));
}

#[test]
fn a7_no_runtime_present_is_fine() {
    let g = game("game");
    assert!(g.run("valid", 1).contains("HRESULT=0x00000000"));
    assert_eq!(g.inits(), 0);
}

#[test]
fn a8_paths_with_spaces_and_non_ascii() {
    for name in ["Grand Theft Auto V", "Jeu — été ✓", &format!("{}end", "long folder ".repeat(10))] {
        let g = game(name);
        g.plugin("modforge_runtime.asi");
        g.run("valid", 1);
        assert_eq!(g.inits(), 1, "folder {name:?}");
    }
}

#[test]
fn a9_unwritable_data_folder_does_not_break_the_game() {
    let g = game("game");
    g.plugin("modforge_runtime.asi");
    // A file where the data folder should be: every diagnostic write fails.
    std::fs::write(&g.data, b"in the way").unwrap();
    let out = g.run("valid", 1);
    assert!(out.contains("HRESULT=0x00000000"));
    assert_eq!(g.inits(), 1, "the runtime still loads; only the diagnostics are lost");
}

#[test]
fn imports_contain_no_process_manipulation_apis() {
    let b = std::fs::read(loader_dll()).unwrap();
    let text = String::from_utf8_lossy(&b).to_lowercase();
    // VirtualProtect is deliberately not listed: the statically linked MSVC C runtime contains it. Our own source is checked for it in tests/denylist.rs.
    for bad in ["writeprocessmemory", "readprocessmemory", "createremotethread", "setwindowshookex", "ntunmapviewofsection", "minhook", "detours"] {
        assert!(!text.contains(bad), "binary mentions {bad}");
    }
}

#[allow(dead_code)]
fn _unused(_: &Path) {}
