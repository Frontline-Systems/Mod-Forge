//! Safe install/update/repair/uninstall of the runtime into a GTA V Legacy folder.
//! Rules: never while the game runs; never overwrite a file ModForge did not install without a backup and approval;
//! never replace an existing ASI loader; verify after writing; roll back on any failure.
use crate::loader_switch as ls;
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
    pub loader: crate::loader_switch::Kind,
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
    /// A runtime file is present but is not byte-identical to the bundled one, whoever put it there (even with no install record).
    #[serde(default)]
    pub runtime_outdated: bool,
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
        Some(5) => "Windows denied permission to write to this folder (error 5), even with administrator permission. Another program (or a security tool) may be protecting it.".into(),
        Some(32) | Some(33) => "A file is in use by another program (error 32/33). Close GTA V, the Rockstar launcher and any mod tools, then try again.".into(),
        Some(112) => "There is not enough free disk space (error 112).".into(),
        Some(3) | Some(2) => "A folder or file was not found (error 2/3). Check that the game folder still exists.".into(),
        Some(code) => format!("Windows reported error {code}: {e}."),
        None if e.kind() == std::io::ErrorKind::PermissionDenied => "Permission to write to this folder was denied.".into(),
        None => format!("{e}."),
    }
}

/// Shown in a plan when the game folder is protected. The elevated helper (see mf_core::elevate) handles it after the person approves.
pub const ADMIN_NOTE: &str = "The game folder is protected, so Windows will ask for your permission when you approve. Only this operation runs with administrator rights, and only for as long as it takes. If you decline, nothing is changed.";

/// What an operation returns when it needs permission it does not have. The caller (not this crate) decides whether to ask Windows for it.
pub fn permission_needed() -> Error { Error::Io { context: "The game folder is protected".into(), source: std::io::Error::from(std::io::ErrorKind::PermissionDenied) } }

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
    let loader = crate::loader_switch::classify(game_dir, bundle, data_root).0;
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
        runtime_outdated: !matches!(runtime, FileState::Missing | FileState::Current),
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
        if ins.write_denied {
            // Not a dead end: the game folder is protected, so Windows will ask for permission when the person approves.
            p.needs_admin = true;
            p.warnings.push(ADMIN_NOTE.into());
        } else {
            let why = ins.write_problem.clone().unwrap_or_else(|| "ModForge cannot write to the game folder.".into());
            block(&mut p, &format!("{why} Nothing was changed."));
            return p;
        }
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
    if matches!(action, Action::Install | Action::Update | Action::Repair) && !ins.other_proxies.is_empty() {
        p.warnings.push(format!("Other proxy DLLs are present ({}). If more than one is an ASI loader, plugins may load twice.", ins.other_proxies.join(", ")));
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
    match e { Error::Io { context, source } if !(source.raw_os_error().is_none() && source.kind() == std::io::ErrorKind::PermissionDenied) => Error::Other(format!("{context}: {}", explain_io(&source))), other => other }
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
    if pl.needs_admin { return Err(permission_needed()); }
    for n in stale_temp(game_dir) { let _ = std::fs::remove_file(game_dir.join(n)); }
    std::fs::create_dir_all(data_root).map_err(|e| io("Could not create the ModForge runtime folder", e))?;
    let bdir = data_root.join("backups").join(stamp());
    std::fs::create_dir_all(&bdir).map_err(|e| io("Could not create the backup folder", e))?;
    let asi_path = game_dir.join(ASI_NAME);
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
    let wrote_loader = false; // the loader is handled by loader_switch (apply_auto), never here

    let result: Result<()> = (|| {
        match action {
            Action::Uninstall => {
                std::fs::remove_file(&asi_path).map_err(|e| io("Could not remove the runtime file", e))?;
                if let Some(r) = &prev_record { if let Some(rb) = &r.replaced_backup { let rb = PathBuf::from(rb); if rb.is_file() { std::fs::copy(&rb, &asi_path).map_err(|e| io("Could not restore the original file", e))?; } } }
            }
            _ => {
                write_verified(&asi_path, &bundle.asi, after)?;
            }
        }
        Ok(())
    })();

    if let Err(e) = result {
        // roll back to exactly what was there before
        match &prior_bytes { Some(b) => { let _ = std::fs::write(&asi_path, b); } None => { let _ = std::fs::remove_file(&asi_path); } }
        let shown = match &e { Error::Io { context, source } => format!("{context}: {}", explain_io(source)), other => other.to_string() };
        return Err(Error::Other(format!("{shown} Everything was rolled back; your files are as they were.")));
    }

    // 2. verify and record
    let msg = match action {
        Action::Uninstall => { let _ = std::fs::remove_file(data_root.join(RECORD)); "Runtime removed. A copy is kept in the ModForge data folder.".to_string() }
        _ => {
            if hash_of(&asi_path).as_deref() != Some(&bundle.manifest.asi.sha256) {
                match &prior_bytes { Some(b) => { let _ = std::fs::write(&asi_path, b); } None => { let _ = std::fs::remove_file(&asi_path); } }
                return Err(Error::Other("The installed file did not match the bundle after writing. Rolled back.".into()));
            }
            // keep the first backup of a foreign file so uninstall can restore it
            let foreign = prev_record.as_ref().and_then(|r| r.replaced_backup.clone()).or_else(|| if pl.inspection.runtime == FileState::Foreign || pl.inspection.runtime == FileState::Modified { backed.as_ref().map(|p| p.display().to_string()) } else { None });
            let rec = Record { version: bundle.manifest.runtime_version.clone(), asi_sha256: bundle.manifest.asi.sha256.clone(), replaced_backup: foreign, loader_installed_by_us: prev_record.map(|r| r.loader_installed_by_us).unwrap_or(false) || wrote_loader };
            if let Err(e) = std::fs::write(data_root.join(RECORD), serde_json::to_vec_pretty(&rec).unwrap_or_default()) {
                // the file is in place but ModForge could not record it: put everything back so state and record never disagree
                match &prior_bytes { Some(b) => { let _ = std::fs::write(&asi_path, b); } None => { let _ = std::fs::remove_file(&asi_path); } }
                return Err(Error::Other(format!("Could not save the install record: {}. Everything was rolled back; your files are as they were.", explain_io(&e))));
            }
            format!("{} complete and verified.", match action { Action::Install => "Install", Action::Update => "Update", _ => "Repair" })
        }
    };
    Ok(Applied { message: msg, backup_dir: Some(bdir) })
}

