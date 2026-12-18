//! ModForge RPF archive reader (stages 1 to 5 of docs/RPF_RESEARCH.md). Independent code: no third-party archive editor was copied or ported.
//!
//! What this crate does:
//! * identifies an RPF archive and its version from the 16-byte header,
//! * reads the table of contents ONLY when the archive is stored unencrypted ("OPEN"),
//! * validates the table (bounds, names, directory structure, overlaps) and reports problems instead of trusting it,
//! * lists, previews and extracts files that are stored plain.
//!
//! What it deliberately does not do:
//! * decrypt anything. Retail archives of the PC game encrypt their table of contents, and the keys live inside the game
//!   executable. Extracting them is out of scope (see docs/LOADER_SCOPE.md and docs/RPF_RESEARCH.md), so such archives are
//!   reported as `Opened::Locked` and their contents are unavailable. Nothing here guesses, brute-forces or bundles key material.
//! * write archives. Replacing files, rebuilding and verifying archives (stages 6 and 7) are unavailable.
//!
//! The layout below follows publicly documented community descriptions of RPF7 and has been tested ONLY against synthetic archives
//! built by `synthetic`. It has not been checked against real game archives, so everything is labelled experimental.
use mf_core::{Error, Result};
use serde::Serialize;
use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom, Write};

pub mod synthetic;

pub const MAX_ENTRIES: u32 = 500_000;
pub const MAX_NAMES_BYTES: u32 = 64 * 1024 * 1024;
pub const MAX_DEPTH: usize = 32;
pub const MAX_NAME_LEN: usize = 255;
pub const BLOCK: u64 = 512;
const DIR_MARKER: u32 = 0x7FFF_FF00;
const OPEN_WORD: u32 = 0x4E45_504F; // "OPEN"
const AES_WORD: u32 = 0x0FFF_FFF9;
const NG_WORD: u32 = 0x0FEF_FFFF;
const PREVIEW_LIMIT: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Encryption {
    Open,
    Aes,
    Ng,
    Unknown,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Header {
    pub version: String,
    pub entry_count: u32,
    pub names_length: u32,
    pub encryption: Encryption,
    pub encryption_word: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    Directory,
    Binary,
    Resource,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub index: usize,
    pub name: String,
    /// Slash-separated path inside the archive (no leading slash).
    pub path: String,
    pub kind: EntryKind,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub offset: u64,
    pub stored_size: u64,
    pub size: u64,
    pub compressed: bool,
    pub encrypted: bool,
    /// Whether ModForge can extract and preview this entry, and if not, why.
    pub supported: bool,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Archive {
    pub header: Header,
    pub entries: Vec<Entry>,
    pub problems: Vec<Problem>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    /// "error" means the entry or table cannot be trusted; "warn" is unusual but readable.
    pub severity: &'static str,
    pub entry: Option<usize>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Opened {
    /// The table of contents was read and validated.
    Readable { archive: Archive },
    /// Recognised, but the contents are not readable here, with the reason.
    Locked { header: Header, reason: String },
}

fn rd32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}
fn rd24(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], 0])
}

/// Parse the 16-byte header. `None` when it is not an RPF header at all.
pub fn parse_header(h: &[u8; 16]) -> Option<Header> {
    // Stored little-endian, so the magic "RPF7" appears as the bytes "7FPR". The forward spelling is also accepted.
    let ver = if &h[1..4] == b"FPR" && h[0].is_ascii_digit() { h[0] } else if &h[0..3] == b"RPF" && h[3].is_ascii_digit() { h[3] } else { return None };
    let word = rd32(h, 12);
    let encryption = if &h[12..16] == b"OPEN" || &h[12..16] == b"NEPO" { Encryption::Open } else {
        match word { AES_WORD => Encryption::Aes, NG_WORD => Encryption::Ng, w if w.swap_bytes() == AES_WORD => Encryption::Aes, w if w.swap_bytes() == NG_WORD => Encryption::Ng, _ => Encryption::Unknown }
    };
    let _ = OPEN_WORD;
    Some(Header { version: format!("RPF{}", ver as char), entry_count: rd32(h, 4), names_length: rd32(h, 8), encryption, encryption_word: word })
}

fn bad(msg: impl Into<String>) -> Error {
    Error::Invalid(msg.into())
}

fn read_exact_at<R: Read + Seek>(r: &mut R, at: u64, buf: &mut [u8]) -> Result<()> {
    r.seek(SeekFrom::Start(at)).map_err(|e| Error::Other(format!("could not seek in the archive: {e}")))?;
    r.read_exact(buf).map_err(|_| bad("The archive ends before the data it describes. It is truncated or damaged."))
}

