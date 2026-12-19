//! Mod library and install tracking.
//!
//! A mod is a folder (or a single file) whose contents are laid out relative to
//! the game's mods folder. Importing copies it into ModForge's own library with
//! a checksum manifest. Installing copies library files into `<game>\mods`,
//! recording every file written. Uninstalling removes only recorded files that
//! still match their recorded checksum, and puts replaced originals back from a
//! verified safety backup.
use crate::capabilities::{self, MOD_INSTALL};
use crate::journal::{self, RevertReport};
use crate::{space, Progress};
use mf_backup::util::{copy_hashed, hash_file, safe_join};
use mf_backup::{execute as backup_execute, plan_backup, Kind};
use mf_core::{ids, safety, time, Error, IoContext, Result};
use mf_db::{Db, ModRecord, NewManaged};
use mf_games::adapter_for;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub const OWNER_KIND: &str = "mod";
const MAX_FILES: usize = 20_000;
const META_FILE: &str = "modforge.json";
const MANIFEST: &str = "mod.json";
const FILES_DIR: &str = "files";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibFile {
    pub rel: String,
    pub size: u64,
    pub blake3: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibManifest {
    pub version: u32,
    pub id: String,
    pub name: String,
    pub mod_version: Option<String>,
    pub game_id: String,
    pub files: Vec<LibFile>,
}

#[derive(Deserialize)]
struct Meta {
    name: Option<String>,
    version: Option<String>,
}

pub fn read_manifest(dir: &Path) -> Result<LibManifest> {
    let bytes = std::fs::read(dir.join(MANIFEST)).ctx(|| "The mod's library copy is missing its manifest".into())?;
    serde_json::from_slice(&bytes).map_err(|e| Error::Invalid(format!("The mod's library manifest is damaged: {e}")))
}

pub fn lib_dir(rec: &ModRecord) -> PathBuf {
    PathBuf::from(&rec.library_path)
}

/// Re-read every library file and compare it with the manifest.
pub fn verify_library(rec: &ModRecord) -> Result<LibManifest> {
    let dir = lib_dir(rec);
    let m = read_manifest(&dir)?;
    for f in &m.files {
        let p = safe_join(&dir.join(FILES_DIR), &f.rel)?;
        match hash_file(&p) {
            Ok((h, _)) if h == f.blake3 => {}
            _ => return Err(Error::Verification(format!("The library copy of {} is missing or damaged. Re-import the mod.", f.rel))),
        }
    }
    Ok(m)
}

// ---------------------------------------------------------------- import

type Gathered = (Vec<(PathBuf, String)>, Option<Meta>, String);

fn gather(source: &Path) -> Result<Gathered> {
    let default_name = source.file_stem().or_else(|| source.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if source.is_file() {
        let name = source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        return Ok((vec![(source.to_path_buf(), name)], None, default_name));
    }
    let mut files = Vec::new();
    let mut meta = None;
    for e in WalkDir::new(source).follow_links(false).sort_by_file_name() {
        let e = e.map_err(|e| Error::Other(format!("Could not read the mod folder: {e}")))?;
        if !e.file_type().is_file() {
            continue; // folders are implied; links are never followed
        }
        let rel: Vec<String> = e.path().strip_prefix(source).map(|r| r.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        if rel.len() == 1 && rel[0].eq_ignore_ascii_case(META_FILE) {
            meta = std::fs::read(e.path()).ok().and_then(|b| serde_json::from_slice::<Meta>(&b).ok());
            continue;
        }
        files.push((e.path().to_path_buf(), rel.join("/")));
        if files.len() > MAX_FILES {
            return Err(Error::Blocked(format!("That mod has more than {MAX_FILES} files")));
        }
    }
    Ok((files, meta, default_name))
}

pub fn import(db: &Db, source: &Path, game_id: &str, lib_root: &Path, progress: &mut dyn FnMut(&Progress)) -> Result<ModRecord> {
    capabilities::require_write(game_id, MOD_INSTALL)?;
    safety::require_clean_absolute(source, "The mod")?;
    if !source.exists() {
        return Err(Error::NotFound("That file or folder does not exist".into()));
    }
    let source = safety::canonical(source)?;
    let (files, meta, default_name) = gather(&source)?;
    if files.is_empty() {
        return Err(Error::Blocked("That mod contains no files".into()));
    }
    let name = meta.as_ref().and_then(|m| m.name.clone()).unwrap_or(default_name).trim().to_string();
    if name.is_empty() || name.chars().count() > 80 || name.chars().any(|c| c.is_control()) {
        return Err(Error::Invalid("The mod needs a name of 1 to 80 characters".into()));
    }
    let version = meta.and_then(|m| m.version).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    if db.list_mods()?.iter().any(|m| m.game_id == game_id && m.name.eq_ignore_ascii_case(&name) && m.version == version) {
        return Err(Error::Invalid(format!("\"{name}\" is already in your library")));
    }

    let id = ids::new_id();
    let dir = lib_root.join(&id);
    let result = (|| -> Result<(Vec<LibFile>, u64)> {
        let files_dir = dir.join(FILES_DIR);
        std::fs::create_dir_all(&files_dir).ctx(|| "Could not create the library folder".into())?;
        let total: u64 = files.iter().map(|(p, _)| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)).sum();
        let mut p = Progress { phase: "copy", done_files: 0, total_files: files.len() as u64, done_bytes: 0, total_bytes: total };
        progress(&p);
        let mut out = Vec::new();
        for (src, rel) in &files {
            let dest = safe_join(&files_dir, rel)?;
            let (hash, size, _) = copy_hashed(src, &dest)?;
            out.push(LibFile { rel: rel.clone(), size, blake3: hash });
            p.done_files += 1;
            p.done_bytes += size;
            progress(&p);
        }
        let bytes = out.iter().map(|f| f.size).sum();
        let manifest = LibManifest { version: 1, id: id.clone(), name: name.clone(), mod_version: version.clone(), game_id: game_id.to_string(), files: out.clone() };
        std::fs::write(dir.join(MANIFEST), serde_json::to_vec_pretty(&manifest).map_err(|e| Error::Other(e.to_string()))?)
            .ctx(|| "Could not write the mod manifest".into())?;
        Ok((out, bytes))
    })();
    let (out, bytes) = match result {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir); // ModForge's own incomplete library copy
            return Err(e);
        }
    };
    let rec = ModRecord {
        id: id.clone(), name: name.clone(), version, game_id: game_id.to_string(),
        library_path: dir.to_string_lossy().into_owned(), file_count: out.len() as i64, total_bytes: bytes as i64,
        imported_at: time::now_iso(), installed: false, install_root: None, installed_at: None,
    };
    if let Err(e) = verify_library(&rec) {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(e);
    }
    db.insert_mod(&rec)?;
    let op = journal::begin(db, "mod_import", game_id, &format!("Import {name} into the library"))?;
    db.finish_operation(&op, "succeeded", out.len() as i64, "not needed")?;
    Ok(rec)
}

