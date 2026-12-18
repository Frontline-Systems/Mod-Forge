//! Game-specific knowledge lives only here. Each adapter reads a bounded header,
//! never the whole file into memory, and never writes.
use crate::model::*;
use mf_core::{Error, IoContext, Result};
use std::io::Read;
use std::path::Path;

pub trait SaveAdapter: Send + Sync {
    fn id(&self) -> &'static str;
    fn game_id(&self) -> &'static str;
    fn game_name(&self) -> &'static str;
    fn platform(&self) -> Platform;
    /// Is this file name one this adapter looks at?
    fn accepts_name(&self, name: &str) -> bool;
    fn inspect(&self, path: &Path) -> Result<Inspection>;
    fn features(&self) -> Vec<Feature>;
}

pub const MAX_SAVE_BYTES: u64 = 256 * 1024 * 1024;

fn read_head(path: &Path, n: usize) -> Result<(Vec<u8>, u64)> {
    let meta = std::fs::metadata(path).ctx(|| format!("Could not read {}", path.display()))?;
    if !meta.is_file() {
        return Err(Error::Invalid("Save Studio only reads files".into()));
    }
    let mut f = std::fs::File::open(path).ctx(|| format!("Could not open {}", path.display()))?;
    let mut buf = vec![0u8; n.min(meta.len() as usize)];
    f.read_exact(&mut buf).ctx(|| format!("Could not read {}", path.display()))?;
    Ok((buf, meta.len()))
}

fn name_of(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// `SGTA5####` style: fixed prefix then exactly four digits. Returns the zero-based slot index.
fn slot_index(name: &str, prefix: &str) -> Option<u32> {
    let up = name.to_ascii_uppercase();
    let rest = up.strip_prefix(prefix)?;
    (rest.len() == 4 && rest.bytes().all(|b| b.is_ascii_digit())).then(|| rest.parse().ok()).flatten()
}

fn file_sections(path: &Path, size: u64, slot: Option<u32>) -> Vec<Section> {
    let mut v = vec![Section::new("file", "File name", DataStatus::Readable, Some(name_of(path)), None)];
    if let Some(n) = slot {
        let note = (n == 15).then_some("Slot 16 is the autosave, per Rockstar-community documentation.");
        v.push(Section::new("file", "Slot", DataStatus::Readable, Some(format!("{}", n + 1)), note));
    }
    v.push(Section::new("file", "Size", DataStatus::Readable, Some(format!("{size} bytes")), None));
    v
}

// ---------------------------------------------------------------------------------------------
// GTA V on PC (Legacy and Enhanced are separate adapters; their saves are never treated alike)
// ---------------------------------------------------------------------------------------------

/// Layout as reported by third parties (not by Rockstar), to be confirmed on real files.
const GTA_HEADER_LEN: usize = 0x108;
const GTA_TITLE_OFF: usize = 0x004;
const GTA_TITLE_BYTES: usize = 256;
const GTA_HASH_OFF: usize = 0x104;

pub struct GtaVPc {
    pub enhanced: bool,
}

/// Jenkins one-at-a-time hash with a seed, used for the header's title hash. Public algorithm; this is our own implementation.
pub(crate) fn joaat_seeded(data: &[u8], seed: u32) -> u32 {
    let mut h = seed;
    for &b in data {
        h = h.wrapping_add(b as i8 as i32 as u32);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}
/// Seed observed to reproduce the stored value on 2 real GTA V Legacy PC saves (see docs/SAVE_FORMAT_RESEARCH.md).
pub(crate) const GTA_TITLE_HASH_SEED: u32 = 0x009D_BEE6;

fn decode_title(bytes: &[u8]) -> Option<String> {
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&u| u != 0).collect();
    let s = String::from_utf16(&units).ok()?;
    (!s.chars().any(|c| c.is_control())).then_some(s)
}

impl SaveAdapter for GtaVPc {
    fn id(&self) -> &'static str {
        if self.enhanced { "gta5-enhanced-pc" } else { "gta5-legacy-pc" }
    }
    fn game_id(&self) -> &'static str {
        if self.enhanced { "gta5-enhanced" } else { "gta5-legacy" }
    }
    fn game_name(&self) -> &'static str {
        if self.enhanced { "Grand Theft Auto V Enhanced" } else { "Grand Theft Auto V Legacy" }
    }
    fn platform(&self) -> Platform {
        Platform::Pc
    }
    fn accepts_name(&self, name: &str) -> bool {
        slot_index(name, "SGTA5").is_some()
    }
    fn inspect(&self, path: &Path) -> Result<Inspection> {
        let name = name_of(path);
        let slot = slot_index(&name, "SGTA5");
        let (head, size) = read_head(path, GTA_HEADER_LEN)?;
        let mut sections = file_sections(path, size, slot);
        let mk = |identified, reason: &str, sections| Inspection {
            adapter_id: self.id().into(), game_id: self.game_id().into(), game_name: self.game_name().into(),
            platform: Platform::Pc, identified, reason: reason.into(), sections,
        };
        if slot.is_none() {
            return Ok(mk(Identified::NoMatch, "The file name is not SGTA5 followed by four digits.", sections));
        }
        if head.len() < GTA_HEADER_LEN {
            return Ok(mk(Identified::NoMatch, "The file is shorter than the 264-byte header reported for this format.", sections));
        }
        // Two real PC saves both start 00 00 00 01, i.e. 1 when read big-endian (read little-endian it would be 16,777,216).
        let version = u32::from_be_bytes(head[0..4].try_into().unwrap());
        let hash = u32::from_be_bytes(head[GTA_HASH_OFF..GTA_HASH_OFF + 4].try_into().unwrap());
        let hash_ok = hash == joaat_seeded(&head[GTA_TITLE_OFF..GTA_TITLE_OFF + GTA_TITLE_BYTES], GTA_TITLE_HASH_SEED);
        let title = decode_title(&head[GTA_TITLE_OFF..GTA_TITLE_OFF + GTA_TITLE_BYTES]);
        let hdr_note = "Layout reported by third-party tools; version and title offsets match 2 real PC saves. Not confirmed by Rockstar.";
        sections.push(Section::new("header", "Header version", DataStatus::ReadOnly, Some(format!("{version} (big-endian)")), Some(hdr_note)));
        sections.push(match &title {
            Some(t) => Section::new("header", "Save title", DataStatus::ReadOnly, Some(t.clone()), Some(hdr_note)),
            None => Section::new("header", "Save title", DataStatus::Unsupported, None, Some("The title field is not readable text, so the layout may differ.")),
        });
        sections.push(Section::new(
            "header", "Title hash", DataStatus::ReadOnly,
            Some(format!("0x{hash:08X} ({})", if hash_ok { "matches the title" } else { "does NOT match the title" })),
            Some("Big-endian. The value is a hash of the 256-byte title field; it was reproduced on 2 real saves."),
        ));
        let payload = size - GTA_HEADER_LEN as u64;
        sections.push(Section::new(
            "payload", "Game data", DataStatus::Protected, Some(format!("{payload} bytes, encrypted")),
            Some("ModForge does not decrypt this. No values are shown."),
        ));
        if title.is_none() {
            return Ok(mk(Identified::Unverified, "The header does not read as expected.", sections));
        }
        if payload == 0 || !payload.is_multiple_of(16) {
            return Ok(mk(Identified::Unverified, "The data length is not a multiple of 16 bytes, which this format is reported to require.", sections));
        }
        Ok(mk(Identified::Matches, "Name, header and data length agree with the reported layout. Not verified against Rockstar documentation.", sections))
    }
    fn features(&self) -> Vec<Feature> {
        vec![
            Feature::new("Detect and list saves", Support::Experimental, "Folders are Documents-based defaults from community documentation; you can pick a folder yourself."),
            Feature::new("Header metadata", Support::ReadOnly, "Title, version and size are read from the unencrypted header. Layout is unconfirmed."),
            Feature::new("Back up, restore, export, compare", Support::Experimental, "File-level only. Uses the same verified backup engine as the rest of ModForge."),
            Feature::new("Edit values", Support::NotSupported, "The data is encrypted. Editing waits for validation of the format and its cryptographic requirements."),
        ]
    }
}