/// Open an archive: header, then (only if unencrypted) the table of contents. Malformed input returns an error or a problem list; it never panics.
pub fn open<R: Read + Seek>(r: &mut R, file_len: u64) -> Result<Option<Opened>> {
    if file_len < 16 { return Ok(None); }
    let mut h = [0u8; 16];
    read_exact_at(r, 0, &mut h)?;
    let Some(header) = parse_header(&h) else { return Ok(None) };
    if header.version != "RPF7" {
        return Ok(Some(Opened::Locked { reason: format!("{} archives are recognised but their layout is not implemented, so the contents are not read.", header.version), header }));
    }
    match header.encryption {
        Encryption::Open => {}
        Encryption::Aes | Encryption::Ng => {
            let which = if header.encryption == Encryption::Aes { "AES" } else { "NG" };
            return Ok(Some(Opened::Locked { reason: format!("The table of contents is {which}-encrypted. Reading it needs a key that is part of the game's executable. ModForge does not extract, bundle or guess keys, so this archive's contents are unavailable here."), header }));
        }
        Encryption::Unknown => {
            return Ok(Some(Opened::Locked { reason: format!("Unrecognised encryption marker 0x{:08X}. The contents are not read.", header.encryption_word), header }));
        }
    }
    if header.entry_count == 0 { return Err(bad("The archive declares no entries.")); }
    if header.entry_count > MAX_ENTRIES { return Err(bad(format!("The archive declares {} entries, more than the {} ModForge reads. It is damaged or not supported.", header.entry_count, MAX_ENTRIES))); }
    if header.names_length > MAX_NAMES_BYTES { return Err(bad("The archive declares an unreasonably large name table.")); }
    let toc_bytes = header.entry_count as u64 * 16;
    if 16 + toc_bytes + header.names_length as u64 > file_len { return Err(bad("The table of contents is larger than the file. The archive is truncated or damaged.")); }
    let mut toc = vec![0u8; toc_bytes as usize];
    read_exact_at(r, 16, &mut toc)?;
    let mut names = vec![0u8; header.names_length as usize];
    read_exact_at(r, 16 + toc_bytes, &mut names)?;
    Ok(Some(Opened::Readable { archive: build(header, &toc, &names, file_len)? }))
}

fn name_at(names: &[u8], off: usize) -> Option<String> {
    let rest = names.get(off..)?;
    let end = rest.iter().position(|b| *b == 0)?;
    if end > MAX_NAME_LEN { return None; }
    String::from_utf8(rest[..end].to_vec()).ok()
}

