//! Proof of concept: find one 32-bit value (e.g. cash) in a decrypted save, change it, rebuild and verify.
//!
//! Nothing here knows where money lives. The offset is *discovered* from a value the user reads off the game screen,
//! then the edit is only built if the length and checksum checks pass on the untouched save first.
//! Status: Experimental. Unverified against a real key until the owner runs it.

use crate::blocks::Container;
use crate::sgta::{decrypt_body, encrypt_body, Sgta};
use mf_core::{Error, Result};

const HEADER: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Endian { Big, Little }

impl Endian {
    fn enc(self, v: u32) -> [u8; 4] { match self { Endian::Big => v.to_be_bytes(), Endian::Little => v.to_le_bytes() } }
    pub fn name(self) -> &'static str { match self { Endian::Big => "big", Endian::Little => "little" } }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit { pub offset: usize, pub endian: Endian, pub block: String, pub in_block: usize }

fn invalid(m: &str) -> Error { Error::Invalid(m.into()) }

/// Decrypt and require the container and both integrity checks to pass before anything else is allowed.
pub fn open_verified(file: &[u8], key: &[u8]) -> Result<(Sgta, Vec<u8>, Container)> {
    let sg = Sgta::parse(file)?;
    let body = decrypt_body(&sg.body, key)?;
    let c = Container::parse(&body).map_err(|_| invalid("The save did not decode into blocks. Wrong key, or the layout differs from the assumed one."))?;
    let r = c.verify();
    if r.length_ok != Some(true) || r.checksum_ok != Some(true) {
        return Err(invalid("The decoded save failed its length or checksum check, so no edit will be built."));
    }
    Ok((sg, body, c))
}

/// Every place the value appears as a 32-bit integer, with the block it sits in.
pub fn find_value(body: &[u8], value: u32) -> Result<Vec<Hit>> {
    let c = Container::parse(body)?;
    let mut hits = Vec::new();
    let mut start = 0usize;
    for b in &c.blocks {
        for e in [Endian::Big, Endian::Little] {
            let pat = e.enc(value);
            let data = &b.data;
            let mut i = 0;
            while i + 4 <= data.len() {
                if data[i..i + 4] == pat { hits.push(Hit { offset: start + HEADER + i, endian: e, block: b.id_str(), in_block: i }); }
                i += 1;
            }
        }
        start += b.total();
    }
    Ok(hits)
}

/// Build a new save file with one 32-bit value changed. The old value must match, CHKS is refreshed, the
/// result is re-decrypted and re-checked, and only the intended 4 bytes may differ.
pub fn build_edit(file: &[u8], key: &[u8], offset: usize, endian: Endian, old: u32, new: u32) -> Result<Vec<u8>> {
    let (mut sg, body, mut c) = open_verified(file, key)?;
    let mut start = 0usize;
    let mut target = None;
    for (i, b) in c.blocks.iter().enumerate() {
        let end = start + b.total();
        if offset >= start + HEADER && offset + 4 <= end { target = Some((i, offset - start - HEADER)); break; }
        start = end;
    }
    let (bi, at) = target.ok_or_else(|| invalid("That offset is not inside a block's data."))?;
    if &c.blocks[bi].id == b"CHKS" { return Err(invalid("The integrity block cannot be edited directly.")); }
    if c.blocks[bi].data[at..at + 4] != endian.enc(old) { return Err(invalid("The value at that offset is not what you expected, so nothing was changed.")); }
    c.blocks[bi].data[at..at + 4].copy_from_slice(&endian.enc(new));
    c.refresh_chks()?;
    let new_body = c.to_bytes();
    if new_body.len() != body.len() { return Err(invalid("The rebuilt data changed size; refusing.")); }
    sg.body = encrypt_body(&new_body, key)?;
    let out = sg.to_bytes();
    // Re-open the result exactly as the game would see it.
    let (_, body2, _) = open_verified(&out, key)?;
    let changed: Vec<usize> = (0..body.len()).filter(|&i| body[i] != body2[i]).collect();
    let chks_start = body.len() - c.blocks.last().map(|b| b.total()).unwrap_or(0) - c.trailer.len();
    if changed.iter().any(|&i| !(i >= offset && i < offset + 4) && i < chks_start) {
        return Err(invalid("Bytes other than the target changed; refusing."));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::Block;

    fn synthetic(key: &[u8], cash: u32) -> Vec<u8> {
        let mut data = vec![0u8; 24];
        data[8..12].copy_from_slice(&cash.to_be_bytes());
        let mut c = Container { blocks: vec![Block { id: *b"PSIN", data }, Block { id: *b"CHKS", data: vec![0u8; 8] }], trailer: vec![] };
        c.refresh_chks().unwrap();
        let mut body = c.to_bytes();
        while body.len() % 16 != 0 { body.push(0); }
        let mut sg = Sgta::parse(&{ let mut h = vec![0u8; 0x108]; h[3] = 1; h.extend(vec![0u8; 16]); h }).unwrap();
        sg.set_title("Test").unwrap();
        sg.body = encrypt_body(&body, key).unwrap();
        sg.to_bytes()
    }

    #[test]
    fn find_edit_verify_round_trip_on_synthetic_data() {
        let key = [7u8; 32];
        let file = synthetic(&key, 123_456);
        let (_, body, _) = open_verified(&file, &key).unwrap();
        let hits = find_value(&body, 123_456).unwrap();
        assert_eq!(hits.len(), 1);
        let h = &hits[0];
        let out = build_edit(&file, &key, h.offset, h.endian, 123_456, 9_999_999).unwrap();
        let (_, b2, _) = open_verified(&out, &key).unwrap();
        assert_eq!(find_value(&b2, 9_999_999).unwrap().len(), 1);
        assert!(find_value(&b2, 123_456).unwrap().is_empty());
        // wrong expectation and wrong key are refused
        assert!(build_edit(&file, &key, h.offset, h.endian, 1, 2).is_err());
        assert!(open_verified(&file, &[8u8; 32]).is_err());
    }
}