// --------------------------------------------------------------- install

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum InstallAction {
    Create,
    Replace,
    Same,
    Blocked,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallItem {
    pub rel: String,
    pub dest: String,
    pub size: u64,
    pub action: InstallAction,
    pub reason: Option<String>,
    #[serde(skip)]
    pub blake3: String,
}

#[derive(Debug, Clone)]
pub struct InstallPlan {
    pub id: String,
    pub mod_id: String,
    pub mod_name: String,
    pub game_id: String,
    pub mods_dir: PathBuf,
    pub items: Vec<InstallItem>,
    pub free_space: Option<u64>,
    pub warnings: Vec<String>,
    pub blocked_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallView {
    pub id: String,
    pub mod_name: String,
    pub mods_dir: String,
    pub create: u64,
    pub replace: u64,
    pub same: u64,
    pub blocked: u64,
    pub bytes: u64,
    pub free_space: Option<u64>,
    pub items: Vec<InstallItem>,
    pub more: u64,
    pub warnings: Vec<String>,
    pub blocked_reason: Option<String>,
}

impl InstallPlan {
    fn n(&self, a: InstallAction) -> u64 {
        self.items.iter().filter(|i| i.action == a).count() as u64
    }
    pub fn view(&self) -> InstallView {
        let mut shown: Vec<InstallItem> = self.items.iter().filter(|i| i.action != InstallAction::Same).take(300).cloned().collect();
        shown.sort_by_key(|i| match i.action { InstallAction::Blocked => 0, InstallAction::Replace => 1, _ => 2 });
        let total = self.items.iter().filter(|i| i.action != InstallAction::Same).count() as u64;
        InstallView {
            id: self.id.clone(), mod_name: self.mod_name.clone(), mods_dir: self.mods_dir.to_string_lossy().into_owned(),
            create: self.n(InstallAction::Create), replace: self.n(InstallAction::Replace), same: self.n(InstallAction::Same), blocked: self.n(InstallAction::Blocked),
            bytes: self.items.iter().filter(|i| matches!(i.action, InstallAction::Create | InstallAction::Replace)).map(|i| i.size).sum(),
            free_space: self.free_space, more: total.saturating_sub(shown.len() as u64), items: shown,
            warnings: self.warnings.clone(), blocked_reason: self.blocked_reason.clone(),
        }
    }
}

pub fn plan_install(db: &Db, mod_id: &str, game_id: &str, game_dir: &Path) -> Result<InstallPlan> {
    let rec = db.get_mod(mod_id)?;
    capabilities::require_write(game_id, MOD_INSTALL)?;
    if rec.game_id != game_id {
        return Err(Error::Blocked("This mod was imported for a different game or edition".into()));
    }
    if rec.installed {
        return Err(Error::Blocked("This mod is already installed".into()));
    }
    let adapter = adapter_for(game_id).ok_or_else(|| Error::Invalid("Unknown game".into()))?;
    let game_dir = safety::canonical(game_dir)?;
    if !adapter.validate(&game_dir).valid {
        return Err(Error::Blocked(format!("That folder no longer looks like {}", adapter.info().name)));
    }
    let mods_dir = game_dir.join("mods");
    if !mods_dir.is_dir() {
        return Err(Error::Blocked("There is no mods folder yet. Prepare it first, then install mods.".into()));
    }
    let manifest = read_manifest(&lib_dir(&rec))?;
    let mut items = Vec::with_capacity(manifest.files.len());
    for f in &manifest.files {
        let dest = safe_join(&mods_dir, &f.rel)?;
        let dest_s = dest.to_string_lossy().into_owned();
        let owner = db.managed_by_path(&dest_s)?;
        let (action, reason) = if let Some(o) = owner.as_ref().filter(|o| o.owner_kind == OWNER_KIND && o.owner_id != rec.id) {
            let other = db.get_mod(&o.owner_id).map(|m| m.name).unwrap_or_else(|_| "another mod".into());
            (InstallAction::Blocked, Some(format!("Also installed by {other}")))
        } else {
            match std::fs::symlink_metadata(&dest) {
                Err(_) => (InstallAction::Create, None),
                Ok(m) if m.file_type().is_symlink() => (InstallAction::Blocked, Some("Is a link".into())),
                Ok(m) if !m.is_file() => (InstallAction::Blocked, Some("Is a folder".into())),
                Ok(m) if m.len() == f.size && hash_file(&dest)?.0 == f.blake3 => (InstallAction::Same, Some("Already identical".into())),
                Ok(_) => {
                    let what = if owner.is_some() { "the mods folder copy" } else { "an existing file" };
                    (InstallAction::Replace, Some(format!("Replaces {what}. Its current version is backed up first.")))
                }
            }
        };
        items.push(InstallItem { rel: f.rel.clone(), dest: dest_s, size: f.size, action, reason, blake3: f.blake3.clone() });
    }
    let need: u64 = items.iter().filter(|i| matches!(i.action, InstallAction::Create | InstallAction::Replace)).map(|i| i.size).sum();
    let free = space::available(&mods_dir);
    let mut warnings = Vec::new();
    if free.is_none() {
        warnings.push("Free disk space could not be checked.".into());
    }
    let blocked_reason = match free {
        Some(f) if f < need => Some(format!("Not enough free space: {need} bytes needed, {f} available.")),
        _ => None,
    };
    Ok(InstallPlan { id: ids::new_id(), mod_id: rec.id, mod_name: rec.name, game_id: game_id.to_string(), mods_dir, items, free_space: free, warnings, blocked_reason })
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallResult {
    pub operation_id: String,
    pub created: u64,
    pub replaced: u64,
    pub backup_id: Option<String>,
}

pub fn execute_install(db: &Db, plan: &InstallPlan, backup_root: &Path, confirmed: bool, progress: &mut dyn FnMut(&Progress)) -> Result<InstallResult> {
    if !confirmed {
        return Err(Error::Blocked("Installing a mod needs explicit confirmation".into()));
    }
    capabilities::require_write(&plan.game_id, MOD_INSTALL)?;
    if let Some(r) = &plan.blocked_reason {
        return Err(Error::Blocked(r.clone()));
    }
    if plan.items.iter().any(|i| i.action == InstallAction::Blocked) {
        return Err(Error::Blocked("Some files conflict. Resolve the conflicts shown in the preview first.".into()));
    }
    let rec = db.get_mod(&plan.mod_id)?;
    if rec.installed {
        return Err(Error::Blocked("This mod is already installed".into()));
    }
    verify_library(&rec)?;
    let lib_files = lib_dir(&rec).join(FILES_DIR);
    let op = journal::begin(db, "mod_install", &plan.game_id, &format!("Install {}", plan.mod_name))?;
    let todo: Vec<&InstallItem> = plan.items.iter().filter(|i| matches!(i.action, InstallAction::Create | InstallAction::Replace)).collect();
    let mut backup_id: Option<String> = None;
    let mut run = || -> Result<(u64, u64)> {
        let replaced: Vec<PathBuf> = todo.iter().filter(|i| i.action == InstallAction::Replace).map(|i| PathBuf::from(&i.dest)).collect();
        if !replaced.is_empty() {
            let bp = plan_backup(&replaced, backup_root, &format!("pre-install-{}", plan.mod_name), Kind::Safety)?;
            let mut inner = |p: &Progress| progress(&Progress { phase: "safety", ..p.clone() });
            let res = backup_execute(&bp, &mut inner)?;
            db.insert_backup(&journal::backup_record(&res))?;
            db.set_operation_backup(&op, &res.id)?;
            backup_id = Some(res.id);
        }
        let total: u64 = todo.iter().map(|i| i.size).sum();
        let mut p = Progress { phase: "copy", done_files: 0, total_files: todo.len() as u64, done_bytes: 0, total_bytes: total };
        progress(&p);
        for item in &todo {
            let dest = Path::new(&item.dest);
            let replaces = item.action == InstallAction::Replace;
            let id = db.add_managed(&NewManaged {
                owner_kind: OWNER_KIND, owner_id: &plan.mod_id, operation_id: &op, game_id: &plan.game_id, path: &item.dest, rel: &item.rel,
                size: item.size as i64, blake3: &item.blake3, replaced_backup_id: if replaces { backup_id.as_deref() } else { None },
            })?;
            if !replaces && dest.exists() {
                return Err(Error::Blocked(format!("{} appeared since the preview. Preview again.", dest.display())));
            }
            let (h, _) = journal::stage(&safe_join(&lib_files, &item.rel)?, dest)?;
            if h != item.blake3 {
                return Err(Error::Verification(format!("{} changed while copying", item.rel)));
            }
            journal::commit(dest)?;
            db.set_managed_state(id, "done")?;
            p.done_files += 1;
            p.done_bytes += item.size;
            progress(&p);
        }
        for item in &todo {
            let ok = hash_file(Path::new(&item.dest)).map(|(h, _)| h == item.blake3).unwrap_or(false);
            if !ok {
                return Err(Error::Verification(format!("{} does not match after installing", item.rel)));
            }
        }
        let created = todo.iter().filter(|i| i.action == InstallAction::Create).count() as u64;
        Ok((created, todo.len() as u64 - created))
    };
    match run() {
        Ok((created, replaced)) => {
            db.set_mod_installed(&plan.mod_id, true, Some(&plan.mods_dir.to_string_lossy()))?;
            db.finish_operation(&op, "succeeded", (created + replaced) as i64, "not needed")?;
            Ok(InstallResult { operation_id: op, created, replaced, backup_id })
        }
        Err(e) => {
            let recovery = journal::fail_and_revert(db, &op, &e);
            Err(Error::Other(format!("{e}. {recovery}")))
        }
    }
}

// ------------------------------------------------------------- uninstall

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UninstallAction {
    Remove,
    RestoreOriginal,
    LeaveModified,
    AlreadyGone,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UninstallItem {
    pub rel: String,
    pub path: String,
    pub action: UninstallAction,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UninstallPlan {
    pub id: String,
    pub mod_id: String,
    pub mod_name: String,
    pub items: Vec<UninstallItem>,
}

pub fn plan_uninstall(db: &Db, mod_id: &str) -> Result<UninstallPlan> {
    let rec = db.get_mod(mod_id)?;
    if !rec.installed {
        return Err(Error::Blocked("This mod is not installed".into()));
    }
    let mut items = Vec::new();
    for f in db.managed_for_owner(OWNER_KIND, mod_id)? {
        let p = Path::new(&f.path);
        let action = match std::fs::symlink_metadata(p) {
            Err(_) => UninstallAction::AlreadyGone,
            Ok(m) if !m.is_file() => UninstallAction::LeaveModified,
            Ok(_) if f.blake3.is_empty() || hash_file(p)?.0 != f.blake3 => UninstallAction::LeaveModified,
            Ok(_) if f.replaced_backup_id.is_some() => UninstallAction::RestoreOriginal,
            Ok(_) => UninstallAction::Remove,
        };
        items.push(UninstallItem { rel: f.rel, path: f.path, action });
    }
    Ok(UninstallPlan { id: ids::new_id(), mod_id: rec.id, mod_name: rec.name, items })
}

pub fn execute_uninstall(db: &Db, plan: &UninstallPlan, confirmed: bool) -> Result<RevertReport> {
    if !confirmed {
        return Err(Error::Blocked("Uninstalling a mod needs explicit confirmation".into()));
    }
    let rec = db.get_mod(&plan.mod_id)?;
    if !rec.installed {
        return Err(Error::Blocked("This mod is not installed".into()));
    }
    let op = journal::begin(db, "mod_uninstall", &rec.game_id, &format!("Uninstall {}", rec.name))?;
    let files = db.managed_for_owner(OWNER_KIND, &rec.id)?;
    let rep = match journal::revert_files(db, &files) {
        Ok(r) => r,
        Err(e) => {
            db.finish_operation(&op, "failed", 0, &format!("not completed: {e}"))?;
            return Err(e);
        }
    };
    let touched = (rep.removed + rep.restored) as i64;
    if rep.failed.is_empty() {
        db.set_mod_installed(&rec.id, false, None)?;
        db.finish_operation(&op, "succeeded", touched, &rep.summary())?;
    } else {
        db.finish_operation(&op, "failed", touched, &format!("partly done: {}. Try again after fixing the problem.", rep.summary()))?;
    }
    Ok(rep)
}

/// Delete a mod from the library. Only its own library folder is removed, and never an installed mod.
pub fn remove_from_library(db: &Db, mod_id: &str, lib_root: &Path) -> Result<()> {
    let rec = db.get_mod(mod_id)?;
    if rec.installed {
        return Err(Error::Blocked("Uninstall this mod before removing it from the library".into()));
    }
    let dir = lib_dir(&rec);
    if dir.exists() {
        let (cd, cr) = (safety::canonical(&dir)?, safety::canonical(lib_root)?);
        if cd.parent() != Some(cr.as_path()) || cd.file_name().map(|n| n.to_string_lossy().into_owned()) != Some(rec.id.clone()) {
            return Err(Error::Blocked("The library folder is not where ModForge expects it. Nothing was deleted.".into()));
        }
        std::fs::remove_dir_all(&cd).ctx(|| "Could not delete the library copy".into())?;
    }
    db.delete_mod(mod_id)
}

/// Mark operations cut off by a crash or power loss. Returns how many.
pub fn flag_interrupted(db: &Db) -> Result<usize> {
    let n = db.mark_interrupted()?;
    if n > 0 {
        tracing::warn!(count = n, "operations were interrupted and need recovery");
    }
    Ok(n)
}
