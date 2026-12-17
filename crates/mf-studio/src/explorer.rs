//! Read-only browsing of a game folder. Nothing in this module writes, except
//! `export_file`, which copies a file OUT of the game folder to a place the
//! user chooses and refuses to overwrite anything.
use crate::rpf::{self, RpfInfo};
use mf_backup::util::{copy_hashed, hash_file, resolve_future, safe_join};
use mf_core::{safety, time, Error, IoContext, Result};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub const MAX_ENTRIES: usize = 5000;
pub const SEARCH_LIMIT: usize = 500;
const SEARCH_VISIT_CAP: usize = 300_000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub name: String,
    /// Forward-slash path relative to the game folder; empty for the root.
    pub rel: String,
    pub path: String,
    pub is_dir: bool,
    pub is_link: bool,
    pub size: u64,
    pub modified: Option<i64>,
    pub ext: String,
    pub kind: &'static str,
    /// Set when ModForge wrote this file ("Mods folder" or "Mod: name").
    pub managed: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    pub rel: String,
    pub parent: Option<String>,
    pub entries: Vec<Entry>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub entry: Entry,
    pub rpf: Option<RpfInfo>,
}

/// Case- and separator-insensitive key used to compare paths from different sources.
pub fn norm_key(p: &str) -> String {
    p.replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

pub fn kind_for(ext: &str, is_dir: bool) -> &'static str {
    if is_dir {
        return "Folder";
    }
    match ext {
        "rpf" => "RPF archive",
        "exe" => "Executable",
        "dll" | "asi" => "Library",
        "ytd" | "ydr" | "ydd" | "yft" | "ymap" | "ytyp" | "ybn" | "ycd" | "ymf" | "ynv" => "Game asset",
        "meta" | "xml" | "ini" | "cfg" | "dat" | "json" | "lua" | "yml" | "yaml" | "toml" => "Config or data",
        "txt" | "log" | "md" => "Text",
        "awc" | "rel" | "wav" | "ogg" | "mp3" => "Audio",
        "png" | "jpg" | "jpeg" | "dds" | "bmp" | "tga" => "Image",
        _ => "File",
    }
}

/// Turn a request path into a real path that is guaranteed to stay inside `root`.
pub fn resolve(root: &Path, rel: &str) -> Result<PathBuf> {
    let croot = safety::canonical(root)?;
    if rel.is_empty() {
        return Ok(croot);
    }
    let joined = safe_join(&croot, rel)?;
    if !joined.exists() {
        return Err(Error::NotFound("That file or folder no longer exists".into()));
    }
    let c = safety::canonical(&joined)?;
    if !c.starts_with(&croot) {
        return Err(Error::Blocked("That location is outside the game folder".into()));
    }
    Ok(c)
}

fn modified_of(m: &std::fs::Metadata) -> Option<i64> {
    m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs() as i64)
}

fn make_entry(path: &Path, rel: String, ft: std::fs::FileType, meta: Option<&std::fs::Metadata>) -> Entry {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = if ft.is_dir() { String::new() } else { path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() };
    Entry {
        kind: if ft.is_symlink() { "Link" } else { kind_for(&ext, ft.is_dir()) },
        is_dir: ft.is_dir(),
        is_link: ft.is_symlink(),
        size: if ft.is_file() { meta.map(|m| m.len()).unwrap_or(0) } else { 0 },
        modified: meta.and_then(modified_of),
        path: path.to_string_lossy().into_owned(),
        name,
        rel,
        ext,
        managed: None,
    }
}

fn join_rel(parent: &str, name: &str) -> String {
    if parent.is_empty() { name.to_string() } else { format!("{parent}/{name}") }
}

pub fn list_dir(root: &Path, rel: &str) -> Result<Listing> {
    let dir = resolve(root, rel)?;
    if !dir.is_dir() {
        return Err(Error::Invalid("That is not a folder".into()));
    }
    let rd = std::fs::read_dir(&dir).ctx(|| "Could not read that folder".into())?;
    let mut entries = Vec::new();
    let mut truncated = false;
    for e in rd.flatten() {
        if entries.len() >= MAX_ENTRIES {
            truncated = true;
            break;
        }
        let Ok(ft) = e.file_type() else { continue };
        let meta = e.metadata().ok();
        let name = e.file_name().to_string_lossy().into_owned();
        entries.push(make_entry(&e.path(), join_rel(rel, &name), ft, meta.as_ref()));
    }
    entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    let parent = if rel.is_empty() { None } else { Some(rel.rsplit_once('/').map(|x| x.0).unwrap_or("").to_string()) };
    Ok(Listing { rel: rel.to_string(), parent, entries, truncated })
}

