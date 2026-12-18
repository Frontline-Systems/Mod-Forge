//! Container inside the decrypted body of a GTA V PC save: a run of tagged blocks ending in a `CHKS` block.
//!
//! Provenance and status: **Experimental / hypothesis.** The layout below (4-byte ASCII id, big-endian size that
//! includes the 8-byte header, data; a final `CHKS` block holding a length and a checksum) is reported in public
//! third-party research and agrees between two independent sources, but ModForge has not yet decrypted a real save
//! to confirm it (no key is bundled). The decoder therefore reports *what it saw* and never "fixes" anything:
//! length and checksum are checked separately so a first real test shows exactly which assumption holds.
//! See docs/PROVENANCE.md.

use mf_core::{Error, Result};
use serde::Serialize;

pub const HEADER: usize = 8;
const CHKS: &[u8; 4] = b"CHKS";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub id: [u8; 4],
    pub data: Vec<u8>,
}

impl Block {
    pub fn id_str(&self) -> String { String::from_utf8_lossy(&self.id).into_owned() }
    pub fn total(&self) -> usize { HEADER + self.data.len() }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Container {
    pub blocks: Vec<Block>,
    /// Bytes after the last block (cipher padding). Kept so an untouched body re-serialises exactly.
    pub trailer: Vec<u8>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockInfo { pub id: String, pub size: usize }

/// What the checks found. `None` means "could not be checked", never "passed".
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChksReport {
    pub present: bool,
    pub stored_length: Option<u32>,
    pub actual_length: usize,
    pub length_ok: Option<bool>,
    pub stored_checksum: Option<u32>,
    pub computed_checksum: Option<u32>,
    pub checksum_ok: Option<bool>,
}

fn printable_id(id: &[u8]) -> bool { id.iter().all(|b| b.is_ascii_alphanumeric()) }

impl Container {
    /// Parse strictly: any block that does not look right means "wrong key or a layout we do not know", not a guess.
    pub fn parse(body: &[u8]) -> Result<Self> {
        let mut blocks = Vec::new();
        let mut pos = 0usize;
        while pos + HEADER <= body.len() {
            let id: [u8; 4] = body[pos..pos + 4].try_into().unwrap();
            let size = u32::from_be_bytes(body[pos + 4..pos + 8].try_into().unwrap()) as usize;
            if !printable_id(&id) || size < HEADER || size > body.len() - pos {
                return Err(Error::Invalid(format!("No valid block at offset 0x{pos:X}. Wrong key, or a layout ModForge does not know yet.")));
            }
            blocks.push(Block { id, data: body[pos + HEADER..pos + size].to_vec() });
            pos += size;
            if &id == CHKS { break; }
        }
        match blocks.last() {
            Some(b) if &b.id == CHKS => {}
            _ => return Err(Error::Invalid("The data ends without a CHKS block.".into())),
        }
        Ok(Self { blocks, trailer: body[pos..].to_vec() })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut v = Vec::new();
        for b in &self.blocks {
            v.extend_from_slice(&b.id);
            v.extend_from_slice(&(b.total() as u32).to_be_bytes());
            v.extend_from_slice(&b.data);
        }
        v.extend_from_slice(&self.trailer);
        v
    }

    pub fn info(&self) -> Vec<BlockInfo> { self.blocks.iter().map(|b| BlockInfo { id: b.id_str(), size: b.total() }).collect() }

    fn serialised_blocks(&self, zero_chks_head: bool) -> Vec<u8> {
        let mut v = Vec::new();
        for b in &self.blocks {
            v.extend_from_slice(&b.id);
            v.extend_from_slice(&(b.total() as u32).to_be_bytes());
            let start = v.len();
            v.extend_from_slice(&b.data);
            if zero_chks_head && &b.id == CHKS {
                for x in v[start..].iter_mut().take(8) { *x = 0; }
            }
        }
        v
    }

    /// Check length and checksum separately. Hypothesis under test: CHKS data = [length u32 BE][checksum u32 BE]...,
    /// checksum over all blocks with those 8 bytes zeroed.
    pub fn verify(&self) -> ChksReport {
        let chks = self.blocks.last().filter(|b| &b.id == CHKS);
        let all = self.serialised_blocks(true);
        let (stored_len, stored_sum) = match chks {
            Some(b) if b.data.len() >= 8 => (
                Some(u32::from_be_bytes(b.data[0..4].try_into().unwrap())),
                Some(u32::from_be_bytes(b.data[4..8].try_into().unwrap())),
            ),
            _ => (None, None),
        };
        let computed = chks.map(|_| crate::sgta::chks(&all));
        ChksReport {
            present: chks.is_some(),
            stored_length: stored_len,
            actual_length: all.len(),
            length_ok: stored_len.map(|l| l as usize == all.len()),
            stored_checksum: stored_sum,
            computed_checksum: computed,
            checksum_ok: stored_sum.zip(computed).map(|(a, b)| a == b),
        }
    }

    /// Recompute length and checksum into the CHKS block (used only after an edit that has passed every other gate).
    pub fn refresh_chks(&mut self) -> Result<()> {
        let all_len = self.serialised_blocks(true).len() as u32;
        let sum = crate::sgta::chks(&self.serialised_blocks(true));
        match self.blocks.last_mut() {
            Some(b) if &b.id == CHKS && b.data.len() >= 8 => {
                b.data[0..4].copy_from_slice(&all_len.to_be_bytes());
                b.data[4..8].copy_from_slice(&sum.to_be_bytes());
                Ok(())
            }
            _ => Err(Error::Invalid("There is no CHKS block to update.".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make(blocks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
        let mut c = Container { blocks: blocks.iter().map(|(i, d)| Block { id: **i, data: d.to_vec() }).collect(), trailer: vec![] };
        c.refresh_chks().unwrap();
        c.to_bytes()
    }

    #[test]
    fn parse_serialise_round_trip_with_trailer() {
        let mut body = make(&[(b"PSIN", b"hello world"), (b"CHKS", &[0u8; 12])]);
        body.extend_from_slice(&[0, 0, 0]);
        let c = Container::parse(&body).unwrap();
        assert_eq!(c.to_bytes(), body);
        assert_eq!(c.trailer, [0, 0, 0]);
        assert_eq!(c.info()[0].id, "PSIN");
    }

    #[test]
    fn checks_are_reported_separately_and_detect_changes() {
        let body = make(&[(b"AAAA", &[1, 2, 3]), (b"CHKS", &[0u8; 12])]);
        let mut c = Container::parse(&body).unwrap();
        let r = c.verify();
        assert_eq!((r.length_ok, r.checksum_ok), (Some(true), Some(true)));
        c.blocks[0].data[0] ^= 1;
        let r = c.verify();
        assert_eq!((r.length_ok, r.checksum_ok), (Some(true), Some(false)), "content change breaks only the checksum");
        c.blocks[0].data.push(9);
        assert_eq!(c.verify().length_ok, Some(false));
        c.refresh_chks().unwrap();
        let r = c.verify();
        assert_eq!((r.length_ok, r.checksum_ok), (Some(true), Some(true)));
    }

    #[test]
    fn garbage_and_missing_chks_are_rejected_not_guessed() {
        assert!(Container::parse(&[0xAB; 64]).is_err());
        let no_chks = {
            let mut v = b"PSIN".to_vec();
            v.extend_from_slice(&12u32.to_be_bytes());
            v.extend_from_slice(&[0u8; 4]);
            v
        };
        assert!(Container::parse(&no_chks).is_err());
        let mut oversize = b"PSIN".to_vec();
        oversize.extend_from_slice(&9999u32.to_be_bytes());
        assert!(Container::parse(&oversize).is_err());
    }
}