// ---------------------------------------------------------------------------------------------------------------------------
// One "Install or update" action for both components: the ModForge Loader (dinput8.dll) and the ModForge Core Runtime (.asi).
// It looks at what is really in the game folder and does the right thing for each, as one verified unit that rolls back together.
//   loader: missing -> install; older ModForge build -> update; third-party -> *migration*, only with typed approval and a verified backup
//   runtime: missing -> install; older / foreign / modified -> replace with the bundled copy (backed up first); current -> nothing
// ---------------------------------------------------------------------------------------------------------------------------
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LoaderAction { None, Install, Update, Migrate }

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoPlan {
    /// What will happen to the runtime file, or `None` when it is already current.
    pub runtime_action: Option<Action>,
    pub loader_action: LoaderAction,
    /// A third-party dinput8.dll is present. Migrating replaces it (after a verified backup) and needs the typed word.
    pub needs_migration_approval: bool,
    pub confirm_word: String,
    /// Plain-words summary of the decision ("Install", "Update", "Already up to date").
    pub label: String,
    pub up_to_date: bool,
    pub steps: Vec<String>,
    pub warnings: Vec<String>,
    pub blocked: Option<String>,
    pub needs_admin: bool,
    pub inspection: Inspection,
}

pub fn plan_auto(game_dir: &Path, bundle: &Bundle, data_root: &Path, game_running: bool) -> AutoPlan { plan_auto_with(game_dir, bundle, data_root, game_running, &write_probe) }