// ---------------------------------------------------------------------------------------------
// Red Dead Redemption 2 on PC: identification by name only until a header layout is validated.
// ---------------------------------------------------------------------------------------------

pub struct Rdr2Pc;

impl SaveAdapter for Rdr2Pc {
    fn id(&self) -> &'static str { "rdr2-pc" }
    fn game_id(&self) -> &'static str { "rdr2" }
    fn game_name(&self) -> &'static str { "Red Dead Redemption 2" }
    fn platform(&self) -> Platform { Platform::Pc }
    fn accepts_name(&self, name: &str) -> bool { slot_index(name, "SRDR3").is_some() }
    fn inspect(&self, path: &Path) -> Result<Inspection> {
        let name = name_of(path);
        let slot = slot_index(&name, "SRDR3");
        let (_, size) = read_head(path, 0)?;
        let mut sections = file_sections(path, size, slot);
        sections.push(Section::new("payload", "Contents", DataStatus::Unsupported, None, Some("The header layout has not been validated, so nothing is read from inside the file.")));
        let (identified, reason) = if slot.is_some() {
            (Identified::Unverified, "Matched by file name only. The internal layout is not validated.")
        } else {
            (Identified::NoMatch, "The file name is not SRDR3 followed by four digits.")
        };
        Ok(Inspection {
            adapter_id: self.id().into(), game_id: self.game_id().into(), game_name: self.game_name().into(),
            platform: Platform::Pc, identified, reason: reason.into(), sections,
        })
    }
    fn features(&self) -> Vec<Feature> {
        vec![
            Feature::new("Detect and list saves", Support::Experimental, "By file name and Documents-based default folder."),
            Feature::new("Back up, restore, export, compare", Support::Experimental, "File-level only."),
            Feature::new("Header metadata", Support::NotSupported, "Layout not validated."),
            Feature::new("Edit values", Support::NotSupported, "Not validated."),
        ]
    }
}

pub fn all() -> Vec<Box<dyn SaveAdapter>> {
    vec![Box::new(GtaVPc { enhanced: false }), Box::new(GtaVPc { enhanced: true }), Box::new(Rdr2Pc)]
}

pub fn by_id(id: &str) -> Option<Box<dyn SaveAdapter>> {
    all().into_iter().find(|a| a.id() == id)
}

/// PC adapter for a game id, chosen by the game the save belongs to, never guessed from content.
pub fn pc_for_game(game_id: &str) -> Option<Box<dyn SaveAdapter>> {
    all().into_iter().find(|a| a.platform() == Platform::Pc && a.game_id() == game_id)
}
