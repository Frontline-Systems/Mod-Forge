//! Safe install/update/repair/uninstall of the runtime into a GTA V Legacy folder.
//! Rules: never while the game runs; never overwrite a file ModForge did not install without a backup and approval;
//! never replace an existing ASI loader; verify after writing; roll back on any failure.
use crate::bundle::{sha256_hex, Bundle};
use mf_core::{Error, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const ASI_NAME: &str = "modforge_runtime.asi";
pub const LOADER_NAME: &str = "dinput8.dll";
const RECORD: &str = "install.json";
/// Other proxy-DLL names Ultimate ASI Loader supports (from its release notes). Their presence next to dinput8.dll may mean two loaders.
const OTHER_PROXIES: &[&str] = &["d3d9.dll", "d3d11.dll", "d3d12.dll", "dsound.dll", "version.dll", "winhttp.dll", "winmm.dll", "wininet.dll"];
const KNOWN_MODS: &[&str] = &["ScriptHookV.dll", "ScriptHookVDotNet.asi", "ScriptHookVDotNet2.dll", "OpenIV.asi", "OpenRPF.asi"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action { Install, Update, Repair, Uninstall }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FileState { Missing, Current, OlderOurs, Modified, Foreign }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LoaderState { Missing, Bundled, Other }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    pub version: String,
    pub asi_sha256: String,
    /// Backup of a file with our name that we replaced; restored on uninstall.
    pub replaced_backup: Option<String>,
    pub loader_installed_by_us: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inspection {
    pub folder: String,
    pub edition: Option<String>,
    pub runtime: FileState,
    pub loader: LoaderState,
    pub other_proxies: Vec<String>,
    pub existing_mods: Vec<String>,
    pub other_asi_files: Vec<String>,
    pub installed_version: Option<String>,
    /// Whether ModForge can create files in the game folder right now (checked with a throw-away file).
    pub writable: bool,
    /// Why not, in plain words, when it cannot.
    pub write_problem: Option<String>,
    /// The write problem is specifically "access denied".
    pub write_denied: bool,
    /// Leftover temporary files from an interrupted install (ours only).
    pub stale_temp_files: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub action: Action,
    pub steps: Vec<String>,
    pub backups: Vec<String>,
    pub warnings: Vec<String>,
    /// Set when the action cannot proceed; the text says why.
    pub blocked: Option<String>,
    /// True when the only obstacle is that Windows denied write access: running ModForge as administrator may fix it.
    pub needs_admin: bool,
    pub inspection: Inspection,
}

fn read_record(root: &Path) -> Option<Record> { serde_json::from_slice(&std::fs::read(root.join(RECORD)).ok()?).ok() }
fn hash_of(p: &Path) -> Option<String> { std::fs::read(p).ok().map(|b| sha256_hex(&b)) }
fn io(ctx: &str, e: std::io::Error) -> Error { Error::Io { context: ctx.into(), source: e } }

fn list_ci(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir).map(|r| r.filter_map(|e| e.ok()).filter(|e| e.path().is_file()).map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default()
}

/// Probe: try to create and delete a small file in the folder. Nothing is left behind.
pub fn write_probe(dir: &Path) -> std::io::Result<()> {
    let p = dir.join(format!(".modforge-write-test-{}", std::process::id()));
    std::fs::write(&p, b"x")?;
    std::fs::remove_file(&p)
}

/// Plain-language reading of the Windows errors people actually hit when writing into a game folder.
pub fn explain_io(e: &std::io::Error) -> String {
    match e.raw_os_error() {
        Some(5) => "Windows denied permission to write to this folder (error 5). Restarting ModForge as administrator usually fixes this.".into(),
        Some(32) | Some(33) => "A file is in use by another program (error 32/33). Close GTA V, the Rockstar launcher and any mod tools, then try again.".into(),
        Some(112) => "There is not enough free disk space (error 112).".into(),
        Some(3) | Some(2) => "A folder or file was not found (error 2/3). Check that the game folder still exists.".into(),
        Some(code) => format!("Windows reported error {code}: {e}."),
        None if e.kind() == std::io::ErrorKind::PermissionDenied => "Permission to write to this folder was denied.".into(),
        None => format!("{e}."),
    }
}

pub fn is_access_denied(e: &std::io::Error) -> bool { e.raw_os_error() == Some(5) || (e.raw_os_error().is_none() && e.kind() == std::io::ErrorKind::PermissionDenied) }

/// Names of the temporary files write_verified creates. Only these exact names are ever cleaned up.
const TEMP_NAMES: [&str; 2] = ["modforge_runtime.mf-new", "dinput8.mf-new"];

fn stale_temp(game_dir: &Path) -> Vec<String> { TEMP_NAMES.iter().filter(|n| game_dir.join(n).is_file()).map(|s| s.to_string()).collect() }

pub fn inspect(game_dir: &Path, bundle: &Bundle, data_root: &Path) -> Inspection { inspect_with(game_dir, bundle, data_root, &write_probe) }

pub fn inspect_with(game_dir: &Path, bundle: &Bundle, data_root: &Path, probe: &dyn Fn(&Path) -> std::io::Result<()>) -> Inspection {
    let files = list_ci(game_dir);
    let has = |n: &str| files.iter().any(|f| f.eq_ignore_ascii_case(n));
    let edition = if has("GTA5.exe") { Some("legacy".to_string()) } else if has("GTA5_Enhanced.exe") { Some("enhanced".to_string()) } else { None };
    let rec = read_record(data_root);
    let runtime = match hash_of(&game_dir.join(ASI_NAME)) {
        None => FileState::Missing,
        Some(h) if h == bundle.manifest.asi.sha256 => FileState::Current,
        Some(h) => match &rec { Some(r) if r.asi_sha256 == h => FileState::OlderOurs, Some(_) => FileState::Modified, None => FileState::Foreign },
    };
    let loader = match hash_of(&game_dir.join(LOADER_NAME)) {
        None => LoaderState::Missing,
        Some(h) if bundle.manifest.loader.as_ref().map(|l| l.file.sha256 == h).unwrap_or(false) => LoaderState::Bundled,
        Some(_) => LoaderState::Other,
    };
    let write_result = probe(game_dir);
    Inspection {
        folder: game_dir.display().to_string(), edition, runtime, loader,
        other_proxies: OTHER_PROXIES.iter().filter(|n| has(n)).map(|s| s.to_string()).collect(),
        existing_mods: KNOWN_MODS.iter().filter(|n| has(n)).map(|s| s.to_string()).collect(),
        other_asi_files: files.iter().filter(|f| f.to_ascii_lowercase().ends_with(".asi") && !f.eq_ignore_ascii_case(ASI_NAME)).cloned().collect(),
        installed_version: rec.map(|r| r.version),
        writable: write_result.is_ok(),
        write_problem: write_result.as_ref().err().map(explain_io),
        write_denied: write_result.as_ref().err().map(is_access_denied).unwrap_or(false),
        stale_temp_files: stale_temp(game_dir),
    }
}

pub fn plan(action: Action, game_dir: &Path, bundle: &Bundle, data_root: &Path, game_running: bool) -> Plan { plan_with(action, game_dir, bundle, data_root, game_running, &write_probe) }

pub fn plan_with(action: Action, game_dir: &Path, bundle: &Bundle, data_root: &Path, game_running: bool, probe: &dyn Fn(&Path) -> std::io::Result<()>) -> Plan {
    let ins = inspect_with(game_dir, bundle, data_root, probe);
    let mut p = Plan { action, steps: vec![], backups: vec![], warnings: vec![], blocked: None, needs_admin: false, inspection: ins.clone() };
    let block = |p: &mut Plan, m: &str| p.blocked = Some(m.into());
    if game_running { block(&mut p, "Close GTA V first. Nothing is installed, replaced or removed while the game runs."); return p; }
    match ins.edition.as_deref() {
        Some("legacy") => {}
        Some(_) => { block(&mut p, "Only GTA V Legacy is supported at present."); return p; }
        None => { block(&mut p, "This folder does not contain GTA5.exe."); return p; }
    }
    if !ins.writable {
        p.needs_admin = ins.write_denied;
        let why = ins.write_problem.clone().unwrap_or_else(|| "ModForge cannot write to the game folder.".into());
        block(&mut p, &format!("{why} Nothing was changed."));
        return p;
    }
    if !ins.stale_temp_files.is_empty() { p.steps.push(format!("Remove leftover temporary files from an interrupted install ({})", ins.stale_temp_files.join(", "))); }
    use FileState::*;
    match (action, ins.runtime) {
        (Action::Install, Missing) | (Action::Repair, Missing) => p.steps.push(format!("Copy {ASI_NAME} into the game folder")),
        (Action::Install, Current) => block(&mut p, "The runtime is already installed and verified."),
        (Action::Install, OlderOurs) => block(&mut p, "An older ModForge runtime is installed. Use Update."),
        (Action::Install, Foreign) | (Action::Install, Modified) | (Action::Repair, Foreign) | (Action::Repair, Modified) => {
            p.warnings.push(format!("A file named {ASI_NAME} already exists that does not match this ModForge build. It will be backed up first and can be restored on uninstall."));
            p.backups.push(ASI_NAME.into());
            p.steps.push(format!("Replace {ASI_NAME} with the verified bundled copy"));
        }
        (Action::Update, OlderOurs) => { p.backups.push(ASI_NAME.into()); p.steps.push(format!("Replace {ASI_NAME} with the newer bundled copy (rolled back if anything fails)")); }
        (Action::Update, Current) => block(&mut p, "The installed runtime is already up to date."),
        (Action::Update, Missing) => block(&mut p, "The runtime is not installed. Use Install."),
        (Action::Update, _) => block(&mut p, "The installed file was not placed by ModForge. Use Repair to replace it (it will be backed up)."),
        (Action::Repair, Current) => block(&mut p, "The installed runtime already matches the bundled copy."),
        (Action::Repair, OlderOurs) => { p.backups.push(ASI_NAME.into()); p.steps.push(format!("Replace {ASI_NAME} with the bundled copy")); }
        (Action::Uninstall, Missing) => block(&mut p, "The runtime is not installed."),
        (Action::Uninstall, Foreign) | (Action::Uninstall, Modified) => block(&mut p, "That file was not installed by ModForge, so it will not be removed."),
        (Action::Uninstall, _) => { p.backups.push(ASI_NAME.into()); p.steps.push(format!("Move {ASI_NAME} out of the game folder (a copy is kept)")); }
    }
    if p.blocked.is_some() { return p; }
    if matches!(action, Action::Install | Action::Update | Action::Repair) {
        match (ins.loader, &bundle.loader) {
            (LoaderState::Missing, Some(_)) => {
                let l = bundle.manifest.loader.as_ref();
                p.steps.push(format!("Add the bundled ASI loader ({LOADER_NAME}, Ultimate ASI Loader {}, {} licence); no loader is present", l.map(|l| l.version.as_str()).unwrap_or("?"), l.map(|l| l.licence.as_str()).unwrap_or("?")));
            }
            (LoaderState::Missing, None) => p.warnings.push(format!("No ASI loader ({LOADER_NAME}) is present and none is bundled. GTA V will not load the runtime until you add one (see the test guide).")),
            (LoaderState::Other, _) => p.warnings.push(format!("An existing {LOADER_NAME} was found and will not be touched. If it is an ASI loader the runtime will use it.")),
            (LoaderState::Bundled, _) => {}
        }
        if !ins.other_proxies.is_empty() { p.warnings.push(format!("Other proxy DLLs are present ({}). If more than one is an ASI loader, plugins may load twice.", ins.other_proxies.join(", "))); }
    }
    if !ins.existing_mods.is_empty() { p.warnings.push(format!("Existing mods left untouched: {}.", ins.existing_mods.join(", "))); }
    if action == Action::Uninstall { p.warnings.push("The ASI loader and other mods stay in place.".into()); }
    p
}

/// Test hook: called after each file is written; returning Err simulates a failure so rollback can be tested.
pub type AfterWrite<'a> = &'a dyn Fn(&Path) -> Result<()>;

#[derive(Debug)]
pub struct Applied { pub message: String, pub backup_dir: Option<PathBuf> }

fn stamp() -> String { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| format!("{}-{:09}", d.as_secs(), d.subsec_nanos())).unwrap_or_else(|_| "0".into()) }

pub(crate) fn write_verified(dest: &Path, bytes: &[u8], after: AfterWrite) -> Result<()> {
    let tmp = dest.with_extension("mf-new");
    std::fs::write(&tmp, bytes).map_err(|e| { let _ = std::fs::remove_file(&tmp); io("Could not write into the game folder", e) })?;
    if std::fs::read(&tmp).map(|b| sha256_hex(&b)).ok().as_deref() != Some(&sha256_hex(bytes)) { let _ = std::fs::remove_file(&tmp); return Err(Error::Other("The written file did not verify.".into())); }
    std::fs::rename(&tmp, dest).map_err(|e| { let _ = std::fs::remove_file(&tmp); io("Could not put the file in place", e) })?;
    after(dest)
}

/// Apply an approved action. Re-plans first so a stale approval cannot act on a changed folder.
pub fn apply(action: Action, approved: bool, game_dir: &Path, bundle: &Bundle, data_root: &Path, game_running: bool, after: AfterWrite) -> Result<Applied> {
    apply_with(action, approved, game_dir, bundle, data_root, game_running, after, &write_probe)
}

/// What the person sees when something fails: Windows errors in plain words, never a bare "os error 5".
fn explain_error(e: Error) -> Error {
    match e { Error::Io { context, source } => Error::Other(format!("{context}: {}", explain_io(&source))), other => other }
}

#[allow(clippy::too_many_arguments)]
pub fn apply_with(action: Action, approved: bool, game_dir: &Path, bundle: &Bundle, data_root: &Path, game_running: bool, after: AfterWrite, probe: &dyn Fn(&Path) -> std::io::Result<()>) -> Result<Applied> {
    apply_inner(action, approved, game_dir, bundle, data_root, game_running, after, probe).map_err(explain_error)
}

#[allow(clippy::too_many_arguments)]
fn apply_inner(action: Action, approved: bool, game_dir: &Path, bundle: &Bundle, data_root: &Path, game_running: bool, after: AfterWrite, probe: &dyn Fn(&Path) -> std::io::Result<()>) -> Result<Applied> {
    if !approved { return Err(Error::Blocked("This needs your approval first.".into())); }
    let pl = plan_with(action, game_dir, bundle, data_root, game_running, probe);
    if let Some(b) = pl.blocked { return Err(Error::Blocked(b)); }
    for n in stale_temp(game_dir) { let _ = std::fs::remove_file(game_dir.join(n)); }
    std::fs::create_dir_all(data_root).map_err(|e| io("Could not create the ModForge runtime folder", e))?;
    let bdir = data_root.join("backups").join(stamp());
    std::fs::create_dir_all(&bdir).map_err(|e| io("Could not create the backup folder", e))?;
    let asi_path = game_dir.join(ASI_NAME);
    let loader_path = game_dir.join(LOADER_NAME);
    let prev_record = read_record(data_root);

    // 1. back up whatever will be replaced or removed, and verify the copy
    let mut backed: Option<PathBuf> = None;
    if asi_path.is_file() {
        let to = bdir.join(ASI_NAME);
        std::fs::copy(&asi_path, &to).map_err(|e| io("Could not back up the existing file", e))?;
        if hash_of(&to) != hash_of(&asi_path) { return Err(Error::Other("The backup did not verify; nothing was changed.".into())); }
        backed = Some(to);
    }
    let prior_bytes = std::fs::read(&asi_path).ok();
    let loader_was_missing = !loader_path.exists();
    let mut wrote_loader = false;

    let result: Result<()> = (|| {
        match action {
            Action::Uninstall => {
                std::fs::remove_file(&asi_path).map_err(|e| io("Could not remove the runtime file", e))?;
                if let Some(r) = &prev_record { if let Some(rb) = &r.replaced_backup { let rb = PathBuf::from(rb); if rb.is_file() { std::fs::copy(&rb, &asi_path).map_err(|e| io("Could not restore the original file", e))?; } } }
            }
            _ => {
                write_verified(&asi_path, &bundle.asi, after)?;
                if let (true, Some(l)) = (loader_was_missing, &bundle.loader) { wrote_loader = true; write_verified(&loader_path, l, after)?; }
            }
        }
        Ok(())
    })();

    if let Err(e) = result {
        // roll back to exactly what was there before
        match &prior_bytes { Some(b) => { let _ = std::fs::write(&asi_path, b); } None => { let _ = std::fs::remove_file(&asi_path); } }
        if wrote_loader { let _ = std::fs::remove_file(&loader_path); }
        let shown = match &e { Error::Io { context, source } => format!("{context}: {}", explain_io(source)), other => other.to_string() };
        return Err(Error::Other(format!("{shown} Everything was rolled back; your files are as they were.")));
    }

    // 2. verify and record
    let msg = match action {
        Action::Uninstall => { let _ = std::fs::remove_file(data_root.join(RECORD)); "Runtime removed. A copy is kept in the ModForge data folder.".to_string() }
        _ => {
            if hash_of(&asi_path).as_deref() != Some(&bundle.manifest.asi.sha256) {
                match &prior_bytes { Some(b) => { let _ = std::fs::write(&asi_path, b); } None => { let _ = std::fs::remove_file(&asi_path); } }
                if wrote_loader { let _ = std::fs::remove_file(&loader_path); }
                return Err(Error::Other("The installed file did not match the bundle after writing. Rolled back.".into()));
            }
            // keep the first backup of a foreign file so uninstall can restore it
            let foreign = prev_record.as_ref().and_then(|r| r.replaced_backup.clone()).or_else(|| if pl.inspection.runtime == FileState::Foreign || pl.inspection.runtime == FileState::Modified { backed.as_ref().map(|p| p.display().to_string()) } else { None });
            let rec = Record { version: bundle.manifest.runtime_version.clone(), asi_sha256: bundle.manifest.asi.sha256.clone(), replaced_backup: foreign, loader_installed_by_us: wrote_loader || prev_record.map(|r| r.loader_installed_by_us).unwrap_or(false) };
            std::fs::write(data_root.join(RECORD), serde_json::to_vec_pretty(&rec).unwrap_or_default()).map_err(|e| io("Could not save the install record", e))?;
            format!("{} complete and verified.", match action { Action::Install => "Install", Action::Update => "Update", _ => "Repair" })
        }
    };
    Ok(Applied { message: msg, backup_dir: Some(bdir) })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyItem { pub name: String, pub status: String, pub detail: String }

pub fn verify(game_dir: &Path, bundle: &Bundle) -> Vec<VerifyItem> {
    let mut v = vec![];
    let one = |name: &str, expect: &str| match hash_of(&game_dir.join(name)) {
        None => VerifyItem { name: name.into(), status: "missing".into(), detail: "Not found in the game folder.".into() },
        Some(h) if h == expect => VerifyItem { name: name.into(), status: "ok".into(), detail: "Matches the bundled copy.".into() },
        Some(_) => VerifyItem { name: name.into(), status: "mismatch".into(), detail: "Differs from the bundled copy.".into() },
    };
    v.push(one(ASI_NAME, &bundle.manifest.asi.sha256));
    match (&bundle.manifest.loader, hash_of(&game_dir.join(LOADER_NAME))) {
        (Some(l), _) => v.push(one(LOADER_NAME, &l.file.sha256)),
        (None, Some(_)) => v.push(VerifyItem { name: LOADER_NAME.into(), status: "other".into(), detail: "An ASI loader (or other DLL) not supplied by ModForge is present; left alone.".into() }),
        (None, None) => v.push(VerifyItem { name: LOADER_NAME.into(), status: "missing".into(), detail: "No ASI loader found. This is a separate prerequisite.".into() }),
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bundle::{BundleManifest, Compat, FileEntry, LoaderEntry, SCHEMA};

    fn manifest(asi: &[u8], loader: Option<&[u8]>) -> BundleManifest {
        BundleManifest {
            schema: SCHEMA, runtime_version: "1.0.0".into(), protocol: crate::protocol::PROTOCOL_VERSION,
            asi: FileEntry { name: ASI_NAME.into(), sha256: sha256_hex(asi), size: asi.len() as u64 },
            loader: loader.map(|l| LoaderEntry { file: FileEntry { name: LOADER_NAME.into(), sha256: sha256_hex(l), size: l.len() as u64 }, version: "t".into(), licence: "MIT".into(), licence_file: "LICENSE-loader.txt".into() }),
            compat: Compat { game: "gta5".into(), editions: vec!["legacy".into()], known_builds: vec![], native_access: false, requires_loader: true },
            modforge_loader: None, commit: None,
        }
    }
    fn bundle(asi: &[u8], loader: Option<&[u8]>) -> Bundle { Bundle { manifest: manifest(asi, loader), asi: asi.to_vec(), loader: loader.map(|l| l.to_vec()), modforge_loader: None, notices: loader.map(|_| "notices".to_string()) } }
    struct Env { game: tempfile::TempDir, data: tempfile::TempDir }
    fn env() -> Env { let e = Env { game: tempfile::tempdir().unwrap(), data: tempfile::tempdir().unwrap() }; std::fs::write(e.game.path().join("GTA5.exe"), b"MZ").unwrap(); e }
    fn ok(_: &Path) -> Result<()> { Ok(()) }
    fn run(a: Action, e: &Env, b: &Bundle) -> Result<Applied> { apply(a, true, e.game.path(), b, e.data.path(), false, &ok) }
    fn read(e: &Env, n: &str) -> Vec<u8> { std::fs::read(e.game.path().join(n)).unwrap() }

    #[test]
    fn fresh_install_verifies_and_uninstall_removes() {
        let e = env(); let b = bundle(b"v1-asi", None);
        let p = plan(Action::Install, e.game.path(), &b, e.data.path(), false);
        assert!(p.blocked.is_none() && p.warnings.iter().any(|w| w.contains("No ASI loader")));
        run(Action::Install, &e, &b).unwrap();
        assert_eq!(read(&e, ASI_NAME), b"v1-asi");
        assert!(verify(e.game.path(), &b).iter().any(|i| i.name == ASI_NAME && i.status == "ok"));
        run(Action::Uninstall, &e, &b).unwrap();
        assert!(!e.game.path().join(ASI_NAME).exists());
    }

    #[test]
    fn nothing_happens_without_approval_or_while_game_runs() {
        let e = env(); let b = bundle(b"x", None);
        assert!(apply(Action::Install, false, e.game.path(), &b, e.data.path(), false, &ok).is_err());
        assert!(apply(Action::Install, true, e.game.path(), &b, e.data.path(), true, &ok).is_err());
        assert!(!e.game.path().join(ASI_NAME).exists());
    }

    #[test]
    fn blocked_for_enhanced_or_wrong_folder() {
        let e = env(); std::fs::remove_file(e.game.path().join("GTA5.exe")).unwrap();
        let b = bundle(b"x", None);
        assert!(plan(Action::Install, e.game.path(), &b, e.data.path(), false).blocked.is_some());
        std::fs::write(e.game.path().join("GTA5_Enhanced.exe"), b"MZ").unwrap();
        assert!(plan(Action::Install, e.game.path(), &b, e.data.path(), false).blocked.unwrap().contains("Legacy"));
    }

    #[test]
    fn foreign_file_with_our_name_is_backed_up_and_restored_on_uninstall() {
        let e = env(); std::fs::write(e.game.path().join(ASI_NAME), b"someone-elses").unwrap();
        let b = bundle(b"ours", None);
        let p = plan(Action::Install, e.game.path(), &b, e.data.path(), false);
        assert!(p.backups.contains(&ASI_NAME.to_string()) && p.warnings.iter().any(|w| w.contains("backed up")));
        let a = run(Action::Install, &e, &b).unwrap();
        assert_eq!(std::fs::read(a.backup_dir.unwrap().join(ASI_NAME)).unwrap(), b"someone-elses");
        assert_eq!(read(&e, ASI_NAME), b"ours");
        run(Action::Uninstall, &e, &b).unwrap();
        assert_eq!(read(&e, ASI_NAME), b"someone-elses");
    }

    #[test]
    fn uninstall_refuses_files_modforge_did_not_install() {
        let e = env(); std::fs::write(e.game.path().join(ASI_NAME), b"theirs").unwrap();
        assert!(run(Action::Uninstall, &e, &bundle(b"ours", None)).is_err());
        assert_eq!(read(&e, ASI_NAME), b"theirs");
    }

    #[test]
    fn update_replaces_older_and_rolls_back_exactly_on_failure() {
        let e = env(); run(Action::Install, &e, &bundle(b"old", None)).unwrap();
        let newer = bundle(b"newer-build", None);
        assert!(plan(Action::Update, e.game.path(), &newer, e.data.path(), false).blocked.is_none());
        let fail = |_: &Path| -> Result<()> { Err(Error::Other("simulated failure".into())) };
        let err = apply(Action::Update, true, e.game.path(), &newer, e.data.path(), false, &fail).unwrap_err();
        assert!(err.to_string().contains("rolled back"));
        assert_eq!(read(&e, ASI_NAME), b"old");
        assert!(!e.game.path().join("modforge_runtime.mf-new").exists());
        run(Action::Update, &e, &newer).unwrap();
        assert_eq!(read(&e, ASI_NAME), b"newer-build");
        assert!(plan(Action::Update, e.game.path(), &newer, e.data.path(), false).blocked.unwrap().contains("up to date"));
    }

    #[test]
    fn existing_loader_is_never_replaced_even_if_one_is_bundled() {
        let e = env(); std::fs::write(e.game.path().join(LOADER_NAME), b"script-hook-loader").unwrap();
        let b = bundle(b"asi", Some(b"our-loader"));
        let p = plan(Action::Install, e.game.path(), &b, e.data.path(), false);
        assert_eq!(p.inspection.loader, LoaderState::Other);
        assert!(!p.steps.iter().any(|s| s.contains("bundled ASI loader")));
        run(Action::Install, &e, &b).unwrap();
        assert_eq!(read(&e, LOADER_NAME), b"script-hook-loader");
    }

    #[test]
    fn missing_loader_is_added_only_when_bundled_and_rolled_back_with_the_runtime() {
        let e = env(); let b = bundle(b"asi", Some(b"our-loader"));
        let p = plan(Action::Install, e.game.path(), &b, e.data.path(), false);
        assert!(p.steps.iter().any(|s| s.contains("bundled ASI loader")));
        // failure after the second write must remove both
        let count = std::cell::Cell::new(0);
        let fail_second = |_: &Path| -> Result<()> { count.set(count.get() + 1); if count.get() == 2 { Err(Error::Other("boom".into())) } else { Ok(()) } };
        assert!(apply(Action::Install, true, e.game.path(), &b, e.data.path(), false, &fail_second).is_err());
        assert!(!e.game.path().join(ASI_NAME).exists() && !e.game.path().join(LOADER_NAME).exists());
        run(Action::Install, &e, &b).unwrap();
        assert_eq!(read(&e, LOADER_NAME), b"our-loader");
        // uninstall keeps the loader
        run(Action::Uninstall, &e, &b).unwrap();
        assert!(e.game.path().join(LOADER_NAME).exists());
    }

    #[test]
    fn conflicts_and_existing_mods_are_reported_not_touched() {
        let e = env();
        for n in ["ScriptHookV.dll", "OpenIV.asi", "winmm.dll", "cool.asi"] { std::fs::write(e.game.path().join(n), b"x").unwrap(); }
        let i = inspect(e.game.path(), &bundle(b"a", None), e.data.path());
        assert_eq!(i.other_proxies, vec!["winmm.dll"]);
        assert!(i.existing_mods.contains(&"ScriptHookV.dll".to_string()));
        assert!(i.other_asi_files.contains(&"cool.asi".to_string()));
        run(Action::Install, &e, &bundle(b"a", None)).unwrap();
        assert_eq!(read(&e, "ScriptHookV.dll"), b"x");
    }

    #[test]
    fn tampering_is_detected_and_repair_fixes_it() {
        let e = env(); let b = bundle(b"good", None); run(Action::Install, &e, &b).unwrap();
        std::fs::write(e.game.path().join(ASI_NAME), b"tampered").unwrap();
        assert!(verify(e.game.path(), &b).iter().any(|i| i.status == "mismatch"));
        run(Action::Repair, &e, &b).unwrap();
        assert_eq!(read(&e, ASI_NAME), b"good");
        assert!(plan(Action::Repair, e.game.path(), &b, e.data.path(), false).blocked.is_some());
    }

    #[test]
    fn bundle_with_bad_hash_or_wrong_version_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let m = manifest(b"asi", None);
        std::fs::write(d.path().join(ASI_NAME), b"asi").unwrap();
        std::fs::write(d.path().join("manifest.json"), serde_json::to_vec(&m).unwrap()).unwrap();
        assert!(Bundle::load(d.path(), "1.0.0").is_ok());
        assert!(Bundle::load(d.path(), "9.9.9").is_err());
        std::fs::write(d.path().join(ASI_NAME), b"changed").unwrap();
        assert!(Bundle::load(d.path(), "1.0.0").is_err());
    }

    #[test]
    fn bundled_loader_without_licence_file_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let m = manifest(b"asi", Some(b"ldr"));
        std::fs::write(d.path().join(ASI_NAME), b"asi").unwrap(); std::fs::write(d.path().join(LOADER_NAME), b"ldr").unwrap();
        std::fs::write(d.path().join("manifest.json"), serde_json::to_vec(&m).unwrap()).unwrap();
        assert!(Bundle::load(d.path(), "1.0.0").is_err());
        std::fs::write(d.path().join("LICENSE-loader.txt"), b"MIT ...").unwrap();
        assert!(Bundle::load(d.path(), "1.0.0").is_ok());
    }

    #[test]
    fn bundle_exposes_notices_and_refuses_empty_or_unsafe_licence_files() {
        let d = tempfile::tempdir().unwrap();
        let mut m = manifest(b"asi", Some(b"ldr"));
        std::fs::write(d.path().join(ASI_NAME), b"asi").unwrap(); std::fs::write(d.path().join(LOADER_NAME), b"ldr").unwrap();
        std::fs::write(d.path().join("manifest.json"), serde_json::to_vec(&m).unwrap()).unwrap();
        std::fs::write(d.path().join("LICENSE-loader.txt"), b"   \n").unwrap();
        assert!(Bundle::load(d.path(), "1.0.0").is_err(), "an empty licence file must be refused");
        std::fs::write(d.path().join("LICENSE-loader.txt"), b"MIT License ...").unwrap();
        assert_eq!(Bundle::load(d.path(), "1.0.0").unwrap().notices.as_deref(), Some("MIT License ..."));
        m.loader.as_mut().unwrap().licence_file = "../LICENSE-loader.txt".into();
        std::fs::write(d.path().join("manifest.json"), serde_json::to_vec(&m).unwrap()).unwrap();
        assert!(Bundle::load(d.path(), "1.0.0").is_err(), "a licence path that leaves the bundle must be refused");
    }

    #[test]
    fn plan_names_the_loader_version_and_licence_before_approval() {
        let e = env(); let b = bundle(b"asi", Some(b"our-loader"));
        let p = plan(Action::Install, e.game.path(), &b, e.data.path(), false);
        assert!(p.steps.iter().any(|s| s.contains("Ultimate ASI Loader") && s.contains("MIT")), "{:?}", p.steps);
    }

    /// If the real bundle has been generated (scripts/build-runtime.mjs), it must load and verify.
    #[test]
    fn generated_bundle_loads_when_present() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/resources/runtime");
        if !dir.join("manifest.json").is_file() { return; }
        let b = Bundle::load(&dir, env!("CARGO_PKG_VERSION")).expect("generated bundle must verify");
        if let Some(l) = &b.manifest.loader {
            assert_eq!(l.file.name, LOADER_NAME);
            let n = b.notices.expect("a bundled loader needs notices");
            assert!(n.contains("MIT License") && n.contains("Copyright (c) 2023 ThirteenAG"), "ThirteenAG licence missing from notices");
            for lib in ["MinHook", "SafetyHook", "Zydis", "Hooking.Patterns", "miniz", "injector"] { assert!(n.contains(lib), "notices lack {lib}"); }
        }
    }

    fn denied(_: &Path) -> std::io::Result<()> { Err(std::io::Error::from_raw_os_error(5)) }

    #[test]
    fn access_denied_is_caught_before_anything_changes_and_asks_for_administrator() {
        let e = env(); let b = bundle(b"asi", Some(b"ldr"));
        let p = plan_with(Action::Install, e.game.path(), &b, e.data.path(), false, &denied);
        assert!(p.needs_admin && p.blocked.as_deref().unwrap().contains("administrator"), "{:?}", p.blocked);
        assert!(!p.inspection.writable && p.inspection.write_denied);
        let r = apply_with(Action::Install, true, e.game.path(), &b, e.data.path(), false, &ok, &denied);
        assert!(r.is_err());
        assert!(!e.game.path().join(ASI_NAME).exists() && !e.game.path().join(LOADER_NAME).exists());
        assert!(!e.data.path().join("backups").exists(), "no backup folder should be made for a blocked action");
    }

    #[test]
    fn other_write_failures_are_blocked_with_a_plain_reason_and_do_not_ask_for_admin() {
        let e = env(); let b = bundle(b"asi", None);
        let full = |_: &Path| -> std::io::Result<()> { Err(std::io::Error::from_raw_os_error(112)) };
        let p = plan_with(Action::Install, e.game.path(), &b, e.data.path(), false, &full);
        assert!(!p.needs_admin && p.blocked.as_deref().unwrap().contains("disk space"));
    }

    #[test]
    fn windows_errors_are_explained_in_words() {
        for (code, word) in [(5, "administrator"), (32, "in use"), (33, "in use"), (112, "disk space"), (3, "not found")] {
            let s = explain_io(&std::io::Error::from_raw_os_error(code));
            assert!(s.contains(word), "{code}: {s}");
        }
        assert!(!explain_io(&std::io::Error::from_raw_os_error(5)).to_lowercase().contains("antivirus"));
    }

    #[test]
    fn leftover_temp_files_are_reported_and_cleaned_but_nothing_else_is_touched() {
        let e = env(); let b = bundle(b"asi", None);
        std::fs::write(e.game.path().join("modforge_runtime.mf-new"), b"half").unwrap();
        std::fs::write(e.game.path().join("someone-elses.mf-new"), b"keep").unwrap();
        let p = plan(Action::Install, e.game.path(), &b, e.data.path(), false);
        assert_eq!(p.inspection.stale_temp_files, vec!["modforge_runtime.mf-new"]);
        assert!(p.steps.iter().any(|s| s.contains("leftover")));
        run(Action::Install, &e, &b).unwrap();
        assert!(!e.game.path().join("modforge_runtime.mf-new").exists());
        assert!(e.game.path().join("someone-elses.mf-new").exists());
    }

    #[test]
    fn probe_leaves_nothing_behind() {
        let e = env();
        write_probe(e.game.path()).unwrap();
        let names: Vec<_> = std::fs::read_dir(e.game.path()).unwrap().map(|x| x.unwrap().file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(names, vec!["GTA5.exe"]);
    }
}
