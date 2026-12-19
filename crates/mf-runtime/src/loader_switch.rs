//! The ASI loader next to GTA5.exe: ModForge uses its own loader (crates/mf-loader, installed as `dinput8.dll`) and nothing else.
//! This engine installs it, refreshes older ModForge builds of it, and offers a *migration* for a third-party `dinput8.dll`. Rules:
//!   * never while the game runs; Legacy only; only when the folder is writable;
//!   * the current file is backed up and the backup verified (and test-restored) before anything changes;
//!   * a loader ModForge did not install is replaced only after typed confirmation `REPLACE` - never silently, never deleted;
//!   * every write is verified; any failure puts the previous file back; the last change can be undone.
//! Earlier ModForge builds of the loader are recognised (by ModForge's own record, or by the strings every build carries), so they are
//! updated rather than treated as somebody else's file.
use crate::bundle::{sha256_hex, Bundle};
use crate::installer::{self, write_verified, AfterWrite, LOADER_NAME};
use mf_core::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const RECORD: &str = "loader-switch.json";
pub const CONFIRM_WORD: &str = "REPLACE";

/// What is installed as `dinput8.dll`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Missing,
    /// The ModForge Loader bundled with this app, byte for byte.
    Modforge,
    /// An earlier build of the ModForge Loader: ours, but not the bundled one. Updated without confirmation.
    ModforgeOlder,
    /// Anything else (for example Ultimate ASI Loader, or another mod's proxy). Never touched without typed confirmation.
    Foreign,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchRecord { pub from: Kind, pub to: Kind, pub backup: Option<String>, pub backup_sha256: Option<String>, pub installed_sha256: String, pub at: u64 }

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub current: Kind,
    pub current_sha256: Option<String>,
    pub bundled_version: Option<String>,
    pub bundled_sha256: Option<String>,
    pub last_switch: Option<SwitchRecord>,
    /// An older ModForge Loader is installed; the one Install or update action refreshes it.
    pub own_outdated: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchPlan { pub steps: Vec<String>, pub warnings: Vec<String>, pub blocked: Option<String>, pub needs_confirmation: bool, pub confirm_word: String, pub needs_admin: bool, pub kind: Kind }

fn hash_of(p: &Path) -> Option<String> { std::fs::read(p).ok().map(|b| sha256_hex(&b)) }
fn io(ctx: &str, e: std::io::Error) -> Error { Error::Io { context: ctx.into(), source: e } }
fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
fn read_record(root: &Path) -> Option<SwitchRecord> { serde_json::from_slice(&std::fs::read(root.join(RECORD)).ok()?).ok() }

fn contains(hay: &[u8], needle: &[u8]) -> bool { !needle.is_empty() && hay.windows(needle.len()).any(|w| w == needle) }
/// Every build of the ModForge Loader carries these strings (its log banner, the plugin it loads, the export it forwards). A third-party loader does not carry the first two.
pub fn looks_like_modforge_loader(bytes: &[u8]) -> bool {
    bytes.starts_with(b"MZ") && contains(bytes, b"ModForge Loader") && contains(bytes, b"modforge_runtime.asi") && contains(bytes, b"DirectInput8Create")
}

/// How a loader file was recognised. This is the single place that decides what `dinput8.dll` is; installation, verification, updates and recovery all use it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    Absent,
    /// Its SHA-256 equals the ModForge Loader bundled with this app.
    BundledHash,
    /// Its SHA-256 equals the file ModForge's own install record says it wrote.
    InstallRecord,
    /// Not bundled and not recorded, but it carries the strings every ModForge Loader build carries (older builds, or a record that was lost).
    EmbeddedMarkers,
    /// Matches nothing of ours.
    NoMatch,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Identity { pub kind: Kind, pub sha256: Option<String>, pub reason: Reason }

impl Identity {
    /// One plain sentence saying what the file is and how that was established.
    pub fn sentence(&self) -> &'static str {
        match (self.kind, self.reason) {
            (Kind::Missing, _) => "No loader is installed.",
            (Kind::Modforge, _) => "The current ModForge Loader (matches the bundled copy by hash).",
            (Kind::ModforgeOlder, Reason::InstallRecord) => "An older ModForge Loader (it is the file ModForge installed, per its install record). An update is available.",
            (Kind::ModforgeOlder, _) => "An older ModForge Loader (recognised by its embedded ModForge markers). An update is available.",
            (Kind::Foreign, _) => "A loader that is not ModForge's (it matches neither the bundled loader nor anything ModForge installed). It is left alone.",
        }
    }
}

