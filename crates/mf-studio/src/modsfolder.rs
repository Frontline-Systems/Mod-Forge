//! GTA V Mods Folder Manager (Legacy only).
//!
//! Copies the game's `update` folder, the root `x64*.rpf` archives and an `x64`
//! folder (if present) into `<game>\mods`. Originals are only ever read. Existing
//! files are never overwritten: identical ones are counted as already present,
//! different ones are reported as conflicts and skipped.
use crate::capabilities::{self, MODS_FOLDER};
use crate::journal;
use crate::{space, Progress};
use mf_backup::util::{hash_file, safe_join};
use mf_core::{ids, safety, Error, IoContext, Result};
use mf_db::{Db, NewManaged};
use mf_games::adapter_for;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub const OWNER_KIND: &str = "mods_folder";
const MAX_FILES: usize = 200_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Copy,
    Present,
    Conflict,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub rel: String,
    pub src: String,
    pub dest: String,
    pub size: u64,
    pub action: Action,
    pub reason: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Plan {
    pub id: String,
    pub game_id: String,
    pub game_dir: PathBuf,
    pub mods_dir: PathBuf,
    pub mods_dir_exists: bool,
    pub items: Vec<Item>,
    pub free_space: Option<u64>,
    pub warnings: Vec<String>,
    pub blocked_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub name: String,
    pub files: u64,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanView {
    pub id: String,
    pub game_dir: String,
    pub mods_dir: String,
    pub mods_dir_exists: bool,
    pub copy_count: u64,
    pub copy_bytes: u64,
    pub present_count: u64,
    pub conflict_count: u64,
    pub free_space: Option<u64>,
    pub groups: Vec<Group>,
    pub conflicts: Vec<Item>,
    pub sample: Vec<Item>,
    pub warnings: Vec<String>,
    pub blocked_reason: Option<String>,
}

impl Plan {
    pub fn counts(&self) -> (u64, u64, u64, u64) {
        let mut c = (0, 0, 0, 0u64);
        for i in &self.items {
            match i.action {
                Action::Copy => { c.0 += 1; c.1 += i.size; }
                Action::Present => c.2 += 1,
                Action::Conflict => c.3 += 1,
            }
        }
        c
    }

    pub fn view(&self) -> PlanView {
        let (copy_count, copy_bytes, present_count, conflict_count) = self.counts();
        let mut groups: BTreeMap<String, Group> = BTreeMap::new();
        for i in self.items.iter().filter(|i| i.action == Action::Copy) {
            let name = i.rel.split('/').next().unwrap_or("").to_string();
            let g = groups.entry(name.clone()).or_insert(Group { name, files: 0, bytes: 0 });
            g.files += 1;
            g.bytes += i.size;
        }
        PlanView {
            id: self.id.clone(),
            game_dir: self.game_dir.to_string_lossy().into_owned(),
            mods_dir: self.mods_dir.to_string_lossy().into_owned(),
            mods_dir_exists: self.mods_dir_exists,
            copy_count, copy_bytes, present_count, conflict_count,
            free_space: self.free_space,
            groups: groups.into_values().collect(),
            conflicts: self.items.iter().filter(|i| i.action == Action::Conflict).take(100).cloned().collect(),
            sample: self.items.iter().filter(|i| i.action == Action::Copy).take(60).cloned().collect(),
            warnings: self.warnings.clone(),
            blocked_reason: self.blocked_reason.clone(),
        }
    }
}

fn is_x64_rpf(name: &str) -> bool {
    let n = name.to_lowercase();
    let b = n.as_bytes();
    b.len() == 8 && n.starts_with("x64") && n.ends_with(".rpf") && b[3].is_ascii_lowercase()
}

fn rel_of(base: &Path, p: &Path) -> String {
    p.strip_prefix(base).map(|r| r.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")).unwrap_or_default()
}

/// Files that make up the mods folder content: (absolute source, relative path).
fn collect(game_dir: &Path, warnings: &mut Vec<String>) -> Result<Vec<(PathBuf, String)>> {
    let mut out = Vec::new();
    let mut walk = |dir: PathBuf, warnings: &mut Vec<String>| -> Result<()> {
        for e in WalkDir::new(&dir).follow_links(false).sort_by_file_name() {
            let e = e.map_err(|e| Error::Other(format!("Could not read {}: {e}", dir.display())))?;
            if e.file_type().is_symlink() {
                warnings.push(format!("Skipped link {}", e.path().display()));
            } else if e.file_type().is_file() {
                out.push((e.path().to_path_buf(), rel_of(game_dir, e.path())));
            }
            if out.len() > MAX_FILES {
                return Err(Error::Blocked("That is more files than the mods folder manager supports".into()));
            }
        }
        Ok(())
    };
    walk(game_dir.join("update"), warnings)?;
    if game_dir.join("x64").is_dir() {
        walk(game_dir.join("x64"), warnings)?;
    }
    let mut roots: Vec<PathBuf> = std::fs::read_dir(game_dir)
        .ctx(|| "Could not read the game folder".into())?
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false) && is_x64_rpf(&e.file_name().to_string_lossy()))
        .map(|e| e.path())
        .collect();
    roots.sort();
    for p in roots {
        let rel = rel_of(game_dir, &p);
        out.push((p, rel));
    }
    Ok(out)
}