pub fn plan_auto_with(game_dir: &Path, bundle: &Bundle, data_root: &Path, game_running: bool, probe: &dyn Fn(&Path) -> std::io::Result<()>) -> AutoPlan {
    use crate::loader_switch::{self as ls, Kind};
    let ins = inspect_with(game_dir, bundle, data_root, probe);
    let runtime_action = match ins.runtime { FileState::Missing => Some(Action::Install), FileState::OlderOurs => Some(Action::Update), FileState::Foreign | FileState::Modified => Some(Action::Repair), FileState::Current => None };
    let loader_action = match ins.loader { Kind::Missing => LoaderAction::Install, Kind::ModforgeOlder => LoaderAction::Update, Kind::Foreign => LoaderAction::Migrate, Kind::Modforge => LoaderAction::None };
    // a third-party loader still loads our runtime, so the runtime may be installed without migrating; the migration is offered separately
    let up_to_date = runtime_action.is_none() && matches!(loader_action, LoaderAction::None);
    let label = match (runtime_action, loader_action) {
        (None, LoaderAction::None) => "Everything is up to date",
        (None, LoaderAction::Install) => "Install ModForge Loader",
        (None, LoaderAction::Update) => "Update ModForge Loader",
        (None, LoaderAction::Migrate) => "Migrate to the ModForge Loader",
        (Some(Action::Install), LoaderAction::Install) => "Install ModForge Loader and runtime",
        (Some(_), LoaderAction::Install) => "Install ModForge Loader and update runtime",
        (Some(_), LoaderAction::Update) => "Update ModForge Loader and runtime",
        (Some(Action::Install), _) => "Install runtime",
        (Some(Action::Update), _) => "Update runtime",
        (Some(_), _) => "Replace the runtime file (backed up first)",
    }.to_string();
    let mut a = AutoPlan { runtime_action, loader_action, needs_migration_approval: loader_action == LoaderAction::Migrate, confirm_word: ls::CONFIRM_WORD.into(), label, up_to_date, steps: vec![], warnings: vec![], blocked: None, needs_admin: false, inspection: ins.clone() };
    if bundle.modforge_loader.is_none() { a.blocked = Some("This build of ModForge does not include the ModForge Loader.".into()); return a; }
    if up_to_date { return a; }
    // safety checks shared by everything below
    if game_running { a.blocked = Some("Close GTA V first. Nothing is installed, replaced or removed while the game runs.".into()); return a; }
    match ins.edition.as_deref() { Some("legacy") => {}, Some(_) => { a.blocked = Some("Only GTA V Legacy is supported at present.".into()); return a; } None => { a.blocked = Some("This folder does not contain GTA5.exe.".into()); return a; } }
    if let Err(e) = probe(game_dir) {
        if is_access_denied(&e) { a.needs_admin = true; a.warnings.push(ADMIN_NOTE.into()); }
        else { a.blocked = Some(format!("{} Nothing was changed.", explain_io(&e))); return a; }
    }
    if loader_action != LoaderAction::None {
        let lp = ls::plan_with(game_dir, bundle, data_root, game_running, probe);
        if let Some(b) = lp.blocked { a.blocked = Some(b); return a; }
        a.steps.extend(lp.steps.into_iter().filter(|s| !s.starts_with("Verify the new file")));
        a.warnings.extend(lp.warnings);
    }
    if let Some(act) = runtime_action {
        let rp = plan_with(act, game_dir, bundle, data_root, game_running, probe);
        if let Some(b) = rp.blocked { a.blocked = Some(b); return a; }
        a.steps.extend(rp.steps); a.warnings.extend(rp.warnings);
    }
    a.steps.push("Verify every written file by its hash; roll everything back together if any step fails".into());
    a.warnings.push("Your settings, other mods and earlier backups are not touched.".into());
    a.warnings.dedup();
    a
}

/// Apply the automatic action as one unit: if a later step fails, the earlier ones are put back.
/// A third-party loader is migrated only when `typed` equals the confirm word; otherwise it is left exactly as it is and only the runtime is handled.
pub fn apply_auto(approved: bool, typed: &str, game_dir: &Path, bundle: &Bundle, data_root: &Path, game_running: bool, after: AfterWrite) -> Result<Applied> {
    apply_auto_with(approved, typed, game_dir, bundle, data_root, game_running, after, &write_probe)
}

