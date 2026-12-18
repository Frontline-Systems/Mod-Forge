//! Choosing which `dinput8.dll` loader sits next to GTA5.exe: Ultimate ASI Loader (the default) or the experimental ModForge Loader.
//! Kept apart from `installer` on purpose (docs/LOADER_SCOPE.md §0: the loader is modular). Rules:
//!   * never while the game runs; Legacy only; only when the folder is writable;
//!   * the current file is backed up and the backup verified (and test-restored) before anything changes;
//!   * a loader ModForge did not install ("other") is replaced only after typed confirmation `REPLACE`;
//!   * every write is verified; any failure puts the previous file back; the last switch can be undone.
use crate::bundle::{sha256_hex, Bundle};
use crate::installer::{self, write_verified, AfterWrite, LOADER_NAME};
use mf_core::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const RECORD: &str = "loader-switch.json";
pub const CONFIRM_WORD: &str = "REPLACE";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind { Missing, Ultimate, Modforge, Other }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Target { Ultimate, Modforge }
impl Target { fn kind(self) -> Kind { match self { Target::Ultimate => Kind::Ultimate, Target::Modforge => Kind::Modforge } } }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchRecord { pub from: Kind, pub to: Kind, pub backup: Option<String>, pub backup_sha256: Option<String>, pub installed_sha256: String, pub at: u64 }

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub current: Kind,
    pub current_sha256: Option<String>,
    pub modforge_loader_available: bool,
    pub modforge_loader_version: Option<String>,
    pub ultimate_available: bool,
    pub last_switch: Option<SwitchRecord>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchPlan { pub target: Target, pub steps: Vec<String>, pub warnings: Vec<String>, pub blocked: Option<String>, pub needs_confirmation: bool, pub confirm_word: String, pub needs_admin: bool }

fn hash_of(p: &Path) -> Option<String> { std::fs::read(p).ok().map(|b| sha256_hex(&b)) }
fn io(ctx: &str, e: std::io::Error) -> Error { Error::Io { context: ctx.into(), source: e } }
fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
fn read_record(root: &Path) -> Option<SwitchRecord> { serde_json::from_slice(&std::fs::read(root.join(RECORD)).ok()?).ok() }

pub fn classify(game_dir: &Path, bundle: &Bundle) -> (Kind, Option<String>) {
    match hash_of(&game_dir.join(LOADER_NAME)) {
        None => (Kind::Missing, None),
        Some(h) if bundle.manifest.modforge_loader.as_ref().map(|l| l.file.sha256 == h).unwrap_or(false) => (Kind::Modforge, Some(h)),
        Some(h) if bundle.manifest.loader.as_ref().map(|l| l.file.sha256 == h).unwrap_or(false) => (Kind::Ultimate, Some(h)),
        Some(h) => (Kind::Other, Some(h)),
    }
}

pub fn status(game_dir: &Path, bundle: &Bundle, data_root: &Path) -> Status {
    let (current, current_sha256) = classify(game_dir, bundle);
    Status { current, current_sha256, modforge_loader_available: bundle.modforge_loader.is_some(), modforge_loader_version: bundle.manifest.modforge_loader.as_ref().map(|l| l.version.clone()), ultimate_available: bundle.loader.is_some(), last_switch: read_record(data_root) }
}

fn payload(target: Target, bundle: &Bundle) -> Option<&Vec<u8>> { match target { Target::Modforge => bundle.modforge_loader.as_ref(), Target::Ultimate => bundle.loader.as_ref() } }

pub fn plan(target: Target, game_dir: &Path, bundle: &Bundle, data_root: &Path, game_running: bool) -> SwitchPlan { plan_with(target, game_dir, bundle, data_root, game_running, &installer::write_probe) }

