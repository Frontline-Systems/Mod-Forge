//! Game- and platform-specific knowledge lives only here. Each adapter reads a bounded header,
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

fn decode_title(bytes: &[u8]) -> Option<String> {
    let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&u| u != 0).collect();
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
        let version = u32::from_le_bytes(head[0..4].try_into().unwrap());
        let hash = u32::from_le_bytes(head[GTA_HASH_OFF..GTA_HASH_OFF + 4].try_into().unwrap());
        let title = decode_title(&head[GTA_TITLE_OFF..GTA_TITLE_OFF + GTA_TITLE_BYTES]);
        let hdr_note = "Layout reported by third-party tools; not confirmed by Rockstar.";
        sections.push(Section::new("header", "Header version", DataStatus::ReadOnly, Some(version.to_string()), Some(hdr_note)));
        sections.push(match &title {
            Some(t) => Section::new("header", "Save title", DataStatus::ReadOnly, Some(t.clone()), Some(hdr_note)),
            None => Section::new("header", "Save title", DataStatus::Unsupported, None, Some("The title field is not readable text, so the layout may differ.")),
        });
        sections.push(Section::new("header", "Title hash", DataStatus::ReadOnly, Some(format!("0x{hash:08X}")), Some(hdr_note)));
        let payload = size - GTA_HEADER_LEN as u64;
        sections.push(Section::new(
            "payload", "Game data", DataStatus::Protected, Some(format!("{payload} bytes, encrypted")),
            Some("ModForge does not decrypt this. No values are shown."),
        ));
        if title.is_none() {
            return Ok(mk(Identified::Unverified, "The header does not read as expected.", sections));
        }
        if payload == 0 || payload % 16 != 0 {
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

// ---------------------------------------------------------------------------------------------
// PS5: a package the user already has (for example an export from another tool). ModForge keeps
// the original and reports what it can honestly say about it. It cannot decrypt anything.
// ---------------------------------------------------------------------------------------------

pub struct Gta6Ps5;
pub struct Ps5Unrecognised;

fn entropy_bits(path: &Path) -> Result<f64> {
    let mut f = std::fs::File::open(path).ctx(|| format!("Could not open {}", path.display()))?;
    let mut counts = [0u64; 256];
    let mut buf = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    while total < 1024 * 1024 {
        let n = f.read(&mut buf).ctx(|| "Could not read the file".into())?;
        if n == 0 { break; }
        for &b in &buf[..n] { counts[b as usize] += 1; }
        total += n as u64;
    }
    if total == 0 { return Ok(0.0); }
    Ok(counts.iter().filter(|&&c| c > 0).map(|&c| { let p = c as f64 / total as f64; -p * p.log2() }).sum())
}

fn ps5_sections(path: &Path, size: u64) -> Result<Vec<Section>> {
    let mut sections = file_sections(path, size, None);
    let (head, _) = read_head(path, 4)?;
    if head.starts_with(b"PK\x03\x04") {
        sections.push(Section::new("payload", "Container", DataStatus::Unsupported, Some("ZIP archive".into()), Some("ModForge cannot open archives yet. Extract the save first, then import the file.")));
        return Ok(sections);
    }
    let e = entropy_bits(path)?;
    let (status, note) = if e >= 7.5 {
        (DataStatus::Protected, "Looks encrypted or compressed (measured, not assumed). ModForge cannot read it and shows no values.")
    } else {
        (DataStatus::Unsupported, "Does not look encrypted, but ModForge has no validated reader for it.")
    };
    sections.push(Section::new("payload", "Contents", status, Some(format!("{e:.2} bits per byte of entropy")), Some(note)));
    Ok(sections)
}

impl SaveAdapter for Gta6Ps5 {
    fn id(&self) -> &'static str { "gta6-ps5" }
    fn game_id(&self) -> &'static str { "gta6-ps5" }
    fn game_name(&self) -> &'static str { "Grand Theft Auto VI (PS5)" }
    fn platform(&self) -> Platform { Platform::Ps5 }
    fn accepts_name(&self, name: &str) -> bool {
        slot_index(name, "SARC").is_some() || name.eq_ignore_ascii_case("memory.dat")
    }
    fn inspect(&self, path: &Path) -> Result<Inspection> {
        let (_, size) = read_head(path, 0)?;
        let name = name_of(path);
        let (identified, reason) = if self.accepts_name(&name) {
            (Identified::Unverified, "Matched by file name only (SARC#### or memory.dat, as described by community tools). The format is not validated.")
        } else {
            (Identified::NoMatch, "The file name is not one used by the GTA VI PS5 save files described by community tools.")
        };
        Ok(Inspection {
            adapter_id: self.id().into(), game_id: self.game_id().into(), game_name: self.game_name().into(),
            platform: Platform::Ps5, identified, reason: reason.into(), sections: ps5_sections(path, size)?,
        })
    }
    fn features(&self) -> Vec<Feature> {
        vec![
            Feature::new("Import and keep a package", Support::Experimental, "Copies the file, keeps the original, records it. Identification is by name."),
            Feature::new("Back up and export copies", Support::Experimental, "File-level only."),
            Feature::new("Read save contents", Support::NotSupported, "Protected data. ModForge has no validated or authorised way to read it."),
            Feature::new("Edit, re-encrypt, send to console", Support::NotSupported, "Needs a processing capability ModForge does not have. See the PS5 Save Manager."),
        ]
    }
}

impl SaveAdapter for Ps5Unrecognised {
    fn id(&self) -> &'static str { "ps5-unrecognised" }
    fn game_id(&self) -> &'static str { "ps5-unknown" }
    fn game_name(&self) -> &'static str { "Unrecognised PS5 package" }
    fn platform(&self) -> Platform { Platform::Ps5 }
    fn accepts_name(&self, _: &str) -> bool { false }
    fn inspect(&self, path: &Path) -> Result<Inspection> {
        let (_, size) = read_head(path, 0)?;
        Ok(Inspection {
            adapter_id: self.id().into(), game_id: self.game_id().into(), game_name: self.game_name().into(),
            platform: Platform::Ps5, identified: Identified::NoMatch,
            reason: "ModForge does not recognise this package. It is kept unchanged.".into(), sections: ps5_sections(path, size)?,
        })
    }
    fn features(&self) -> Vec<Feature> {
        vec![Feature::new("Keep, back up and export a copy", Support::Experimental, "Nothing is read from inside the file.")]
    }
}

pub fn all() -> Vec<Box<dyn SaveAdapter>> {
    vec![Box::new(GtaVPc { enhanced: false }), Box::new(GtaVPc { enhanced: true }), Box::new(Rdr2Pc), Box::new(Gta6Ps5), Box::new(Ps5Unrecognised)]
}

pub fn by_id(id: &str) -> Option<Box<dyn SaveAdapter>> {
    all().into_iter().find(|a| a.id() == id)
}

/// PC adapter for a game id, chosen by the game the save belongs to, never guessed from content.
pub fn pc_for_game(game_id: &str) -> Option<Box<dyn SaveAdapter>> {
    all().into_iter().find(|a| a.platform() == Platform::Pc && a.game_id() == game_id)
}

/// The PS5 adapter for an import: a recognised name picks the game, anything else is "unrecognised".
pub fn ps5_for(path: &Path) -> Box<dyn SaveAdapter> {
    let g = Gta6Ps5;
    if g.accepts_name(&name_of(path)) { Box::new(g) } else { Box::new(Ps5Unrecognised) }
}