pub fn plan(game_id: &str, game_dir: &Path) -> Result<Plan> {
    capabilities::require_write(game_id, MODS_FOLDER)?;
    let adapter = adapter_for(game_id).ok_or_else(|| Error::Invalid("Unknown game".into()))?;
    safety::require_clean_absolute(game_dir, "The game folder")?;
    let game_dir = safety::canonical(game_dir)?;
    if !adapter.validate(&game_dir).valid {
        return Err(Error::Blocked(format!("That folder no longer looks like {}. Re-check it in the Game Library.", adapter.info().name)));
    }
    if !game_dir.join("update").join("update.rpf").is_file() {
        return Err(Error::Blocked("update\\update.rpf was not found, so this does not look like a complete installation. Nothing was planned.".into()));
    }
    let mut warnings = Vec::new();
    let found = collect(&game_dir, &mut warnings)?;
    if !found.iter().any(|(_, rel)| is_x64_rpf(rel)) {
        return Err(Error::Blocked("No x64 archives (x64a.rpf and so on) were found in the game folder. Nothing was planned.".into()));
    }
    let mods_dir = game_dir.join("mods");
    if mods_dir.exists() && !mods_dir.is_dir() {
        return Err(Error::Blocked("A file named \"mods\" already exists in the game folder".into()));
    }
    let mut items = Vec::with_capacity(found.len());
    for (src, rel) in found {
        let dest = safe_join(&mods_dir, &rel)?;
        let size = std::fs::metadata(&src).ctx(|| format!("Could not read {}", src.display()))?.len();
        let (action, reason) = match std::fs::symlink_metadata(&dest) {
            Err(_) => (Action::Copy, None),
            Ok(m) if m.file_type().is_symlink() => (Action::Conflict, Some("is a link".to_string())),
            Ok(m) if !m.is_file() => (Action::Conflict, Some("is a folder".to_string())),
            Ok(m) if m.len() != size => (Action::Conflict, Some("exists with a different size".to_string())),
            Ok(_) => {
                if hash_file(&src)?.0 == hash_file(&dest)?.0 { (Action::Present, None) } else { (Action::Conflict, Some("exists with different content".to_string())) }
            }
        };
        items.push(Item { rel, src: src.to_string_lossy().into_owned(), dest: dest.to_string_lossy().into_owned(), size, action, reason });
    }
    let free = space::available(&mods_dir);
    let need: u64 = items.iter().filter(|i| i.action == Action::Copy).map(|i| i.size).sum();
    let blocked_reason = match free {
        Some(f) if f < need => Some(format!("Not enough free space: {} bytes needed, {} available on that drive.", need, f)),
        _ => None,
    };
    if free.is_none() {
        warnings.push("Free disk space could not be checked.".into());
    }
    Ok(Plan {
        id: ids::new_id(), game_id: game_id.to_string(), game_dir, mods_dir_exists: mods_dir.is_dir(), mods_dir,
        items, free_space: free, warnings, blocked_reason,
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecResult {
    pub operation_id: String,
    pub copied: u64,
    pub bytes: u64,
    pub already_present: u64,
    pub conflicts_skipped: u64,
    pub verified: bool,
}

pub fn execute(db: &Db, plan: &Plan, confirmed: bool, progress: &mut dyn FnMut(&Progress)) -> Result<ExecResult> {
    if !confirmed {
        return Err(Error::Blocked("Preparing the mods folder needs explicit confirmation".into()));
    }
    capabilities::require_write(&plan.game_id, MODS_FOLDER)?;
    if let Some(r) = &plan.blocked_reason {
        return Err(Error::Blocked(r.clone()));
    }
    let owner = plan.mods_dir.to_string_lossy().into_owned();
    let todo: Vec<&Item> = plan.items.iter().filter(|i| i.action == Action::Copy).collect();
    let (_, _, present, conflicts) = plan.counts();
    let op = journal::begin(db, "mods_folder_prepare", &plan.game_id, &format!("Prepare mods folder ({} files)", todo.len()))?;
    let mut run = || -> Result<(u64, u64)> {
        std::fs::create_dir_all(&plan.mods_dir).ctx(|| "Could not create the mods folder".into())?;
        let total: u64 = todo.iter().map(|i| i.size).sum();
        let mut p = Progress { phase: "copy", done_files: 0, total_files: todo.len() as u64, done_bytes: 0, total_bytes: total };
        progress(&p);
        for item in &todo {
            let (src, dest) = (Path::new(&item.src), Path::new(&item.dest));
            if dest.exists() {
                return Err(Error::Blocked(format!("{} appeared since the preview. Preview again.", dest.display())));
            }
            let id = db.add_managed(&NewManaged {
                owner_kind: OWNER_KIND, owner_id: &owner, operation_id: &op, game_id: &plan.game_id,
                path: &item.dest, rel: &item.rel, size: 0, blake3: "", replaced_backup_id: None,
            })?;
            let (hash, size) = journal::stage(src, dest)?;
            db.set_managed_hash(id, size as i64, &hash)?;
            if dest.exists() {
                return Err(Error::Blocked(format!("{} appeared while copying. Nothing was overwritten.", dest.display())));
            }
            journal::commit(dest)?;
            db.set_managed_state(id, "done")?;
            p.done_files += 1;
            p.done_bytes += size;
            progress(&p);
        }
        // Verify every copy by reading it back.
        let files = db.managed_for_operation(&op)?;
        let mut v = Progress { phase: "verify", done_files: 0, total_files: files.len() as u64, done_bytes: 0, total_bytes: total };
        progress(&v);
        for f in &files {
            let (h, _) = hash_file(Path::new(&f.path)).map_err(|_| Error::Verification(format!("{} is missing after copying", f.rel)))?;
            if h != f.blake3 {
                return Err(Error::Verification(format!("{} does not match after copying", f.rel)));
            }
            v.done_files += 1;
            v.done_bytes += f.size as u64;
            progress(&v);
        }
        Ok((todo.len() as u64, total))
    };
    match run() {
        Ok((copied, bytes)) => {
            db.finish_operation(&op, "succeeded", copied as i64, "not needed")?;
            tracing::info!(op = %op, copied, "mods folder prepared and verified");
            Ok(ExecResult { operation_id: op, copied, bytes, already_present: present, conflicts_skipped: conflicts, verified: true })
        }
        Err(e) => {
            let recovery = journal::fail_and_revert(db, &op, &e);
            Err(Error::Other(format!("{e}. {recovery}")))
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub mods_dir: String,
    pub exists: bool,
    pub managed_files: u64,
    pub managed_bytes: u64,
}

pub fn status(db: &Db, game_dir: &Path) -> Result<Status> {
    let mods_dir = safety::canonical(game_dir).unwrap_or_else(|_| game_dir.to_path_buf()).join("mods");
    let files = db.managed_for_owner(OWNER_KIND, &mods_dir.to_string_lossy())?;
    Ok(Status {
        mods_dir: mods_dir.to_string_lossy().into_owned(),
        exists: mods_dir.is_dir(),
        managed_files: files.len() as u64,
        managed_bytes: files.iter().map(|f| f.size.max(0) as u64).sum(),
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyResult {
    pub checked: u64,
    pub problems: Vec<String>,
}

/// Re-read every file ModForge copied into the mods folder and compare checksums.
pub fn verify(db: &Db, game_dir: &Path, progress: &mut dyn FnMut(&Progress)) -> Result<VerifyResult> {
    let mods_dir = safety::canonical(game_dir)?.join("mods");
    let files = db.managed_for_owner(OWNER_KIND, &mods_dir.to_string_lossy())?;
    let total: u64 = files.iter().map(|f| f.size.max(0) as u64).sum();
    let mut p = Progress { phase: "verify", done_files: 0, total_files: files.len() as u64, done_bytes: 0, total_bytes: total };
    let mut problems = Vec::new();
    for f in files.iter().filter(|f| f.state == "done") {
        // A mod that replaced this file owns it until it is uninstalled.
        if db.managed_by_path(&f.path)?.map(|latest| latest.id != f.id).unwrap_or(false) {
            continue;
        }
        match hash_file(Path::new(&f.path)) {
            Ok((h, _)) if h == f.blake3 => {}
            Ok(_) => problems.push(format!("{} has changed since ModForge copied it", f.rel)),
            Err(_) => problems.push(format!("{} is missing", f.rel)),
        }
        p.done_files += 1;
        p.done_bytes += f.size.max(0) as u64;
        progress(&p);
    }
    Ok(VerifyResult { checked: p.done_files, problems })
}