pub fn plan_with(target: Target, game_dir: &Path, bundle: &Bundle, data_root: &Path, game_running: bool, probe: &dyn Fn(&Path) -> std::io::Result<()>) -> SwitchPlan {
    let _ = data_root;
    let mut p = SwitchPlan { target, steps: vec![], warnings: vec![], blocked: None, needs_confirmation: false, confirm_word: CONFIRM_WORD.into(), needs_admin: false };
    let (cur, _) = classify(game_dir, bundle);
    let name = match target { Target::Modforge => "the ModForge Loader (experimental)", Target::Ultimate => "Ultimate ASI Loader" };
    if game_running { p.blocked = Some("Close GTA V first. The loader is never changed while the game runs.".into()); return p; }
    if !game_dir.join("GTA5.exe").is_file() { p.blocked = Some("This folder does not contain GTA5.exe (GTA V Legacy).".into()); return p; }
    if payload(target, bundle).is_none() { p.blocked = Some(format!("This build of ModForge does not include {name}.")); return p; }
    if cur == target.kind() { p.blocked = Some(format!("{name} is already in place.")); return p; }
    if let Err(e) = probe(game_dir) { p.needs_admin = installer::is_access_denied(&e); p.blocked = Some(format!("{} Nothing was changed.", installer::explain_io(&e))); return p; }
    match cur {
        Kind::Missing => p.steps.push(format!("Add {name} as {LOADER_NAME}")),
        Kind::Other => {
            p.needs_confirmation = true;
            p.warnings.push(format!("The existing {LOADER_NAME} was not installed by ModForge. It will be backed up, the backup verified and test-restored, and only then replaced. Type {CONFIRM_WORD} to approve."));
            p.steps.push(format!("Back up the existing {LOADER_NAME} and verify the backup"));
            p.steps.push(format!("Replace it with {name}"));
        }
        _ => { p.steps.push(format!("Back up the current {LOADER_NAME} and verify the backup")); p.steps.push(format!("Replace it with {name}")); }
    }
    p.steps.push("Verify the new file by its hash; put the old one back if anything fails".into());
    p.steps.push("You can switch back at any time from Runtime Centre".into());
    if target == Target::Modforge {
        p.warnings.push("The ModForge Loader is experimental. Ultimate ASI Loader stays the default until it passes the in-game tests. No loader can promise it will never crash GTA V; if something goes wrong, switch back here or use safe mode.".into());
    }
    p
}

/// Apply an approved switch. `typed` must equal `REPLACE` when the plan says so.
pub fn apply(target: Target, approved: bool, typed: &str, game_dir: &Path, bundle: &Bundle, data_root: &Path, game_running: bool, after: AfterWrite) -> Result<String> {
    if !approved { return Err(Error::Blocked("This needs your approval first.".into())); }
    let pl = plan(target, game_dir, bundle, data_root, game_running);
    if let Some(b) = pl.blocked { return Err(Error::Blocked(b)); }
    if pl.needs_confirmation && typed != CONFIRM_WORD { return Err(Error::Blocked(format!("Type {CONFIRM_WORD} to confirm replacing a loader ModForge did not install."))); }
    let bytes = payload(target, bundle).ok_or_else(|| Error::Blocked("Loader not bundled.".into()))?;
    let (cur, cur_hash) = classify(game_dir, bundle);
    let dest = game_dir.join(LOADER_NAME);
    std::fs::create_dir_all(data_root).map_err(|e| io("Could not create the ModForge data folder", e))?;

    // 1. verified backup (+ restore test) of whatever is there
    let mut backup: Option<PathBuf> = None;
    let prior = std::fs::read(&dest).ok();
    if let Some(b) = &prior {
        let bdir = data_root.join("loader-backups").join(format!("{}-{:?}", now(), cur));
        std::fs::create_dir_all(&bdir).map_err(|e| io("Could not create the backup folder", e))?;
        let to = bdir.join(LOADER_NAME);
        std::fs::write(&to, b).map_err(|e| io("Could not back up the existing loader", e))?;
        if hash_of(&to) != cur_hash { return Err(Error::Other("The backup did not verify. Nothing was changed.".into())); }
        let probe = bdir.join("restore-test.tmp");
        std::fs::copy(&to, &probe).map_err(|e| io("Restore test failed", e))?;
        let ok = hash_of(&probe) == cur_hash;
        let _ = std::fs::remove_file(&probe);
        if !ok { return Err(Error::Other("The restore test failed. Nothing was changed.".into())); }
        backup = Some(to);
    }

    // 2. write and verify; roll back on any failure
    let result = write_verified(&dest, bytes, after).and_then(|_| if hash_of(&dest).as_deref() == Some(&sha256_hex(bytes)) { Ok(()) } else { Err(Error::Other("The new loader did not match the bundle after writing.".into())) });
    if let Err(e) = result {
        match &prior { Some(b) => { let _ = std::fs::write(&dest, b); } None => { let _ = std::fs::remove_file(&dest); } }
        let shown = match &e { Error::Io { context, source } => format!("{context}: {}", installer::explain_io(source)), o => o.to_string() };
        return Err(Error::Other(format!("{shown} The previous loader was put back; your files are as they were.")));
    }
    let rec = SwitchRecord { from: cur, to: target.kind(), backup: backup.map(|p| p.display().to_string()), backup_sha256: cur_hash, installed_sha256: sha256_hex(bytes), at: now() };
    std::fs::write(data_root.join(RECORD), serde_json::to_vec_pretty(&rec).unwrap_or_default()).map_err(|e| io("Could not save the switch record", e))?;
    Ok(format!("Loader switched and verified. {} The previous file is backed up.", match target { Target::Modforge => "ModForge Loader (experimental) is now in place.", Target::Ultimate => "Ultimate ASI Loader is in place." }))
}