pub fn identify(game_dir: &Path, bundle: &Bundle, data_root: &Path) -> Identity {
    let Ok(bytes) = std::fs::read(game_dir.join(LOADER_NAME)) else { return Identity { kind: Kind::Missing, sha256: None, reason: Reason::Absent } };
    let h = sha256_hex(&bytes);
    let id = |kind, reason| Identity { kind, sha256: Some(h.clone()), reason };
    if bundle.manifest.modforge_loader.as_ref().map(|l| l.file.sha256 == h).unwrap_or(false) { return id(Kind::Modforge, Reason::BundledHash); }
    if read_record(data_root).map(|r| r.to != Kind::Foreign && r.to != Kind::Missing && r.installed_sha256 == h).unwrap_or(false) { return id(Kind::ModforgeOlder, Reason::InstallRecord); }
    if looks_like_modforge_loader(&bytes) { return id(Kind::ModforgeOlder, Reason::EmbeddedMarkers); }
    id(Kind::Foreign, Reason::NoMatch)
}

pub fn classify(game_dir: &Path, bundle: &Bundle, data_root: &Path) -> (Kind, Option<String>) { let i = identify(game_dir, bundle, data_root); (i.kind, i.sha256) }

pub fn own_outdated(game_dir: &Path, bundle: &Bundle, data_root: &Path) -> bool { bundle.modforge_loader.is_some() && classify(game_dir, bundle, data_root).0 == Kind::ModforgeOlder }

pub fn status(game_dir: &Path, bundle: &Bundle, data_root: &Path) -> Status {
    let (current, current_sha256) = classify(game_dir, bundle, data_root);
    Status { current, current_sha256, bundled_version: bundle.manifest.modforge_loader.as_ref().map(|l| l.version.clone()), bundled_sha256: bundle.manifest.modforge_loader.as_ref().map(|l| l.file.sha256.clone()), own_outdated: current == Kind::ModforgeOlder, last_switch: read_record(data_root) }
}

pub fn plan(game_dir: &Path, bundle: &Bundle, data_root: &Path, game_running: bool) -> SwitchPlan { plan_with(game_dir, bundle, data_root, game_running, &installer::write_probe) }

pub fn plan_with(game_dir: &Path, bundle: &Bundle, data_root: &Path, game_running: bool, probe: &dyn Fn(&Path) -> std::io::Result<()>) -> SwitchPlan {
    let (cur, _) = classify(game_dir, bundle, data_root);
    let mut p = SwitchPlan { steps: vec![], warnings: vec![], blocked: None, needs_confirmation: false, confirm_word: CONFIRM_WORD.into(), needs_admin: false, kind: cur };
    if game_running { p.blocked = Some("Close GTA V first. The loader is never changed while the game runs.".into()); return p; }
    if !game_dir.join("GTA5.exe").is_file() { p.blocked = Some("This folder does not contain GTA5.exe (GTA V Legacy).".into()); return p; }
    if bundle.modforge_loader.is_none() { p.blocked = Some("This build of ModForge does not include the ModForge Loader.".into()); return p; }
    if cur == Kind::Modforge { p.blocked = Some("The ModForge Loader is already in place and verified.".into()); return p; }
    if let Err(e) = probe(game_dir) {
        if installer::is_access_denied(&e) { p.needs_admin = true; p.warnings.push(installer::ADMIN_NOTE.into()); }
        else { p.blocked = Some(format!("{} Nothing was changed.", installer::explain_io(&e))); return p; }
    }
    match cur {
        Kind::Missing => p.steps.push(format!("Add the ModForge Loader as {LOADER_NAME}")),
        Kind::ModforgeOlder => { p.steps.push(format!("Back up the older ModForge Loader and verify the backup")); p.steps.push("Replace it with the bundled ModForge Loader".into()); }
        _ => {
            p.needs_confirmation = true;
            p.warnings.push(format!("The existing {LOADER_NAME} was not installed by ModForge (for example Ultimate ASI Loader). It will be backed up, the backup verified and test-restored, and only then replaced. Nothing is deleted, and you can put it back from the Recovery tab. Type {CONFIRM_WORD} to approve."));
            p.steps.push(format!("Back up the existing {LOADER_NAME} and verify the backup"));
            p.steps.push("Replace it with the bundled ModForge Loader".into());
        }
    }
    p.steps.push("Verify the new file by its hash; put the old one back if anything fails".into());
    p.warnings.push("The ModForge Loader is experimental until its in-game stability tests pass. No loader can promise it will never crash GTA V; if something goes wrong use safe mode or restore the previous loader in Recovery.".into());
    p
}

