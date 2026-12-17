//! Mod packages: inspection, validation and safe extraction.
//!
//! Third-party archives are hostile until proven otherwise. Nothing here executes anything.
//! Inspection reads headers only; extraction re-validates every entry and counts the bytes it
//! really writes, so a header that lies about sizes cannot defeat the limits.
//! Package metadata (`modforge.json`) is *declared by the author and unverified*: it is used for
//! display and to add restrictions, never to remove one.
use mf_core::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub const MANIFEST_NAME: &str = "modforge.json";
/// Game ids a package may declare support for.
pub const KNOWN_GAMES: &[&str] = &["gta5-legacy", "gta5-enhanced", "rdr2"];

#[derive(Debug, Clone)]
pub struct Limits {
    pub max_entries: usize,
    pub max_file_bytes: u64,
    pub max_total_bytes: u64,
    /// Entries larger than `ratio_floor` whose uncompressed/compressed ratio exceeds this are refused.
    pub max_ratio: u64,
    pub ratio_floor: u64,
    pub max_path_len: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Limits { max_entries: 20_000, max_file_bytes: 2 * 1024 * 1024 * 1024, max_total_bytes: 8 * 1024 * 1024 * 1024, max_ratio: 1000, ratio_floor: 1024 * 1024, max_path_len: 240 }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Warning {
    /// "info", "warn" or "high".
    pub level: &'static str,
    pub code: &'static str,
    pub detail: String,
}
fn warn(level: &'static str, code: &'static str, detail: impl Into<String>) -> Warning {
    Warning { level, code, detail: detail.into() }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Requirement {
    pub name: String,
    #[serde(default)]
    pub min_version: Option<String>,
    #[serde(default)]
    pub optional: bool,
    #[serde(default)]
    pub note: String,
}

/// Author-declared metadata. Unverified.
#[derive(Debug, Clone, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub name: Option<String>,
    pub version: Option<String>,
    pub author: String,
    pub description: String,
    pub instructions: String,
    pub source: String,
    pub editions: Vec<String>,
    pub requires: Vec<Requirement>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub rel: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageReport {
    pub kind: &'static str,
    pub file_name: String,
    pub files: Vec<Entry>,
    pub file_count: usize,
    pub total_bytes: u64,
    pub manifest: Option<Manifest>,
    pub warnings: Vec<Warning>,
    pub executables: Vec<String>,
    pub layout_note: Option<String>,
    pub package_blake3: String,
}

// ------------------------------------------------------------------ path rules

const RESERVED: &[&str] = &["CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9"];

/// Normalise an archive entry name to a safe relative path, or say why it is not safe.
pub fn safe_rel(name: &str, max_len: usize) -> std::result::Result<String, String> {
    if name.is_empty() {
        return Err("an entry has an empty name".into());
    }
    if name.contains('\0') || name.chars().any(|c| c.is_control()) {
        return Err(format!("\"{}\" contains control characters", name.escape_debug()));
    }
    let n = name.replace('\\', "/");
    if n.starts_with('/') {
        return Err(format!("\"{name}\" is an absolute path"));
    }
    if n.len() > max_len {
        return Err(format!("\"{}…\" has a path longer than {max_len} characters", &n[..n.char_indices().nth(40).map(|(i, _)| i).unwrap_or(n.len())]));
    }
    let mut parts = Vec::new();
    for c in n.split('/') {
        if c.is_empty() || c == "." {
            continue; // "a//b" and "./a" collapse
        }
        if c == ".." {
            return Err(format!("\"{name}\" tries to leave the mod folder (..)"));
        }
        if c.contains(':') {
            return Err(format!("\"{name}\" contains ':' (drive letter or stream name)"));
        }
        if c.ends_with('.') || c.ends_with(' ') {
            return Err(format!("\"{name}\" has a name ending in a dot or space"));
        }
        if c.chars().any(|ch| matches!(ch, '<' | '>' | '"' | '|' | '?' | '*')) {
            return Err(format!("\"{name}\" contains characters Windows does not allow"));
        }
        let stem = c.split('.').next().unwrap_or("").to_ascii_uppercase();
        if RESERVED.contains(&stem.as_str()) {
            return Err(format!("\"{name}\" uses a reserved Windows device name"));
        }
        parts.push(c);
    }
    if parts.is_empty() {
        return Err(format!("\"{name}\" has no usable path"));
    }
    Ok(parts.join("/"))
}

fn ext(rel: &str) -> String {
    rel.rsplit('.').next().filter(|e| !e.contains('/') && *e != rel).map(|e| e.to_ascii_lowercase()).unwrap_or_default()
}

fn classify(rel: &str, warnings: &mut Vec<Warning>, executables: &mut Vec<String>) {
    let e = ext(rel);
    match e.as_str() {
        "exe" | "bat" | "cmd" | "ps1" | "vbs" | "vbe" | "js" | "jse" | "wsf" | "msi" | "scr" | "com" | "hta" | "lnk" | "jar" | "py" | "reg" => {
            executables.push(rel.to_string());
            warnings.push(warn("high", "executable", format!("{rel} is a program or script. ModForge never runs it, but only install it if you trust the author.")));
        }
        "dll" | "asi" => {
            executables.push(rel.to_string());
            warnings.push(warn("warn", "native-plugin", format!("{rel} is native code that runs inside the game once loaded. Common for GTA V mods, but only install it if you trust the author.")));
        }
        "zip" | "rar" | "7z" | "tar" | "gz" => {
            warnings.push(warn("warn", "nested-archive", format!("{rel} is an archive inside the package. ModForge does not unpack it.")));
        }
        _ => {}
    }
}

// ------------------------------------------------------------------ manifest

fn clean(s: &str, max: usize) -> String {
    s.chars().filter(|c| !c.is_control() || *c == '\n').take(max).collect::<String>().trim().to_string()
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawManifest {
    name: Option<String>,
    version: Option<String>,
    author: Option<String>,
    description: Option<String>,
    instructions: Option<String>,
    source: Option<String>,
    game: Option<String>,
    editions: Vec<String>,
    requires: Vec<Requirement>,
}

pub fn parse_manifest(bytes: &[u8], warnings: &mut Vec<Warning>) -> Option<Manifest> {
    if bytes.len() > 64 * 1024 {
        warnings.push(warn("warn", "manifest-ignored", "modforge.json is larger than 64 KiB and was ignored."));
        return None;
    }
    let raw: RawManifest = match serde_json::from_slice(bytes) {
        Ok(r) => r,
        Err(e) => {
            warnings.push(warn("warn", "manifest-ignored", format!("modforge.json could not be read ({e}). Its details were ignored.")));
            return None;
        }
    };
    let name = raw.name.as_deref().map(|n| clean(n, 80)).filter(|n| !n.is_empty());
    let version = raw.version.as_deref().map(|v| clean(v, 40)).filter(|v| !v.is_empty());
    let mut editions: Vec<String> = Vec::new();
    for g in raw.game.into_iter().chain(raw.editions) {
        let g = g.trim().to_ascii_lowercase();
        if KNOWN_GAMES.contains(&g.as_str()) {
            if !editions.contains(&g) {
                editions.push(g);
            }
        } else {
            warnings.push(warn("info", "unknown-edition", format!("The package names a game or edition ModForge does not know (\"{}\"). It was ignored.", clean(&g, 40))));
        }
    }
    let mut requires = Vec::new();
    for r in raw.requires.into_iter().take(50) {
        let name = clean(&r.name, 80);
        if !name.is_empty() {
            requires.push(Requirement { name, min_version: r.min_version.map(|v| clean(&v, 40)).filter(|v| !v.is_empty()), optional: r.optional, note: clean(&r.note, 200) });
        }
    }
    Some(Manifest {
        name, version,
        author: clean(&raw.author.unwrap_or_default(), 120),
        description: clean(&raw.description.unwrap_or_default(), 2000),
        instructions: clean(&raw.instructions.unwrap_or_default(), 4000),
        source: clean(&raw.source.unwrap_or_default(), 300),
        editions, requires,
    })
}

// ------------------------------------------------------------------ sources

struct Planned {
    /// (index into the source, safe relative path, uncompressed size)
    items: Vec<(usize, String, u64)>,
    manifest_idx: Option<usize>,
    warnings: Vec<Warning>,
    layout_note: Option<String>,
}

fn plan_from_names(names: Vec<(usize, String, u64, u64)>, limits: &Limits) -> Result<Planned> {
    // names: (index, raw name, size, compressed size); directories already removed.
    if names.len() > limits.max_entries {
        return Err(Error::Blocked(format!("That package has more than {} files", limits.max_entries)));
    }
    let mut warnings = Vec::new();
    let mut items: Vec<(usize, String, u64)> = Vec::new();
    let mut manifest_idx = None;
    let mut seen: HashSet<String> = HashSet::new();
    let mut total: u64 = 0;
    for (idx, raw, size, csize) in names {
        let rel = safe_rel(&raw, limits.max_path_len).map_err(|e| Error::Blocked(format!("Unsafe package: {e}.")))?;
        if size > limits.max_file_bytes {
            return Err(Error::Blocked(format!("Unsafe package: {rel} is larger than {} bytes.", limits.max_file_bytes)));
        }
        if size > limits.ratio_floor && csize > 0 && size / csize > limits.max_ratio {
            return Err(Error::Blocked(format!("Unsafe package: {rel} expands more than {}x, which looks like a decompression bomb.", limits.max_ratio)));
        }
        total = total.saturating_add(size);
        if total > limits.max_total_bytes {
            return Err(Error::Blocked(format!("Unsafe package: it would extract to more than {} bytes.", limits.max_total_bytes)));
        }
        if !seen.insert(rel.to_ascii_lowercase()) {
            return Err(Error::Blocked(format!("Unsafe package: {rel} appears more than once (names that differ only by case collide on Windows).")));
        }
        if !rel.contains('/') && rel.eq_ignore_ascii_case(MANIFEST_NAME) {
            manifest_idx = Some(idx);
            continue;
        }
        items.push((idx, rel, size));
    }
    // A single top-level "mods" folder is the install root itself, so drop it.
    let mut layout_note = None;
    if !items.is_empty() && items.iter().all(|(_, r, _)| r.len() > 5 && r[..5].eq_ignore_ascii_case("mods/")) {
        for it in items.iter_mut() {
            it.1 = it.1[5..].to_string();
        }
        layout_note = Some("The package has everything inside a top-level \"mods\" folder. ModForge installs relative to the game's mods folder, so that folder name was dropped.".to_string());
    }
    let dup = items.iter().filter(|(_, r, _)| r.eq_ignore_ascii_case("mods")).count();
    if dup > 0 {
        warnings.push(warn("info", "layout", "A file named \"mods\" sits at the package root."));
    }
    Ok(Planned { items, manifest_idx, warnings, layout_note })
}

fn blake3_file(p: &Path) -> Result<String> {
    let mut f = File::open(p).map_err(|e| Error::Io { context: format!("Could not open {}", p.display()), source: e })?;
    let mut h = blake3::Hasher::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).map_err(|e| Error::Other(format!("Could not read the package: {e}")))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().to_hex().to_string())
}

enum Source {
    Zip(PathBuf),
    Folder(PathBuf),
    File(PathBuf),
}

fn classify_source(p: &Path) -> Result<Source> {
    mf_core::safety::require_clean_absolute(p, "The mod")?;
    let meta = std::fs::symlink_metadata(p).map_err(|_| Error::NotFound("That file or folder does not exist".into()))?;
    if meta.file_type().is_symlink() {
        return Err(Error::Blocked("That is a link, not a file or folder. Choose the real one.".into()));
    }
    if meta.is_dir() {
        return Ok(Source::Folder(p.to_path_buf()));
    }
    let e = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    match e.as_str() {
        "zip" => Ok(Source::Zip(p.to_path_buf())),
        e @ ("rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "cab" | "iso") => Err(Error::Blocked(format!("Unsupported package type .{e}. ModForge reads .zip files and folders. Extract it yourself and import the folder."))),
        _ => Ok(Source::File(p.to_path_buf())),
    }
}

fn open_zip(p: &Path) -> Result<zip::ZipArchive<File>> {
    let f = File::open(p).map_err(|e| Error::Io { context: format!("Could not open {}", p.display()), source: e })?;
    zip::ZipArchive::new(f).map_err(|e| Error::Blocked(format!("That does not look like a valid zip file ({e}).")))
}

fn zip_names(a: &mut zip::ZipArchive<File>, limits: &Limits) -> Result<Vec<(usize, String, u64, u64)>> {
    if a.len() > limits.max_entries.saturating_mul(2) {
        return Err(Error::Blocked(format!("That package has more than {} entries", limits.max_entries)));
    }
    let mut v = Vec::new();
    for i in 0..a.len() {
        let e = a.by_index_raw(i).map_err(|e| Error::Blocked(format!("Unsafe package: an entry could not be read ({e}).")))?;
        if e.is_dir() {
            // Directory entries still need a safe name, but carry no data.
            safe_rel(e.name().trim_end_matches('/'), limits.max_path_len).map_err(|m| Error::Blocked(format!("Unsafe package: {m}.")))?;
            continue;
        }
        if e.encrypted() {
            return Err(Error::Blocked(format!("{} is password protected, which ModForge cannot inspect. It was not imported.", e.name())));
        }
        if let Some(mode) = e.unix_mode() {
            if mode & 0o170000 == 0o120000 {
                return Err(Error::Blocked(format!("Unsafe package: {} is a symbolic link.", e.name())));
            }
        }
        v.push((i, e.name().to_string(), e.size(), e.compressed_size()));
    }
    Ok(v)
}

fn folder_names(root: &Path, limits: &Limits, warnings: &mut Vec<Warning>) -> Result<Vec<(usize, String, u64, u64)>> {
    let mut v = Vec::new();
    let mut skipped = 0;
    for (i, e) in WalkDir::new(root).follow_links(false).sort_by_file_name().into_iter().enumerate() {
        let e = e.map_err(|e| Error::Other(format!("Could not read the mod folder: {e}")))?;
        if e.file_type().is_symlink() {
            skipped += 1;
            continue;
        }
        if !e.file_type().is_file() {
            continue;
        }
        let rel = e.path().strip_prefix(root).map(|r| r.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")).unwrap_or_default();
        let size = e.metadata().map(|m| m.len()).unwrap_or(0);
        v.push((i, rel, size, size));
        if v.len() > limits.max_entries {
            return Err(Error::Blocked(format!("That mod has more than {} files", limits.max_entries)));
        }
    }
    if skipped > 0 {
        warnings.push(warn("warn", "links-skipped", format!("{skipped} link(s) in the folder were skipped. ModForge never follows links.")));
    }
    Ok(v)
}

/// Read-only look inside a package. Never extracts and never trusts its metadata.
pub fn inspect(source: &Path, limits: &Limits) -> Result<PackageReport> {
    let src = classify_source(source)?;
    let file_name = source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut warnings = Vec::new();
    let (kind, planned, hash, manifest_bytes): (&'static str, Planned, String, Option<Vec<u8>>) = match &src {
        Source::Zip(p) => {
            let mut a = open_zip(p)?;
            let names = zip_names(&mut a, limits)?;
            let pl = plan_from_names(names, limits)?;
            let mb = match pl.manifest_idx {
                Some(i) => {
                    let mut e = a.by_index(i).map_err(|e| Error::Blocked(format!("modforge.json could not be read ({e}).")))?;
                    let mut b = Vec::new();
                    (&mut e).take(64 * 1024 + 1).read_to_end(&mut b).ok();
                    Some(b)
                }
                None => None,
            };
            ("zip", pl, blake3_file(p)?, mb)
        }
        Source::Folder(p) => {
            let names = folder_names(p, limits, &mut warnings)?;
            let pl = plan_from_names(names, limits)?;
            let mb = pl.manifest_idx.and_then(|_| std::fs::read(p.join(MANIFEST_NAME)).ok().or_else(|| find_manifest(p)));
            ("folder", pl, String::new(), mb)
        }
        Source::File(p) => {
            let size = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
            let pl = plan_from_names(vec![(0, file_name.clone(), size, size)], limits)?;
            ("file", pl, blake3_file(p)?, None)
        }
    };
    warnings.extend(planned.warnings);
    if planned.items.is_empty() {
        return Err(Error::Blocked("That package contains no files".into()));
    }
    let manifest = manifest_bytes.and_then(|b| parse_manifest(&b, &mut warnings));
    let mut executables = Vec::new();
    for (_, rel, _) in &planned.items {
        classify(rel, &mut warnings, &mut executables);
    }
    let files: Vec<Entry> = planned.items.iter().map(|(_, r, s)| Entry { rel: r.clone(), size: *s }).collect();
    Ok(PackageReport {
        kind, file_name, file_count: files.len(), total_bytes: files.iter().map(|f| f.size).sum(), files, manifest, warnings,
        executables, layout_note: planned.layout_note, package_blake3: hash,
    })
}

fn find_manifest(root: &Path) -> Option<Vec<u8>> {
    std::fs::read_dir(root).ok()?.flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(MANIFEST_NAME)).and_then(|e| std::fs::read(e.path()).ok())
}

/// Safely place the package contents in `staging` (an empty folder ModForge owns).
/// Writes a normalised `modforge.json` with only the name and version, which the library import reads.
pub fn materialise(source: &Path, staging: &Path, default_name: &str, limits: &Limits) -> Result<PackageReport> {
    let report = inspect(source, limits)?; // validates everything first
    let src = classify_source(source)?;
    std::fs::create_dir_all(staging).map_err(|e| Error::Io { context: "Could not create the staging folder".into(), source: e })?;
    let mut written: u64 = 0;
    let put = |rel: &str, reader: &mut dyn Read, expect: u64, written: &mut u64| -> Result<()> {
        let dest = mf_backup::util::safe_join(staging, rel)?;
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| Error::Io { context: format!("Could not create {}", parent.display()), source: e })?;
        }
        let mut out = std::fs::OpenOptions::new().write(true).create_new(true).open(&dest)
            .map_err(|e| Error::Io { context: format!("Could not write {}", dest.display()), source: e })?;
        let mut buf = vec![0u8; 1 << 16];
        let mut n_total: u64 = 0;
        loop {
            let n = reader.read(&mut buf).map_err(|e| Error::Other(format!("Could not read {rel} from the package: {e}")))?;
            if n == 0 {
                break;
            }
            n_total += n as u64;
            *written += n as u64;
            // Count what is really written, whatever the header claimed.
            if n_total > limits.max_file_bytes || *written > limits.max_total_bytes || n_total > expect {
                return Err(Error::Blocked(format!("Unsafe package: {rel} is larger than its header says.")));
            }
            out.write_all(&buf[..n]).map_err(|e| Error::Other(format!("Could not write {rel}: {e}")))?;
        }
        if n_total != expect {
            return Err(Error::Blocked(format!("Unsafe package: {rel} is smaller than its header says.")));
        }
        Ok(())
    };
    match src {
        Source::Zip(p) => {
            let mut a = open_zip(&p)?;
            let names = zip_names(&mut a, limits)?;
            let pl = plan_from_names(names, limits)?;
            for (idx, rel, size) in &pl.items {
                let mut e = a.by_index(*idx).map_err(|e| Error::Blocked(format!("Unsafe package: {rel} could not be read ({e}).")))?;
                put(rel, &mut e, *size, &mut written)?;
            }
        }
        Source::Folder(p) => {
            let names = folder_names(&p, limits, &mut Vec::new())?;
            let pl = plan_from_names(names.clone(), limits)?;
            let by_idx: std::collections::HashMap<usize, &String> = names.iter().map(|(i, r, _, _)| (*i, r)).collect();
            for (idx, rel, size) in &pl.items {
                let orig = by_idx.get(idx).map(|r| r.as_str()).unwrap_or(rel.as_str());
                let mut f = File::open(mf_backup::util::safe_join(&p, orig)?).map_err(|e| Error::Io { context: format!("Could not read {orig}"), source: e })?;
                put(rel, &mut f, *size, &mut written)?;
            }
        }
        Source::File(p) => {
            let mut f = File::open(&p).map_err(|e| Error::Io { context: format!("Could not read {}", p.display()), source: e })?;
            let size = f.metadata().map(|m| m.len()).unwrap_or(0);
            put(&report.files[0].rel, &mut f, size, &mut written)?;
        }
    }
    let name = report.manifest.as_ref().and_then(|m| m.name.clone()).unwrap_or_else(|| clean(default_name, 80));
    let meta = serde_json::json!({ "name": name, "version": report.manifest.as_ref().and_then(|m| m.version.clone()) });
    std::fs::write(staging.join(MANIFEST_NAME), meta.to_string()).map_err(|e| Error::Other(format!("Could not write the staging manifest: {e}")))?;
    Ok(report)
}
