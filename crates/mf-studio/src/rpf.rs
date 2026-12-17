//! Read-only inspection of the 16-byte header of an RPF archive.
//!
//! Scope is deliberately small: identify the format version, report the entry
//! count and encryption mode, and check the numbers are plausible for the file
//! size. Archive contents are NOT read, nothing is decrypted and no keys are
//! used. The byte order of the numeric fields is detected from the data because
//! it has not been confirmed against real archives here.
use mf_core::{IoContext, Result};
use serde::Serialize;
use std::io::Read;
use std::path::Path;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RpfInfo {
    pub version: String,
    pub entry_count: u32,
    pub names_length: u32,
    pub encryption: String,
    pub header_consistent: bool,
    pub byte_order: &'static str,
    pub note: &'static str,
}

const NOTE: &str = "Header only. Archive contents are not read, and nothing is decrypted.";

fn u32_of(b: &[u8], big: bool) -> u32 {
    let a = [b[0], b[1], b[2], b[3]];
    if big { u32::from_be_bytes(a) } else { u32::from_le_bytes(a) }
}

fn encryption_of(word: &[u8]) -> String {
    if word == b"OPEN" || word == b"NEPO" {
        return "None (open)".into();
    }
    for big in [true, false] {
        match u32_of(word, big) {
            0x0FFF_FFF9 => return "AES".into(),
            0x0FEF_FFFF => return "NG".into(),
            _ => {}
        }
    }
    format!("Unknown (0x{:08X})", u32_of(word, true))
}

/// Parse the first 16 bytes. Returns None when they are not an RPF header.
pub fn parse_header(h: &[u8; 16], file_len: u64) -> Option<RpfInfo> {
    let reversed = &h[0..4] == b"7FPR";
    let forward = &h[0..3] == b"RPF" && h[3].is_ascii_digit();
    if !reversed && !forward {
        return None;
    }
    let version = if reversed { format!("RPF{}", h[0] as char) } else { format!("RPF{}", h[3] as char) };
    let orders: &[bool] = if reversed { &[false] } else { &[true, false] };
    let mut chosen = (orders[0], 0u32, 0u32, false);
    for &big in orders {
        let entries = u32_of(&h[4..8], big);
        let names = u32_of(&h[8..12], big);
        let ok = entries > 0 && (entries as u64) * 16 + names as u64 <= file_len;
        if ok || big == orders[0] {
            chosen = (big, entries, names, ok);
        }
        if ok {
            break;
        }
    }
    Some(RpfInfo {
        version,
        entry_count: chosen.1,
        names_length: chosen.2,
        encryption: encryption_of(&h[12..16]),
        header_consistent: chosen.3,
        byte_order: if chosen.0 { "big-endian (detected)" } else { "little-endian (detected)" },
        note: NOTE,
    })
}

/// None when the file is not an RPF archive.
pub fn inspect(path: &Path) -> Result<Option<RpfInfo>> {
    let mut f = std::fs::File::open(path).ctx(|| format!("Could not open {}", path.display()))?;
    let len = f.metadata().ctx(|| format!("Could not read {}", path.display()))?.len();
    let mut h = [0u8; 16];
    if f.read_exact(&mut h).is_err() {
        return Ok(None);
    }
    Ok(parse_header(&h, len))
}