#[allow(clippy::too_many_arguments)]
pub fn apply_auto_with(approved: bool, typed: &str, game_dir: &Path, bundle: &Bundle, data_root: &Path, game_running: bool, after: AfterWrite, probe: &dyn Fn(&Path) -> std::io::Result<()>) -> Result<Applied> {
    use crate::loader_switch as ls;
    if !approved { return Err(Error::Blocked("This needs your approval first.".into())); }
    let pl = plan_auto_with(game_dir, bundle, data_root, game_running, probe);
    if let Some(b) = pl.blocked.clone() { return Err(Error::Blocked(b)); }
    if pl.needs_admin && !pl.up_to_date { return Err(permission_needed()); }
    if pl.up_to_date { return Ok(Applied { message: "Everything is already up to date and verified.".into(), backup_dir: None }); }
    let migrate_approved = pl.loader_action != LoaderAction::Migrate || typed == ls::CONFIRM_WORD;
    let do_loader = pl.loader_action != LoaderAction::None && migrate_approved;
    let loader_path = game_dir.join(LOADER_NAME);
    let prior_loader = std::fs::read(&loader_path).ok();
    let switch_record = data_root.join("loader-switch.json");
    let prior_switch_record = std::fs::read(&switch_record).ok();
    let restore_loader = || {
        match &prior_loader { Some(b) => { let _ = std::fs::write(&loader_path, b); } None => { let _ = std::fs::remove_file(&loader_path); } }
        match &prior_switch_record { Some(b) => { let _ = std::fs::write(&switch_record, b); } None => { let _ = std::fs::remove_file(&switch_record); } }
    };
    let mut parts: Vec<String> = vec![];
    if do_loader { parts.push(ls::apply(true, typed, game_dir, bundle, data_root, game_running, after).map_err(explain_error)?); }
    let mut backup_dir = None;
    if let Some(act) = pl.runtime_action {
        match apply_with(act, true, game_dir, bundle, data_root, game_running, after, probe) {
            Ok(done) => { parts.push(done.message); backup_dir = done.backup_dir; }
            Err(e) => { if do_loader { restore_loader(); } return Err(match e { Error::Other(m) if do_loader => Error::Other(format!("{m} The loader change was put back as well.")), o => o }); }
        }
    }
    if pl.loader_action == LoaderAction::Migrate && !migrate_approved { parts.push(format!("The existing {LOADER_NAME} was left untouched (it is not ModForge's). Type {} to migrate to the ModForge Loader.", ls::CONFIRM_WORD)); }
    Ok(Applied { message: parts.join(" "), backup_dir })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyItem { pub name: String, pub status: String, pub detail: String }

pub fn verify(game_dir: &Path, bundle: &Bundle, data_root: &Path) -> Vec<VerifyItem> {
    let item = |name: &str, status: &str, detail: &str| VerifyItem { name: name.into(), status: status.into(), detail: detail.into() };
    let mut v = vec![];
    // Both files are judged by the same rules as installation and updates: verified hash first, then the install record.
    let ins = inspect(game_dir, bundle, data_root);
    v.push(match ins.runtime {
        FileState::Missing => item(ASI_NAME, "missing", "Not found in the game folder."),
        FileState::Current => item(ASI_NAME, "ok", "Matches the bundled copy."),
        FileState::OlderOurs => item(ASI_NAME, "older", "An older runtime that ModForge installed. Use Install or update."),
        FileState::Modified => item(ASI_NAME, "mismatch", "Differs from what ModForge installed (changed since). Repair restores the bundled copy."),
        FileState::Foreign => item(ASI_NAME, "mismatch", "Not a file ModForge installed."),
    });
    let id = ls::identify(game_dir, bundle, data_root);
    let name = format!("{LOADER_NAME} (loader)");
    v.push(match id.kind {
        ls::Kind::Missing => item(&name, "missing", "No ASI loader found. Use Install or update."),
        ls::Kind::Modforge => item(&name, "ok", id.sentence()),
        ls::Kind::ModforgeOlder => item(&name, "older", id.sentence()),
        ls::Kind::Foreign => item(&name, "other", id.sentence()),
    });
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bundle::{BundleManifest, Compat, FileEntry, SCHEMA};

    /// A stand-in ModForge Loader: every real build carries these strings, which is how older builds are recognised.
    fn loader_bytes(tag: &str) -> Vec<u8> { format!("MZ--ModForge Loader--modforge_runtime.asi--DirectInput8Create--{tag}").into_bytes() }
    fn manifest_with(asi: &[u8], tag: &str) -> BundleManifest {
        let l = loader_bytes(tag);
        BundleManifest {
            schema: SCHEMA, runtime_version: "1.0.0".into(), protocol: crate::protocol::PROTOCOL_VERSION,
            asi: FileEntry { name: ASI_NAME.into(), sha256: sha256_hex(asi), size: asi.len() as u64 },
            loader: None,
            compat: Compat { game: "gta5".into(), editions: vec!["legacy".into()], known_builds: vec![], native_access: false, requires_loader: true },
            modforge_loader: Some(crate::bundle::OwnLoaderEntry { file: FileEntry { name: "modforge-loader.dll".into(), sha256: sha256_hex(&l), size: l.len() as u64 }, version: tag.into() }), commit: None,
        }
    }
    fn bundle_tag(asi: &[u8], tag: &str) -> Bundle { Bundle { manifest: manifest_with(asi, tag), asi: asi.to_vec(), loader: None, modforge_loader: Some(loader_bytes(tag)), notices: None } }
    /// `_l` is unused: Ultimate ASI Loader is no longer bundled. Kept so the older tests read the same.
    fn bundle(asi: &[u8], _l: Option<&[u8]>) -> Bundle { bundle_tag(asi, "v1") }
    struct Env { game: tempfile::TempDir, data: tempfile::TempDir }
    fn env() -> Env { let e = Env { game: tempfile::tempdir().unwrap(), data: tempfile::tempdir().unwrap() }; std::fs::write(e.game.path().join("GTA5.exe"), b"MZ").unwrap(); e }
    fn ok(_: &Path) -> Result<()> { Ok(()) }
    fn run(a: Action, e: &Env, b: &Bundle) -> Result<Applied> { apply(a, true, e.game.path(), b, e.data.path(), false, &ok) }
    fn read(e: &Env, n: &str) -> Vec<u8> { std::fs::read(e.game.path().join(n)).unwrap() }

    #[test]
    fn fresh_install_verifies_and_uninstall_removes() {
        let e = env(); let b = bundle(b"v1-asi", None);
        let p = plan(Action::Install, e.game.path(), &b, e.data.path(), false);
        assert!(p.blocked.is_none());
        run(Action::Install, &e, &b).unwrap();
        assert_eq!(read(&e, ASI_NAME), b"v1-asi");
        assert!(verify(e.game.path(), &b, e.data.path()).iter().any(|i| i.name == ASI_NAME && i.status == "ok"));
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
    fn a_third_party_loader_is_never_replaced_by_runtime_actions_or_by_auto_without_the_typed_word() {
        let e = env(); std::fs::write(e.game.path().join(LOADER_NAME), b"script-hook-loader").unwrap();
        let b = bundle(b"asi", None);
        let p = plan(Action::Install, e.game.path(), &b, e.data.path(), false);
        assert_eq!(p.inspection.loader, crate::loader_switch::Kind::Foreign);
        run(Action::Install, &e, &b).unwrap();
        assert_eq!(read(&e, LOADER_NAME), b"script-hook-loader");
        // auto: runtime handled, loader offered but untouched
        let e2 = env(); std::fs::write(e2.game.path().join(LOADER_NAME), b"script-hook-loader").unwrap();
        let pa = plan_auto(e2.game.path(), &b, e2.data.path(), false);
        assert!(pa.needs_migration_approval && pa.loader_action == LoaderAction::Migrate && pa.confirm_word == "REPLACE");
        let done = apply_auto(true, "", e2.game.path(), &b, e2.data.path(), false, &ok).unwrap();
        assert!(done.message.contains("left untouched"), "{}", done.message);
        assert_eq!(read(&e2, LOADER_NAME), b"script-hook-loader");
        assert_eq!(read(&e2, ASI_NAME), b"asi");
        // typed word migrates, with a verified backup of the original
        apply_auto(true, "REPLACE", e2.game.path(), &b, e2.data.path(), false, &ok).unwrap();
        assert_eq!(read(&e2, LOADER_NAME), loader_bytes("v1"));
        let backups: Vec<_> = std::fs::read_dir(e2.data.path().join("loader-backups")).unwrap().flatten().collect();
        assert_eq!(backups.len(), 1);
        assert_eq!(std::fs::read(backups[0].path().join(LOADER_NAME)).unwrap(), b"script-hook-loader");
    }

    #[test]
    fn auto_installs_the_loader_and_runtime_together_and_rolls_both_back_on_failure() {
        let e = env(); let b = bundle(b"asi", None);
        let p = plan_auto(e.game.path(), &b, e.data.path(), false);
        assert_eq!((p.runtime_action, p.loader_action, p.label.as_str()), (Some(Action::Install), LoaderAction::Install, "Install ModForge Loader and runtime"));
        // failure after the runtime write (the loader was already written) removes both
        let fail_on_runtime = |dest: &Path| -> Result<()> { if dest.file_name().map(|n| n == "modforge_runtime.mf-new" || n == ASI_NAME).unwrap_or(false) { Err(Error::Other("boom".into())) } else { Ok(()) } };
        assert!(apply_auto(true, "", e.game.path(), &b, e.data.path(), false, &fail_on_runtime).is_err());
        assert!(!e.game.path().join(ASI_NAME).exists() && !e.game.path().join(LOADER_NAME).exists());
        auto(&e, &b).unwrap();
        assert_eq!(read(&e, LOADER_NAME), loader_bytes("v1"));
        // uninstalling the runtime keeps the loader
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
        assert!(verify(e.game.path(), &b, e.data.path()).iter().any(|i| i.status == "mismatch"));
        run(Action::Repair, &e, &b).unwrap();
        assert_eq!(read(&e, ASI_NAME), b"good");
        assert!(plan(Action::Repair, e.game.path(), &b, e.data.path(), false).blocked.is_some());
    }

    fn write_bundle(d: &Path, asi: &[u8], tag: &str) { std::fs::write(d.join(ASI_NAME), asi).unwrap(); std::fs::write(d.join("modforge-loader.dll"), loader_bytes(tag)).unwrap(); std::fs::write(d.join("manifest.json"), serde_json::to_vec(&manifest_with(asi, tag)).unwrap()).unwrap(); }

    #[test]
    fn bundle_with_bad_hash_or_wrong_version_is_refused() {
        let d = tempfile::tempdir().unwrap();
        write_bundle(d.path(), b"asi", "v1");
        assert!(Bundle::load(d.path(), "1.0.0").is_ok());
        assert!(Bundle::load(d.path(), "9.9.9").is_err());
        std::fs::write(d.path().join(ASI_NAME), b"changed").unwrap();
        assert!(Bundle::load(d.path(), "1.0.0").is_err());
        write_bundle(d.path(), b"asi", "v1");
        std::fs::write(d.path().join("modforge-loader.dll"), b"tampered").unwrap();
        assert!(Bundle::load(d.path(), "1.0.0").is_err(), "a tampered loader is refused too");
    }

    #[test]
    fn a_bundle_without_the_modforge_loader_is_refused_and_no_third_party_loader_is_ever_loaded() {
        let d = tempfile::tempdir().unwrap();
        let mut m = manifest_with(b"asi", "v1");
        m.modforge_loader = None;
        std::fs::write(d.path().join(ASI_NAME), b"asi").unwrap();
        std::fs::write(d.path().join("manifest.json"), serde_json::to_vec(&m).unwrap()).unwrap();
        assert!(Bundle::load(d.path(), "1.0.0").is_err());
        // an old manifest that still lists Ultimate ASI Loader parses, but that entry is ignored
        write_bundle(d.path(), b"asi", "v1");
        let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(d.path().join("manifest.json")).unwrap()).unwrap();
        v["loader"] = serde_json::json!({ "name": "dinput8.dll", "sha256": "00", "size": 1, "version": "9", "licence": "MIT", "licenceFile": "x" });
        std::fs::write(d.path().join("manifest.json"), serde_json::to_vec(&v).unwrap()).unwrap();
        let b = Bundle::load(d.path(), "1.0.0").unwrap();
        assert!(b.loader.is_none() && b.notices.is_none());
    }

    /// If the real bundle has been generated (scripts/build-runtime.mjs), it must load and verify, and must contain our loader only.
    #[test]
    fn generated_bundle_loads_when_present() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/resources/runtime");
        if !dir.join("manifest.json").is_file() { return; }
        let b = Bundle::load(&dir, env!("CARGO_PKG_VERSION")).expect("generated bundle must verify");
        let own = b.modforge_loader.as_ref().expect("the ModForge Loader must be bundled");
        assert!(crate::loader_switch::looks_like_modforge_loader(own), "the bundled loader must carry the strings older builds are recognised by");
        assert!(b.manifest.loader.is_none() && b.loader.is_none(), "Ultimate ASI Loader must not be bundled");
        for f in ["dinput8.dll", "LICENSE-loader.txt", "THIRD_PARTY_NOTICES.txt"] { assert!(!dir.join(f).exists(), "{f} must not ship in the bundle"); }
    }

    fn denied(_: &Path) -> std::io::Result<()> { Err(std::io::Error::from_raw_os_error(5)) }

    #[test]
    fn a_protected_folder_is_not_a_dead_end_but_nothing_changes_until_permission_is_given() {
        let e = env(); let b = bundle(b"asi", Some(b"ldr"));
        // plans say Windows will ask; they are not blocked
        let p = plan_with(Action::Install, e.game.path(), &b, e.data.path(), false, &denied);
        assert!(p.needs_admin && p.blocked.is_none() && p.warnings.iter().any(|w| w.contains("Windows will ask")), "{:?}", p);
        assert!(!p.inspection.writable && p.inspection.write_denied);
        let ap = plan_auto_with(e.game.path(), &b, e.data.path(), false, &denied);
        assert!(ap.needs_admin && ap.blocked.is_none() && !ap.steps.is_empty());
        // applying without permission returns the marker error the caller turns into an elevated retry, and changes nothing
        let r = apply_with(Action::Install, true, e.game.path(), &b, e.data.path(), false, &ok, &denied);
        assert!(mf_core::elevate::is_permission_denied(&r.unwrap_err()));
        let r = apply_auto_with(true, "", e.game.path(), &b, e.data.path(), false, &ok, &denied);
        assert!(mf_core::elevate::is_permission_denied(&r.unwrap_err()));
        assert!(!e.game.path().join(ASI_NAME).exists() && !e.game.path().join(LOADER_NAME).exists());
        assert!(!e.data.path().join("backups").exists(), "no backup folder should be made when permission is missing");
        // the same plan, once writable (what the elevated helper sees), proceeds normally and needs no admin
        assert!(!plan_auto(e.game.path(), &b, e.data.path(), false).needs_admin);
        auto(&e, &b).unwrap();
        assert!(e.game.path().join(ASI_NAME).exists());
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

    // ---- the single "Install or update runtime" action ---------------------------------------------------------------------
    fn auto(e: &Env, b: &Bundle) -> Result<Applied> { apply_auto(true, "", e.game.path(), b, e.data.path(), false, &ok) }

    #[test]
    fn auto_installs_when_missing_and_is_idempotent() {
        let (e, b) = (env(), bundle(b"RT1", None));
        let p = plan_auto(e.game.path(), &b, e.data.path(), false);
        assert_eq!((p.runtime_action, p.label.as_str(), p.up_to_date), (Some(Action::Install), "Install ModForge Loader and runtime", false));
        assert!(auto(&e, &b).unwrap().message.contains("complete"));
        assert_eq!(read(&e, ASI_NAME), b"RT1");
        let again = plan_auto(e.game.path(), &b, e.data.path(), false);
        assert!(again.up_to_date && again.label == "Everything is up to date");
        assert!(auto(&e, &b).unwrap().message.contains("already up to date"));
    }

    #[test]
    fn auto_detects_an_outdated_runtime_even_with_no_install_record() {
        // e.g. the record was lost, or the file was copied by hand: it must still be reported outdated and replaced (backed up first)
        let (e, b) = (env(), bundle(b"RT2", None));
        std::fs::write(e.game.path().join(ASI_NAME), b"RT1-old").unwrap();
        let ins = inspect(e.game.path(), &b, e.data.path());
        assert!(ins.runtime_outdated);
        let p = plan_auto(e.game.path(), &b, e.data.path(), false);
        assert_eq!(p.runtime_action, Some(Action::Repair));
        let r = auto(&e, &b).unwrap();
        assert_eq!(read(&e, ASI_NAME), b"RT2");
        assert_eq!(std::fs::read(r.backup_dir.unwrap().join(ASI_NAME)).unwrap(), b"RT1-old", "the replaced file is backed up");
    }

    #[test]
    fn auto_updates_an_older_modforge_runtime_and_keeps_everything_else() {
        let e = env();
        auto(&e, &bundle(b"RT1", None)).unwrap();
        // the person's other files and earlier backups
        std::fs::write(e.game.path().join("ScriptHookV.dll"), b"shv").unwrap();
        std::fs::create_dir_all(e.game.path().join("mods")).unwrap();
        std::fs::write(e.game.path().join("mods/keep.rpf"), b"rpf").unwrap();
        std::fs::write(e.game.path().join("GTA5.exe"), b"MZ").unwrap();
        std::fs::write(e.data.path().join("settings.json"), b"{\"x\":1}").unwrap();
        std::fs::create_dir_all(e.data.path().join("live")).unwrap();
        std::fs::write(e.data.path().join("live/prefs.json"), b"{\"layout\":\"C\"}").unwrap();
        let old_backups: Vec<_> = std::fs::read_dir(e.data.path().join("backups")).unwrap().flatten().map(|d| d.path()).collect();
        let b2 = bundle(b"RT2", None);
        let p = plan_auto(e.game.path(), &b2, e.data.path(), false);
        assert_eq!((p.runtime_action, p.label.as_str()), (Some(Action::Update), "Update runtime"));
        auto(&e, &b2).unwrap();
        assert_eq!(read(&e, ASI_NAME), b"RT2");
        for (f, c) in [("ScriptHookV.dll", &b"shv"[..]), ("mods/keep.rpf", &b"rpf"[..])] { assert_eq!(read(&e, f), c, "{f} untouched"); }
        assert_eq!(std::fs::read(e.data.path().join("settings.json")).unwrap(), b"{\"x\":1}");
        assert_eq!(std::fs::read(e.data.path().join("live/prefs.json")).unwrap(), b"{\"layout\":\"C\"}");
        for b in old_backups { assert!(b.exists(), "earlier backup {b:?} kept"); }
        assert_eq!(inspect(e.game.path(), &b2, e.data.path()).installed_version.as_deref(), Some("1.0.0"));
    }

    #[test]
    fn auto_rolls_back_when_a_step_fails() {
        let e = env();
        auto(&e, &bundle(b"RT1", None)).unwrap();
        let b2 = bundle(b"RT2", None);
        let fail = |_: &Path| -> Result<()> { Err(Error::Other("disk full (simulated)".into())) };
        let err = apply_auto(true, "", e.game.path(), &b2, e.data.path(), false, &fail).unwrap_err().to_string();
        assert!(err.contains("rolled back"), "{err}");
        assert_eq!(read(&e, ASI_NAME), b"RT1", "the previous runtime is back");
        assert!(!e.game.path().join(ASI_NAME).with_extension("mf-new").exists(), "no leftover temp file");
        assert_eq!(read_record(e.data.path()).unwrap().version, "1.0.0");
    }

    #[test]
    fn auto_refuses_while_the_game_runs() {
        let (e, b) = (env(), bundle(b"RT1", None));
        let err = apply_auto(true, "", e.game.path(), &b, e.data.path(), true, &ok).unwrap_err().to_string();
        assert!(err.contains("Close GTA V"), "{err}");
        assert!(!e.game.path().join(ASI_NAME).exists());
    }

    #[test]
    fn auto_updates_an_older_modforge_loader_together_with_the_runtime_and_rolls_both_back() {
        use crate::loader_switch as ls;
        let e = env();
        // an earlier ModForge build installed its loader and runtime
        let old_b = bundle_tag(b"RT1", "old");
        auto(&e, &old_b).unwrap();
        let new_b = bundle_tag(b"RT2", "new");
        // recognised as ours (by its strings, and by ModForge's record), not as somebody else's file
        assert_eq!(ls::classify(e.game.path(), &new_b, e.data.path()).0, ls::Kind::ModforgeOlder);
        let p = plan_auto(e.game.path(), &new_b, e.data.path(), false);
        assert!(p.loader_action == LoaderAction::Update && p.runtime_action == Some(Action::Update) && p.blocked.is_none() && !p.needs_migration_approval, "{p:?}");
        // a failure while writing the runtime puts the loader back too
        let fail_on_runtime = |dest: &Path| -> Result<()> { if dest.file_name().map(|n| n == ASI_NAME).unwrap_or(false) { Err(Error::Other("simulated".into())) } else { Ok(()) } };
        let err = apply_auto(true, "", e.game.path(), &new_b, e.data.path(), false, &fail_on_runtime).unwrap_err().to_string();
        assert!(err.contains("rolled back"), "{err}");
        assert_eq!(read(&e, LOADER_NAME), loader_bytes("old"));
        assert_eq!(read(&e, ASI_NAME), b"RT1");
        // and the real run updates both and verifies
        auto(&e, &new_b).unwrap();
        assert_eq!(read(&e, LOADER_NAME), loader_bytes("new"));
        assert_eq!(read(&e, ASI_NAME), b"RT2");
        assert!(plan_auto(e.game.path(), &new_b, e.data.path(), false).up_to_date);
    }

    #[test]
    fn only_the_loader_outdated_updates_just_the_loader() {
        let e = env();
        auto(&e, &bundle_tag(b"RT1", "old")).unwrap();
        let mut nb = bundle_tag(b"RT1", "new"); nb.manifest.asi = manifest_with(b"RT1", "new").asi;
        let p = plan_auto(e.game.path(), &nb, e.data.path(), false);
        assert_eq!((p.runtime_action, p.loader_action), (None, LoaderAction::Update));
        auto(&e, &nb).unwrap();
        assert_eq!(read(&e, LOADER_NAME), loader_bytes("new"));
    }

    #[test]
    fn record_failure_rolls_back() {
        let (e, b) = (env(), bundle(b"RT1", None));
        // a directory where the record file must go makes saving the record fail
        std::fs::create_dir_all(e.data.path().join(RECORD)).unwrap();
        let err = auto(&e, &b).unwrap_err().to_string();
        assert!(err.contains("rolled back"), "{err}");
        assert!(!e.game.path().join(ASI_NAME).exists());
    }

    // ---- one identification of dinput8.dll, used by install, verify, update and recovery ---------------------------------
    #[test]
    fn every_part_agrees_on_what_dinput8_is() {
        let b = bundle_tag(b"RT", "v2");
        let item = |e: &Env| verify(e.game.path(), &b, e.data.path()).into_iter().find(|i| i.name.contains("dinput8")).unwrap();
        // missing
        let e = env();
        assert_eq!(item(&e).status, "missing");
        assert_eq!(ls::identify(e.game.path(), &b, e.data.path()).reason, ls::Reason::Absent);
        // an older ModForge Loader, found only by its embedded markers (no record)
        std::fs::write(e.game.path().join("dinput8.dll"), loader_bytes("old-build")).unwrap();
        let id = ls::identify(e.game.path(), &b, e.data.path());
        assert_eq!((id.kind, id.reason), (ls::Kind::ModforgeOlder, ls::Reason::EmbeddedMarkers));
        assert_eq!(item(&e).status, "older", "verification must not call our own older loader foreign");
        assert_eq!(inspect(e.game.path(), &b, e.data.path()).loader, ls::Kind::ModforgeOlder);
        assert!(ls::status(e.game.path(), &b, e.data.path()).own_outdated);
        assert!(!plan_auto(e.game.path(), &b, e.data.path(), false).needs_migration_approval, "an older ModForge loader is updated, never migrated");
        // updating makes every view say current
        auto(&e, &b).unwrap();
        assert_eq!(item(&e).status, "ok");
        assert_eq!(ls::identify(e.game.path(), &b, e.data.path()).reason, ls::Reason::BundledHash);
        // the file ModForge wrote earlier is recognised by the install record even after the bundle moves on
        let b3 = bundle_tag(b"RT", "v3");
        let id = ls::identify(e.game.path(), &b3, e.data.path());
        assert_eq!(id.kind, ls::Kind::ModforgeOlder);
        assert_eq!(item_with(&e, &b3).status, "older");
        // a genuinely unknown file is foreign in every view and is not touched by verify
        let e2 = env();
        std::fs::write(e2.game.path().join("dinput8.dll"), b"MZ some other proxy").unwrap();
        assert_eq!(item(&e2).status, "other");
        assert_eq!(ls::identify(e2.game.path(), &b, e2.data.path()).kind, ls::Kind::Foreign);
        assert!(plan_auto(e2.game.path(), &b, e2.data.path(), false).needs_migration_approval);
        // a file that merely starts with MZ and lacks the markers is not ours
        std::fs::write(e2.game.path().join("dinput8.dll"), b"MZ ModForge Loader only").unwrap();
        assert_eq!(ls::identify(e2.game.path(), &b, e2.data.path()).kind, ls::Kind::Foreign);
    }
    fn item_with(e: &Env, b: &Bundle) -> VerifyItem { verify(e.game.path(), b, e.data.path()).into_iter().find(|i| i.name.contains("dinput8")).unwrap() }
}
