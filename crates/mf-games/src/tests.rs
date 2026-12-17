use super::*;
use std::fs;

fn touch(dir: &Path, name: &str) {
    fs::write(dir.join(name), b"").unwrap();
}

fn game_dir(root: &Path, name: &str, files: &[&str]) -> PathBuf {
    let d = root.join(name);
    fs::create_dir_all(&d).unwrap();
    for f in files {
        touch(&d, f);
    }
    d
}

#[test]
fn legacy_and_enhanced_are_told_apart() {
    let t = tempfile::tempdir().unwrap();
    let legacy = game_dir(t.path(), "Grand Theft Auto V", &["GTA5.exe", "PlayGTAV.exe"]);
    let enhanced = game_dir(t.path(), "Grand Theft Auto V Enhanced", &["GTA5_Enhanced.exe", "PlayGTAV.exe"]);
    // An Enhanced folder that also carries GTA5.exe must not count as Legacy.
    let mixed = game_dir(t.path(), "Mixed", &["GTA5.exe", "GTA5_Enhanced.exe"]);

    let l = adapter_for("gta5-legacy").unwrap();
    let e = adapter_for("gta5-enhanced").unwrap();
    assert!(l.validate(&legacy).valid && !e.validate(&legacy).valid);
    assert!(e.validate(&enhanced).valid && !l.validate(&enhanced).valid);
    assert!(e.validate(&mixed).valid && !l.validate(&mixed).valid);
}

#[test]
fn optional_checks_do_not_invalidate() {
    let t = tempfile::tempdir().unwrap();
    let d = game_dir(t.path(), "RDR2", &["RDR2.exe"]);
    let v = adapter_for("rdr2").unwrap().validate(&d);
    assert!(v.valid);
    assert!(v.checks.iter().any(|c| !c.passed && !c.required));
}

#[test]
fn detect_finds_games_and_dedupes() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("lib");
    fs::create_dir_all(&lib).unwrap();
    let rdr = game_dir(&lib, "Red Dead Redemption 2", &["RDR2.exe"]);
    game_dir(&lib, "Unrelated", &["notepad.exe"]);
    let fivem = game_dir(t.path(), "FiveM", &["FiveM.exe"]);
    let loc = StaticLocator {
        direct: vec![
            Candidate { path: fivem.clone(), origin: Origin::FiveM },
            Candidate { path: rdr.clone(), origin: Origin::Rockstar }, // duplicate of the library entry
        ],
        roots: vec![(lib, Origin::Steam)],
    };
    let found = detect(&loc);
    let ids: Vec<_> = found.iter().map(|d| d.game_id).collect();
    assert_eq!(found.len(), 2, "{ids:?}");
    assert!(ids.contains(&"rdr2") && ids.contains(&"fivem"));
}

#[test]
fn detect_ignores_missing_candidates_and_never_writes() {
    let t = tempfile::tempdir().unwrap();
    let d = game_dir(t.path(), "G", &["FiveM.exe"]);
    let before: Vec<_> = fs::read_dir(&d).unwrap().flatten().map(|e| e.file_name()).collect();
    let loc = StaticLocator {
        direct: vec![
            Candidate { path: t.path().join("does-not-exist"), origin: Origin::Common },
            Candidate { path: d.clone(), origin: Origin::Common },
        ],
        roots: vec![],
    };
    assert_eq!(detect(&loc).len(), 1);
    let after: Vec<_> = fs::read_dir(&d).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(before, after);
}

#[test]
fn parses_steam_vdf_and_epic_manifest() {
    let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n\t}\n}";
    let libs = parse_steam_libraries(vdf);
    assert_eq!(libs, vec![PathBuf::from(r"C:\Program Files (x86)\Steam"), PathBuf::from(r"D:\SteamLibrary")]);
    assert_eq!(
        parse_epic_manifest(r#"{"InstallLocation":"D:\\Epic\\GTAV","AppName":"x"}"#),
        Some(PathBuf::from(r"D:\Epic\GTAV"))
    );
    assert_eq!(parse_epic_manifest("not json"), None);
    assert_eq!(parse_epic_manifest(r#"{"InstallLocation":""}"#), None);
}