/// Undo the last switch: put the backed-up loader back (or remove ours if there was none). Refuses if the file changed since.
pub fn restore_previous(game_dir: &Path, data_root: &Path, game_running: bool) -> Result<String> {
    if game_running { return Err(Error::Blocked("Close GTA V first.".into())); }
    let rec = read_record(data_root).ok_or_else(|| Error::Blocked("There is no earlier loader switch to undo.".into()))?;
    let dest = game_dir.join(LOADER_NAME);
    if hash_of(&dest).as_deref() != Some(rec.installed_sha256.as_str()) { return Err(Error::Blocked(format!("{LOADER_NAME} has changed since ModForge switched it, so it will not be overwritten."))); }
    match (&rec.backup, &rec.backup_sha256) {
        (Some(b), Some(h)) => {
            let bytes = std::fs::read(b).map_err(|e| io("Could not read the backup", e))?;
            if &sha256_hex(&bytes) != h { return Err(Error::Other("The backup no longer matches its recorded hash. Nothing was changed.".into())); }
            write_verified(&dest, &bytes, &|_| Ok(())).map_err(|e| Error::Other(format!("Could not restore: {e}")))?;
        }
        _ => std::fs::remove_file(&dest).map_err(|e| io("Could not remove the loader", e))?,
    }
    let _ = std::fs::remove_file(data_root.join(RECORD));
    Ok("The previous loader is back in place.".into())
}

