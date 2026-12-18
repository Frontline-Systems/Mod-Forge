//! Portable detection logic (unit-tested on any OS). The Windows glue only feeds it names.
use mf_runtime::backend::{Character, GameBackend, GameInfo, ValueId};
use mf_core::{Error, Result};

/// Edition from the executable file name. Anything else is not a supported game.
pub fn edition_of(exe_name: &str) -> Option<&'static str> {
    match exe_name.to_ascii_lowercase().as_str() {
        "gta5.exe" => Some("legacy"),
        "gta5_enhanced.exe" => Some("enhanced"),
        _ => None,
    }
}

/// HEURISTIC: anti-cheat modules are recognised by name. Not proof of absence; the full module list is logged
/// so the heuristic can be checked against a real machine.
pub fn looks_like_anticheat(module_names: &[String]) -> bool {
    module_names.iter().any(|m| { let l = m.to_ascii_lowercase(); l.contains("battleye") || l.starts_with("beclient") || l.starts_with("beservice") })
}

pub struct Snapshot { pub exe_name: String, pub exe_size: u64, pub build_hash: String, pub modules: Vec<String> }

pub struct IngameBackend { pub snap: Snapshot }

fn unavailable() -> Error { Error::Blocked("Native access is not available in this runtime build, so game values cannot be read or changed yet.".into()) }

impl GameBackend for IngameBackend {
    fn info(&mut self) -> Result<GameInfo> {
        Ok(GameInfo {
            game: "gta5".into(),
            edition: edition_of(&self.snap.exe_name).unwrap_or("unknown").into(),
            online: false,
            battleye_active: looks_like_anticheat(&self.snap.modules),
            build_hash: self.snap.build_hash.clone(),
            synthetic: false,
            story_verified: false,
            natives_available: false,
        })
    }
    fn active_character(&mut self) -> Result<Character> { Err(unavailable()) }
    fn read(&mut self, _: Character, _: ValueId) -> Result<i64> { Err(unavailable()) }
    fn write(&mut self, _: Character, _: ValueId, _: i64) -> Result<()> { Err(unavailable()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mf_runtime::{compat::{BuildRegistry, KnownBuild, Verdict}, protocol::{Request, Response}, session::Runtime};

    fn backend(exe: &str, mods: &[&str]) -> IngameBackend {
        IngameBackend { snap: Snapshot { exe_name: exe.into(), exe_size: 1, build_hash: "h".into(), modules: mods.iter().map(|s| s.to_string()).collect() } }
    }

    #[test]
    fn edition_detection() {
        assert_eq!(edition_of("GTA5.exe"), Some("legacy"));
        assert_eq!(edition_of("gta5_enhanced.EXE"), Some("enhanced"));
        assert_eq!(edition_of("notepad.exe"), None);
    }

    #[test]
    fn anticheat_heuristic() {
        assert!(looks_like_anticheat(&["kernel32.dll".into(), "BEClient_x64.dll".into()]));
        assert!(!looks_like_anticheat(&["kernel32.dll".into(), "dinput8.dll".into()]));
    }

    #[test]
    fn even_a_registered_build_cannot_write_without_native_access() {
        let reg = BuildRegistry { builds: vec![KnownBuild { game: "gta5".into(), edition: "legacy".into(), build_hash: "h".into(), label: "t".into() }] };
        let mut rt = Runtime::new(backend("GTA5.exe", &["kernel32.dll"]), reg);
        match rt.handle(Request::Status) { Response::Status { verdict, info, .. } => { assert!(!info.synthetic); assert!(matches!(verdict, Verdict::UnknownBuild(_))); } x => panic!("{x:?}") }
        assert!(matches!(rt.handle(Request::Write { value: ValueId::Cash, expected: 1, new: 2 }), Response::Error { .. }));
        assert!(matches!(rt.handle(Request::ActiveCharacter), Response::Error { .. }));
    }
}