/// Install, update or migrate to the bundled ModForge Loader. `typed` must equal `REPLACE` when the plan says so.
pub fn apply(approved: bool, typed: &str, game_dir: &Path, bundle: &Bundle, data_root: &Path, game_running: bool, after: AfterWrite) -> Result<String> {
    if !approved { return Err(Error::Blocked("This needs your approval first.".into())); }
    let pl = plan(game_dir, bundle, data_root, game_running);
    if let Some(b) = pl.blocked { return Err(Error::Blocked(b)); }
    if pl.needs_admin { return Err(installer::permission_needed()); }
    if pl.needs_confirmation && typed != CONFIRM_WORD { return Err(Error::Blocked(format!("Type {CONFIRM_WORD} to confirm replacing a loader ModForge did not install."))); }
    let bytes = bundle.modforge_loader.as_ref().ok_or_else(|| Error::Blocked("Loader not bundled.".into()))?;
    let (cur, cur_hash) = classify(game_dir, bundle, data_root);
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
    let rec = SwitchRecord { from: cur, to: Kind::Modforge, backup: backup.map(|p| p.display().to_string()), backup_sha256: cur_hash, installed_sha256: sha256_hex(bytes), at: now() };
    if let Err(e) = std::fs::write(data_root.join(RECORD), serde_json::to_vec_pretty(&rec).unwrap_or_default()) {
        match &prior { Some(b) => { let _ = std::fs::write(&dest, b); } None => { let _ = std::fs::remove_file(&dest); } }
        return Err(Error::Other(format!("Could not save the loader record: {}. The previous loader was put back.", installer::explain_io(&e))));
    }
    Ok(match cur {
        Kind::Missing => "ModForge Loader installed and verified.".to_string(),
        Kind::ModforgeOlder => "ModForge Loader updated and verified. The older build is backed up.".to_string(),
        _ => "Migrated to the ModForge Loader and verified. The previous loader is backed up and can be restored from Recovery.".to_string(),
    })
}