// ---- the loader's own data folder (safe mode, diagnostics) ----
pub fn set_safe_mode(loader_dir: &Path, mode: Option<&str>) -> Result<()> {
    match mode {
        None => { let _ = std::fs::remove_file(loader_dir.join("safe.flag")); Ok(()) }
        Some(m @ ("normal" | "modforge-only" | "pass-through")) => { std::fs::create_dir_all(loader_dir).map_err(|e| io("Could not create the loader folder", e))?; std::fs::write(loader_dir.join("safe.flag"), m).map_err(|e| io("Could not write safe.flag", e)) }
        Some(_) => Err(Error::Invalid("Unknown mode.".into())),
    }
}
/// Forget earlier unclean launches (used after the user has dealt with a crash loop).
pub fn reset_crash_markers(loader_dir: &Path) -> usize {
    let mut n = 0;
    if let Ok(rd) = std::fs::read_dir(loader_dir) { for e in rd.flatten() { let f = e.file_name().to_string_lossy().to_ascii_lowercase(); if f.starts_with("launch-") && f.ends_with(".marker") && std::fs::remove_file(e.path()).is_ok() { n += 1; } } }
    n
}
pub fn read_safe_flag(loader_dir: &Path) -> Option<String> { std::fs::read_to_string(loader_dir.join("safe.flag")).ok().map(|s| s.trim().to_string()) }
pub fn read_last_run(loader_dir: &Path) -> Option<String> { std::fs::read_to_string(loader_dir.join("last-run.json")).ok() }
pub fn read_log_tail(loader_dir: &Path, lines: usize) -> Vec<String> {
    let t = std::fs::read_to_string(loader_dir.join("loader.log")).unwrap_or_default();
    let v: Vec<&str> = t.lines().collect();
    v[v.len().saturating_sub(lines)..].iter().map(|s| s.to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bundle::{BundleManifest, Compat, FileEntry, LoaderEntry, OwnLoaderEntry, SCHEMA};
    fn fe(n: &str, b: &[u8]) -> FileEntry { FileEntry { name: n.into(), sha256: sha256_hex(b), size: b.len() as u64 } }
    const ULT: &[u8] = b"ULTIMATE-LOADER";
    const OWN: &[u8] = b"MODFORGE-LOADER";
    fn bundle(with_own: bool) -> Bundle {
        Bundle {
            manifest: BundleManifest { schema: SCHEMA, runtime_version: "1".into(), protocol: 1, asi: fe("modforge_runtime.asi", b"x"),
                loader: Some(LoaderEntry { file: fe(LOADER_NAME, ULT), version: "u".into(), licence: "MIT".into(), licence_file: "l".into() }),
                modforge_loader: with_own.then(|| OwnLoaderEntry { file: fe("modforge-loader.dll", OWN), version: "0".into() }),
                compat: Compat { game: "gta5".into(), editions: vec!["legacy".into()], known_builds: vec![], native_access: false, requires_loader: true }, commit: None },
            asi: b"x".to_vec(), loader: Some(ULT.to_vec()), modforge_loader: with_own.then(|| OWN.to_vec()), notices: None }
    }
    struct Env { game: tempfile::TempDir, data: tempfile::TempDir }
    fn env(loader: Option<&[u8]>) -> Env { let e = Env { game: tempfile::tempdir().unwrap(), data: tempfile::tempdir().unwrap() }; std::fs::write(e.game.path().join("GTA5.exe"), b"MZ").unwrap(); if let Some(l) = loader { std::fs::write(e.game.path().join(LOADER_NAME), l).unwrap(); } e }
    fn ok(_: &Path) -> Result<()> { Ok(()) }
    fn file(e: &Env) -> Option<Vec<u8>> { std::fs::read(e.game.path().join(LOADER_NAME)).ok() }

    #[test]
    fn ultimate_to_modforge_and_back() {
        let (e, b) = (env(Some(ULT)), bundle(true));
        assert_eq!(status(e.game.path(), &b, e.data.path()).current, Kind::Ultimate);
        let msg = apply(Target::Modforge, true, "", e.game.path(), &b, e.data.path(), false, &ok).unwrap();
        assert!(msg.contains("experimental"));
        assert_eq!(file(&e).unwrap(), OWN);
        assert_eq!(status(e.game.path(), &b, e.data.path()).current, Kind::Modforge);
        restore_previous(e.game.path(), e.data.path(), false).unwrap();
        assert_eq!(file(&e).unwrap(), ULT);
        assert!(restore_previous(e.game.path(), e.data.path(), false).is_err(), "nothing left to undo");
    }
    #[test]
    fn missing_loader_is_added_and_undo_removes_it() {
        let (e, b) = (env(None), bundle(true));
        apply(Target::Modforge, true, "", e.game.path(), &b, e.data.path(), false, &ok).unwrap();
        assert_eq!(file(&e).unwrap(), OWN);
        restore_previous(e.game.path(), e.data.path(), false).unwrap();
        assert!(file(&e).is_none());
    }
    #[test]
    fn foreign_loader_needs_typed_confirmation_and_is_restorable() {
        let (e, b) = (env(Some(b"SOMEONE-ELSES")), bundle(true));
        let p = plan(Target::Modforge, e.game.path(), &b, e.data.path(), false);
        assert!(p.needs_confirmation && p.blocked.is_none());
        assert!(apply(Target::Modforge, true, "", e.game.path(), &b, e.data.path(), false, &ok).is_err());
        assert!(apply(Target::Modforge, true, "replace", e.game.path(), &b, e.data.path(), false, &ok).is_err());
        assert_eq!(file(&e).unwrap(), b"SOMEONE-ELSES", "untouched until confirmed");
        apply(Target::Modforge, true, "REPLACE", e.game.path(), &b, e.data.path(), false, &ok).unwrap();
        restore_previous(e.game.path(), e.data.path(), false).unwrap();
        assert_eq!(file(&e).unwrap(), b"SOMEONE-ELSES");
    }
    #[test]
    fn blocked_cases() {
        let b = bundle(true);
        let e = env(Some(ULT));
        assert!(plan(Target::Modforge, e.game.path(), &b, e.data.path(), true).blocked.unwrap().contains("Close GTA V"));
        assert!(plan(Target::Ultimate, e.game.path(), &b, e.data.path(), false).blocked.unwrap().contains("already"));
        assert!(plan(Target::Modforge, e.game.path(), &bundle(false), e.data.path(), false).blocked.unwrap().contains("does not include"));
        let no_game = tempfile::tempdir().unwrap();
        assert!(plan(Target::Modforge, no_game.path(), &b, e.data.path(), false).blocked.unwrap().contains("GTA5.exe"));
        assert!(apply(Target::Modforge, false, "", e.game.path(), &b, e.data.path(), false, &ok).is_err(), "approval required");
        let denied = |_: &Path| -> std::io::Result<()> { Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied)) };
        assert!(plan_with(Target::Modforge, e.game.path(), &b, e.data.path(), false, &denied).blocked.is_some());
        assert_eq!(file(&e).unwrap(), ULT);
    }
    #[test]
    fn failure_during_write_rolls_back() {
        let (e, b) = (env(Some(ULT)), bundle(true));
        let fail = |_: &Path| -> Result<()> { Err(Error::Other("boom".into())) };
        let err = apply(Target::Modforge, true, "", e.game.path(), &b, e.data.path(), false, &fail).unwrap_err().to_string();
        assert!(err.contains("put back"), "{err}");
        assert_eq!(file(&e).unwrap(), ULT);
        assert!(read_record(e.data.path()).is_none());
        assert!(!e.game.path().join("dinput8.mf-new").exists());
    }
    #[test]
    fn undo_refuses_when_file_changed_since() {
        let (e, b) = (env(Some(ULT)), bundle(true));
        apply(Target::Modforge, true, "", e.game.path(), &b, e.data.path(), false, &ok).unwrap();
        std::fs::write(e.game.path().join(LOADER_NAME), b"user replaced it").unwrap();
        assert!(restore_previous(e.game.path(), e.data.path(), false).is_err());
        assert_eq!(file(&e).unwrap(), b"user replaced it");
    }
    #[test]
    fn corrupted_backup_is_refused() {
        let (e, b) = (env(Some(ULT)), bundle(true));
        apply(Target::Modforge, true, "", e.game.path(), &b, e.data.path(), false, &ok).unwrap();
        let rec = read_record(e.data.path()).unwrap();
        std::fs::write(rec.backup.unwrap(), b"damaged").unwrap();
        assert!(restore_previous(e.game.path(), e.data.path(), false).is_err());
        assert_eq!(file(&e).unwrap(), OWN, "nothing changed");
    }
    #[test]
    fn safe_mode_files() {
        let d = tempfile::tempdir().unwrap();
        set_safe_mode(d.path(), Some("pass-through")).unwrap();
        assert_eq!(read_safe_flag(d.path()).as_deref(), Some("pass-through"));
        assert!(set_safe_mode(d.path(), Some("bogus")).is_err());
        set_safe_mode(d.path(), None).unwrap();
        assert!(read_safe_flag(d.path()).is_none());
        std::fs::write(d.path().join("launch-1.marker"), b"1").unwrap(); std::fs::write(d.path().join("launch-2.marker"), b"1").unwrap(); std::fs::write(d.path().join("loader.log"), b"a\nb\nc\n").unwrap();
        assert_eq!(reset_crash_markers(d.path()), 2);
        assert_eq!(read_log_tail(d.path(), 2), ["b", "c"]);
    }
}