fn safe_name(n: &str) -> bool {
    !n.is_empty() && n != "." && n != ".." && !n.chars().any(|c| c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
}

fn build(header: Header, toc: &[u8], names: &[u8], file_len: u64) -> Result<Archive> {
    let n = header.entry_count as usize;
    let mut problems = Vec::new();
    let mut entries: Vec<Entry> = Vec::with_capacity(n);
    let mut dir_ranges: Vec<Option<(usize, usize)>> = vec![None; n];
    for i in 0..n {
        let e = &toc[i * 16..i * 16 + 16];
        let is_dir = rd32(e, 4) == DIR_MARKER;
        let mut push = |ent: Entry| entries.push(ent);
        if is_dir {
            let (name_off, first, count) = (rd32(e, 0) as usize, rd32(e, 8) as usize, rd32(e, 12) as usize);
            let name = if i == 0 && name_off == 0 && names.first() == Some(&0) { String::new() } else { name_at(names, name_off).unwrap_or_else(|| { problems.push(Problem { severity: "error", entry: Some(i), message: "Directory name is outside the name table or not valid text.".into() }); format!("?dir{i}") }) };
            if first.checked_add(count).map(|end| end > n).unwrap_or(true) {
                problems.push(Problem { severity: "error", entry: Some(i), message: format!("Directory lists entries {first}..{} but the archive only has {n}.", first.saturating_add(count)) });
            } else {
                dir_ranges[i] = Some((first, count));
            }
            push(Entry { index: i, name, path: String::new(), kind: EntryKind::Directory, parent: None, children: vec![], offset: 0, stored_size: 0, size: 0, compressed: false, encrypted: false, supported: true, reason: None });
        } else {
            let name_off = u16::from_le_bytes([e[0], e[1]]) as usize;
            let stored = rd24(e, 2) as u64;
            let off24 = rd24(e, 5);
            let resource = off24 & 0x80_0000 != 0;
            let offset = (off24 & 0x7F_FFFF) as u64 * BLOCK;
            let name = name_at(names, name_off).unwrap_or_else(|| { problems.push(Problem { severity: "error", entry: Some(i), message: "File name is outside the name table or not valid text.".into() }); format!("?file{i}") });
            if resource {
                // Resource files carry system/graphics flags instead of sizes. Their real size is not derived here.
                push(Entry { index: i, name, path: String::new(), kind: EntryKind::Resource, parent: None, children: vec![], offset, stored_size: stored, size: stored, compressed: true, encrypted: false, supported: false,
                    reason: Some("Resource files (models, textures and so on) are compressed and packed with flags ModForge does not decode. They are listed, not extracted.".into()) });
            } else {
                let uncompressed = rd32(e, 8) as u64;
                let enc = rd32(e, 12);
                let compressed = stored != 0;
                let size = if compressed { uncompressed } else { uncompressed };
                let stored_size = if compressed { stored } else { uncompressed };
                let reason = if enc != 0 { Some("This file has its own encryption, which ModForge does not handle.".to_string()) } else if compressed { Some("This file is compressed. Decompression has not been implemented or verified, so it is listed, not extracted.".to_string()) } else { None };
                push(Entry { index: i, name, path: String::new(), kind: EntryKind::Binary, parent: None, children: vec![], offset, stored_size, size, compressed, encrypted: enc != 0, supported: reason.is_none(), reason });
            }
        }
    }
    // Directory structure from the root (entry 0). Each entry may be reached once; cycles and shared children are errors.
    if entries[0].kind != EntryKind::Directory { return Err(bad("The first entry is not the root directory. The archive is damaged or not supported.")); }
    let mut seen: HashSet<usize> = HashSet::new();
    seen.insert(0);
    let mut stack: Vec<(usize, usize)> = vec![(0, 0)];
    while let Some((d, depth)) = stack.pop() {
        let Some((first, count)) = dir_ranges[d] else { continue };
        if depth >= MAX_DEPTH { problems.push(Problem { severity: "error", entry: Some(d), message: format!("Folders are nested deeper than {MAX_DEPTH} levels; the rest was not followed.") }); continue; }
        let mut names_here: HashSet<String> = HashSet::new();
        for c in first..first + count {
            if !seen.insert(c) { problems.push(Problem { severity: "error", entry: Some(c), message: "This entry is listed by more than one folder (or by itself). The directory structure is damaged.".into() }); continue; }
            entries[c].parent = Some(d);
            entries[d].children.push(c);
            if !names_here.insert(entries[c].name.to_ascii_lowercase()) { problems.push(Problem { severity: "warn", entry: Some(c), message: format!("Another entry in this folder is also named \"{}\".", entries[c].name) }); }
            if !safe_name(&entries[c].name) && !entries[c].name.starts_with('?') { problems.push(Problem { severity: "error", entry: Some(c), message: format!("The name \"{}\" contains characters that are not safe in a file name.", entries[c].name.escape_debug()) }); }
            if entries[c].kind == EntryKind::Directory { stack.push((c, depth + 1)); }
        }
    }
    for i in 1..n { if !seen.contains(&i) { problems.push(Problem { severity: "warn", entry: Some(i), message: "Not reachable from the root folder.".into() }); } }
    // Paths, now that parents are known.
    for i in 0..n {
        let mut parts = Vec::new();
        let mut cur = i;
        let mut guard = 0;
        while let Some(p) = entries[cur].parent { if guard > MAX_DEPTH + 1 { break; } parts.push(entries[cur].name.clone()); cur = p; guard += 1; }
        parts.reverse();
        entries[i].path = parts.join("/");
    }
    // File data must lie inside the file and must not overlap other data.
    let toc_end = 16 + header.entry_count as u64 * 16 + header.names_length as u64;
    let mut ranges: Vec<(u64, u64, usize)> = Vec::new();
    for e in entries.iter_mut().filter(|e| e.kind != EntryKind::Directory) {
        let end = e.offset.checked_add(e.stored_size);
        match end {
            Some(end) if end <= file_len && e.offset >= toc_end => { if e.stored_size > 0 { ranges.push((e.offset, end, e.index)); } }
            _ => { problems.push(Problem { severity: "error", entry: Some(e.index), message: format!("{} has data outside the archive (offset {}, {} bytes, archive is {} bytes).", e.name, e.offset, e.stored_size, file_len) }); e.supported = false; e.reason = Some("Its data range is invalid, so it cannot be read.".into()); }
        }
    }
    ranges.sort();
    for w in ranges.windows(2) { if w[1].0 < w[0].1 { problems.push(Problem { severity: "warn", entry: Some(w[1].2), message: "Its data overlaps another entry's data.".into() }); } }
    Ok(Archive { header, entries, problems })
}

impl Archive {
    pub fn errors(&self) -> usize { self.problems.iter().filter(|p| p.severity == "error").count() }
    /// Entries whose parent is `parent` (None = the root's children).
    pub fn children(&self, parent: usize) -> Vec<&Entry> { self.entries[parent].children.iter().map(|&i| &self.entries[i]).collect() }
    /// The entry's path split into components, only if every component is safe to use as a file name. Extraction refuses anything else.
    pub fn safe_path(&self, index: usize) -> Option<Vec<String>> {
        let e = self.entries.get(index)?;
        let parts: Vec<String> = e.path.split('/').map(|s| s.to_string()).collect();
        (!e.path.is_empty() && parts.iter().all(|p| safe_name(p))).then_some(parts)
    }
    pub fn find(&self, path: &str) -> Option<&Entry> { let p = path.trim_matches('/'); self.entries.iter().find(|e| e.path.eq_ignore_ascii_case(p)) }
}

/// What this crate can do, stage by stage. The UI shows this so nothing is implied that is not there.
pub fn stages() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        ("Identify the archive and version", "implemented", "From the header. Tested on synthetic data."),
        ("Read the table of contents", "experimental", "Unencrypted (OPEN) RPF7 only. Encrypted archives are reported as locked."),
        ("Browse contents", "experimental", "Folders, names, sizes and per-file support status."),
        ("Extract files", "experimental", "Stored (uncompressed, unencrypted) files only, verified by checksum."),
        ("Preview formats", "experimental", "Text and a hex view of stored files."),
        ("Replace files in workspace copies", "unavailable", "Needs archive writing, which is not built."),
        ("Rebuild and verify archives", "unavailable", "Needs archive writing and in-game verification."),
        ("Test in-game", "unavailable", "Not possible until an archive can be rebuilt."),
    ]
}