/// Undo the last change: put the backed-up loader back (or remove ours if there was none). Refuses if the file changed since.
pub fn restore_previous(game_dir: &Path, data_root: &Path, game_running: bool) -> Result<String> {
    if game_running { return Err(Error::Blocked("Close GTA V first.".into())); }
    let rec = read_record(data_root).ok_or_else(|| Error::Blocked("There is no earlier loader change to undo.".into()))?;
    let dest = game_dir.join(LOADER_NAME);
    if hash_of(&dest).as_deref() != Some(rec.installed_sha256.as_str()) { return Err(Error::Blocked(format!("{LOADER_NAME} has changed since ModForge installed it, so it will not be overwritten."))); }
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
    use crate::bundle::{BundleManifest, Compat, FileEntry, OwnLoaderEntry, SCHEMA};
    fn fe(n: &str, b: &[u8]) -> FileEntry { FileEntry { name: n.into(), sha256: sha256_hex(b), size: b.len() as u64 } }
    /// Fake loaders: every real build contains these strings, so the fake ones do too.
    pub fn own(tag: &str) -> Vec<u8> { format!("MZ--ModForge Loader--modforge_runtime.asi--DirectInput8Create--{tag}").into_bytes() }
    const ULT: &[u8] = b"MZ-ULTIMATE-ASI-LOADER-bytes";
    fn bundle(tag: &str) -> Bundle {
        let o = own(tag);
        Bundle {
            manifest: BundleManifest { schema: SCHEMA, runtime_version: "1".into(), protocol: 1, asi: fe("modforge_runtime.asi", b"x"), loader: None,
                modforge_loader: Some(OwnLoaderEntry { file: fe("modforge-loader.dll", &o), version: tag.into() }),
                compat: Compat { game: "gta5".into(), editions: vec!["legacy".into()], known_builds: vec![], native_access: false, requires_loader: true }, commit: None },
            asi: b"x".to_vec(), loader: None, modforge_loader: Some(o), notices: None }
    }
    struct Env { game: tempfile::TempDir, data: tempfile::TempDir }
    fn env(loader: Option<&[u8]>) -> Env { let e = Env { game: tempfile::tempdir().unwrap(), data: tempfile::tempdir().unwrap() }; std::fs::write(e.game.path().join("GTA5.exe"), b"MZ").unwrap(); if let Some(l) = loader { std::fs::write(e.game.path().join(LOADER_NAME), l).unwrap(); } e }
    fn ok(_: &Path) -> Result<()> { Ok(()) }
    fn file(e: &Env) -> Option<Vec<u8>> { std::fs::read(e.game.path().join(LOADER_NAME)).ok() }
    fn go(e: &Env, b: &Bundle, typed: &str) -> Result<String> { apply(true, typed, e.game.path(), b, e.data.path(), false, &ok) }

    #[test]
    fn classification() {
        let b = bundle("new");
        assert_eq!(classify(env(None).game.path(), &b, env(None).data.path()).0, Kind::Missing);
        let (e, d) = (env(Some(&own("new"))), tempfile::tempdir().unwrap());
        assert_eq!(classify(e.game.path(), &b, d.path()).0, Kind::Modforge);
        // a previous ModForge build: recognised from its strings even with no record at all
        let e = env(Some(&own("old")));
        assert_eq!(classify(e.game.path(), &b, e.data.path()).0, Kind::ModforgeOlder);
        // somebody else's loader is foreign, even one that mentions DirectInput8Create
        for foreign in [ULT, &b"MZ-other DirectInput8Create proxy"[..], &b"not a pe ModForge Loader modforge_runtime.asi DirectInput8Create"[..]] {
            let e = env(Some(foreign));
            assert_eq!(classify(e.game.path(), &b, e.data.path()).0, Kind::Foreign, "{:?}", String::from_utf8_lossy(foreign));
        }
    }

    #[test]
    fn install_update_and_status() {
        let (e, b1) = (env(None), bundle("v1"));
        assert!(go(&e, &b1, "").unwrap().contains("installed"));
        assert_eq!(file(&e).unwrap(), own("v1"));
        assert_eq!(status(e.game.path(), &b1, e.data.path()).current, Kind::Modforge);
        assert!(plan(e.game.path(), &b1, e.data.path(), false).blocked.unwrap().contains("already"));
        let b2 = bundle("v2");
        let st = status(e.game.path(), &b2, e.data.path());
        assert!(st.own_outdated && st.current == Kind::ModforgeOlder);
        let p = plan(e.game.path(), &b2, e.data.path(), false);
        assert!(!p.needs_confirmation && p.blocked.is_none(), "an older ModForge loader updates without typed confirmation");
        assert!(go(&e, &b2, "").unwrap().contains("updated"));
        assert_eq!(file(&e).unwrap(), own("v2"));
    }

    #[test]
    fn migration_from_a_third_party_loader_needs_typed_approval_backs_up_and_can_be_undone() {
        let (e, b) = (env(Some(ULT)), bundle("v1"));
        let p = plan(e.game.path(), &b, e.data.path(), false);
        assert!(p.needs_confirmation && p.kind == Kind::Foreign);
        assert!(go(&e, &b, "").is_err() && go(&e, &b, "replace").is_err(), "no typed word, no change");
        assert_eq!(file(&e).unwrap(), ULT);
        assert!(go(&e, &b, "REPLACE").unwrap().contains("Migrated"));
        assert_eq!(file(&e).unwrap(), own("v1"));
        let rec = read_record(e.data.path()).unwrap();
        assert_eq!(std::fs::read(rec.backup.unwrap()).unwrap(), ULT, "the original is kept, verified");
        assert!(restore_previous(e.game.path(), e.data.path(), false).is_ok());
        assert_eq!(file(&e).unwrap(), ULT);
    }

    #[test]
    fn nothing_changes_while_the_game_runs_or_on_failure() {
        let (e, b) = (env(Some(ULT)), bundle("v1"));
        assert!(apply(true, "REPLACE", e.game.path(), &b, e.data.path(), true, &ok).is_err());
        let fail = |_: &Path| -> Result<()> { Err(Error::Other("boom".into())) };
        let err = apply(true, "REPLACE", e.game.path(), &b, e.data.path(), false, &fail).unwrap_err().to_string();
        assert!(err.contains("put back"), "{err}");
        assert_eq!(file(&e).unwrap(), ULT);
        assert!(apply(false, "REPLACE", e.game.path(), &b, e.data.path(), false, &ok).is_err(), "approval required");
    }

    #[test]
    fn missing_loader_install_rolls_back_to_nothing() {
        let (e, b) = (env(None), bundle("v1"));
        let fail = |_: &Path| -> Result<()> { Err(Error::Other("boom".into())) };
        assert!(apply(true, "", e.game.path(), &b, e.data.path(), false, &fail).is_err());
        assert!(file(&e).is_none());
    }

    #[test]
    fn safe_flag_and_crash_markers() {
        let d = tempfile::tempdir().unwrap();
        set_safe_mode(d.path(), Some("modforge-only")).unwrap();
        assert_eq!(read_safe_flag(d.path()).as_deref(), Some("modforge-only"));
        set_safe_mode(d.path(), None).unwrap();
        assert!(read_safe_flag(d.path()).is_none());
        std::fs::write(d.path().join("launch-1.marker"), b"1").unwrap(); std::fs::write(d.path().join("launch-2.marker"), b"1").unwrap(); std::fs::write(d.path().join("loader.log"), b"a\nb\nc\n").unwrap();
        assert_eq!(reset_crash_markers(d.path()), 2);
        assert_eq!(read_log_tail(d.path(), 2), vec!["b", "c"]);
    }
}