/// Flag entries that ModForge wrote. `index` maps norm_key(path) to a label.
pub fn tag_managed(entries: &mut [Entry], index: &HashMap<String, String>) {
    if index.is_empty() {
        return;
    }
    for e in entries.iter_mut() {
        let key = norm_key(&e.path);
        if e.is_dir {
            let prefix = format!("{key}\\");
            if index.keys().any(|k| k.starts_with(&prefix)) {
                e.managed = Some("Contains ModForge files".into());
            }
        } else if let Some(label) = index.get(&key) {
            e.managed = Some(label.clone());
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub entries: Vec<Entry>,
    pub truncated: bool,
    pub visited: usize,
}

/// Search file names under the game folder. `exts` are lowercase, without dots.
pub fn search(root: &Path, query: &str, exts: &[String]) -> Result<SearchResult> {
    let q = query.trim().to_lowercase();
    if q.is_empty() && exts.is_empty() {
        return Err(Error::Invalid("Type something to search for, or choose a file type".into()));
    }
    let croot = safety::canonical(root)?;
    let mut entries = Vec::new();
    let mut visited = 0usize;
    let mut truncated = false;
    for item in WalkDir::new(&croot).follow_links(false).min_depth(1) {
        let Ok(item) = item else { continue };
        visited += 1;
        if visited > SEARCH_VISIT_CAP {
            truncated = true;
            break;
        }
        let ft = item.file_type();
        if !ft.is_file() {
            continue;
        }
        let name = item.file_name().to_string_lossy().to_lowercase();
        let ext = name.rsplit_once('.').map(|x| x.1.to_string()).unwrap_or_default();
        if (!q.is_empty() && !name.contains(&q)) || (!exts.is_empty() && !exts.contains(&ext)) {
            continue;
        }
        if entries.len() >= SEARCH_LIMIT {
            truncated = true;
            break;
        }
        let rel = item.path().strip_prefix(&croot).map(|p| p.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")).unwrap_or_default();
        entries.push(make_entry(item.path(), rel, ft, item.metadata().ok().as_ref()));
    }
    Ok(SearchResult { entries, truncated, visited })
}

pub fn file_info(root: &Path, rel: &str) -> Result<FileInfo> {
    let p = resolve(root, rel)?;
    let meta = std::fs::symlink_metadata(&p).ctx(|| "Could not read that file".into())?;
    let entry = make_entry(&p, rel.to_string(), meta.file_type(), Some(&meta));
    let rpf = if entry.ext == "rpf" && meta.is_file() { rpf::inspect(&p)? } else { None };
    Ok(FileInfo { entry, rpf })
}

/// Checksum on demand. Large files take a while, so this is never automatic.
pub fn file_hash(root: &Path, rel: &str) -> Result<(String, u64)> {
    let p = resolve(root, rel)?;
    if !p.is_file() {
        return Err(Error::Invalid("Only files can be checksummed".into()));
    }
    hash_file(&p)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Exported {
    pub dest: String,
    pub size: u64,
    pub blake3: String,
    pub exported_at: String,
}

/// Copy a file out of the game folder. The destination must be outside it.
pub fn export_file(root: &Path, rel: &str, dest_dir: &Path) -> Result<Exported> {
    let src = resolve(root, rel)?;
    if !src.is_file() {
        return Err(Error::Invalid("Only files can be exported".into()));
    }
    safety::require_clean_absolute(dest_dir, "The export folder")?;
    if let Some(why) = safety::protected_write_reason(dest_dir) {
        return Err(Error::Blocked(format!("You cannot export there because {why}")));
    }
    if !dest_dir.is_dir() {
        return Err(Error::Invalid("The export folder does not exist".into()));
    }
    if resolve_future(dest_dir).starts_with(safety::canonical(root)?) {
        return Err(Error::Blocked("Export to a folder outside the game folder. Exporting into it would change the installation.".into()));
    }
    let name = src.file_name().ok_or_else(|| Error::Invalid("That file has no name".into()))?;
    let dest = dest_dir.join(name);
    if dest.exists() {
        return Err(Error::Blocked(format!("{} already exists there. Nothing was overwritten.", dest.display())));
    }
    let (hash, size, _) = copy_hashed(&src, &dest)?;
    let (check, _) = hash_file(&dest)?;
    if check != hash {
        let _ = std::fs::remove_file(&dest); // our own incomplete export
        return Err(Error::Verification("The exported copy did not match the original and was removed".into()));
    }
    Ok(Exported { dest: dest.to_string_lossy().into_owned(), size, blake3: hash, exported_at: time::now_iso() })
}
