//! Read-only listing of the entries in a `.zip` inside the game folder. Nothing is extracted or written.
//! Only ZIP is supported. RPF contents are NOT read (see `rpf.rs`: header only), and no other archive format is claimed.
use mf_core::{Error, Result};
use serde::Serialize;
use std::io::Read;
use std::path::Path;

pub const MAX_LISTED: usize = 2000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveEntry {
    pub name: String,
    pub size: u64,
    pub compressed: u64,
    pub is_dir: bool,
    pub encrypted: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveListing {
    pub kind: &'static str,
    pub entries: Vec<ArchiveEntry>,
    pub total_entries: usize,
    pub total_bytes: u64,
    pub encrypted: usize,
    pub truncated: bool,
    pub note: &'static str,
}

/// True when the file starts with a ZIP signature (local header, empty archive or spanned marker).
pub fn looks_like_zip(path: &Path) -> bool {
    let mut b = [0u8; 4];
    std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut b)).is_ok() && matches!(&b, b"PK\x03\x04" | b"PK\x05\x06" | b"PK\x07\x08")
}

pub fn list_zip(path: &Path) -> Result<ArchiveListing> {
    if !looks_like_zip(path) {
        return Err(Error::Blocked("This file does not start like a ZIP archive, so ModForge will not try to list it.".into()));
    }
    let f = std::fs::File::open(path).map_err(|e| Error::Io { context: format!("Could not open {}", path.display()), source: e })?;
    let mut a = zip::ZipArchive::new(f).map_err(|e| Error::Blocked(format!("The archive could not be read ({e}).")))?;
    let total_entries = a.len();
    let (mut entries, mut total_bytes, mut encrypted) = (Vec::new(), 0u64, 0usize);
    for i in 0..total_entries {
        let e = match a.by_index_raw(i) { Ok(e) => e, Err(_) => continue };
        total_bytes = total_bytes.saturating_add(e.size());
        if e.encrypted() { encrypted += 1; }
        if entries.len() < MAX_LISTED {
            entries.push(ArchiveEntry { name: e.name().to_string(), size: e.size(), compressed: e.compressed_size(), is_dir: e.is_dir(), encrypted: e.encrypted() });
        }
    }
    Ok(ArchiveListing {
        kind: "zip", truncated: total_entries > entries.len(), entries, total_entries, total_bytes, encrypted,
        note: "Read-only list of names and sizes taken from the archive's directory. Nothing was extracted.",
    })
}