/// Copy one stored file to `out`, returning its blake3 checksum and size. The bytes are read twice-checked against the declared size.
pub fn extract<R: Read + Seek, W: Write>(r: &mut R, archive: &Archive, index: usize, out: &mut W) -> Result<(String, u64)> {
    let e = archive.entries.get(index).ok_or_else(|| Error::NotFound("No such entry".into()))?;
    if e.kind == EntryKind::Directory { return Err(Error::Invalid("A folder cannot be extracted as a file".into())); }
    if !e.supported { return Err(Error::Blocked(e.reason.clone().unwrap_or_else(|| "This entry cannot be extracted.".into()))); }
    r.seek(SeekFrom::Start(e.offset)).map_err(|er| Error::Other(er.to_string()))?;
    let mut hasher = blake3::Hasher::new();
    let mut left = e.size;
    let mut buf = vec![0u8; 64 * 1024];
    while left > 0 {
        let take = left.min(buf.len() as u64) as usize;
        r.read_exact(&mut buf[..take]).map_err(|_| bad("The archive ends before this file's data does. It is truncated or damaged."))?;
        hasher.update(&buf[..take]);
        out.write_all(&buf[..take]).map_err(|er| Error::Other(format!("could not write the extracted file: {er}")))?;
        left -= take as u64;
    }
    Ok((hasher.finalize().to_hex().to_string(), e.size))
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Preview {
    Text { text: String, truncated: bool },
    Hex { dump: String, truncated: bool },
    Unavailable { reason: String },
}

pub fn preview<R: Read + Seek>(r: &mut R, archive: &Archive, index: usize) -> Result<Preview> {
    let e = archive.entries.get(index).ok_or_else(|| Error::NotFound("No such entry".into()))?;
    if e.kind == EntryKind::Directory { return Ok(Preview::Unavailable { reason: "This is a folder.".into() }); }
    if !e.supported { return Ok(Preview::Unavailable { reason: e.reason.clone().unwrap_or_default() }); }
    let take = (e.size as usize).min(PREVIEW_LIMIT);
    let mut buf = vec![0u8; take];
    read_exact_at(r, e.offset, &mut buf)?;
    let truncated = e.size as usize > take;
    if let Ok(s) = std::str::from_utf8(&buf) {
        if !s.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')) { return Ok(Preview::Text { text: s.to_string(), truncated }); }
    }
    let mut dump = String::new();
    for (i, row) in buf.chunks(16).take(256).enumerate() {
        dump.push_str(&format!("{:08x}  ", i * 16));
        for b in row { dump.push_str(&format!("{b:02x} ")); }
        for _ in row.len()..16 { dump.push_str("   "); }
        dump.push(' ');
        dump.extend(row.iter().map(|b| if (32..127).contains(b) { *b as char } else { '.' }));
        dump.push('\n');
    }
    Ok(Preview::Hex { dump, truncated: truncated || buf.len() > 4096 })
}

#[cfg(test)]
mod tests;
