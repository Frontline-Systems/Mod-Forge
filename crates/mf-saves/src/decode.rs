//! Read-only decode of a GTA V PC save with a user-supplied key. Never writes. Never returns the key or any plaintext
//! beyond block ids, sizes and check results. Experimental: see docs/PROVENANCE.md.

use crate::blocks::{BlockInfo, ChksReport, Container};
use crate::sgta::{self, Sgta};
use mf_core::{Error, Result};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecodeReport {
    pub title: String,
    pub title_hash_ok: bool,
    pub body_bytes: usize,
    /// Did the decrypted data parse as a block container ending in CHKS?
    pub structure_ok: bool,
    pub blocks: Vec<BlockInfo>,
    pub chks: Option<ChksReport>,
    /// Re-assembling the parsed blocks reproduces the decrypted bytes exactly (needed before any write is ever allowed).
    pub reserialise_identical: Option<bool>,
    /// Re-encrypting the decrypted body reproduces the original file bytes exactly.
    pub reencrypt_identical: Option<bool>,
    pub verdict: String,
}

pub fn decode(path: &Path, key: &[u8]) -> Result<DecodeReport> {
    let bytes = std::fs::read(path).map_err(|e| Error::Io { context: format!("Could not read {}", path.display()), source: e })?;
    let save = Sgta::parse(&bytes)?;
    let plain = sgta::decrypt_body(&save.body, key)?;
    let mut r = DecodeReport {
        title: save.title(), title_hash_ok: save.title_hash_is_valid(), body_bytes: plain.len(),
        structure_ok: false, blocks: vec![], chks: None, reserialise_identical: None, reencrypt_identical: None,
        verdict: String::new(),
    };
    match Container::parse(&plain) {
        Err(e) => { r.verdict = format!("Decrypted, but the data is not in the expected block layout: {e}"); }
        Ok(c) => {
            r.structure_ok = true;
            r.blocks = c.info();
            let chk = c.verify();
            r.reserialise_identical = Some(c.to_bytes() == plain);
            // The trailer is cipher padding, so re-encrypting `plain` as-is must reproduce the file body.
            r.reencrypt_identical = sgta::encrypt_body(&plain, key).ok().map(|b| b == save.body);
            r.verdict = match (chk.length_ok, chk.checksum_ok) {
                (Some(true), Some(true)) => "Decoded. Length and checksum both agree with the expected rules.".into(),
                (Some(l), Some(c)) => format!("Decoded, but the integrity rules do not fully match (length ok: {l}, checksum ok: {c}). The assumed rules need revisiting; nothing may be written."),
                _ => "Decoded, but the CHKS block could not be checked.".into(),
            };
            r.chks = Some(chk);
        }
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::{Block, Container};

    const K: [u8; 32] = [3; 32]; // made-up test key

    fn file(blocks: Vec<Block>, pad: usize) -> Vec<u8> {
        let mut c = Container { blocks, trailer: vec![0; pad] };
        c.refresh_chks().unwrap();
        let body = c.to_bytes();
        let mut s = Sgta::parse(&{
            let mut v = vec![0u8; sgta::BODY_OFF + 16];
            v[3] = 1;
            v
        }).unwrap();
        s.body = sgta::encrypt_body(&body, &K).unwrap();
        s.set_title("T").unwrap();
        s.to_bytes()
    }

    #[test]
    fn full_synthetic_round_trip_reports_everything_consistent() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("SGTA50000");
        // body length must end block-aligned: make the plain length a multiple of 16
        let f = file(vec![Block { id: *b"PSIN", data: vec![5; 4] }, Block { id: *b"CHKS", data: vec![0; 12] }], 0);
        std::fs::write(&p, &f).unwrap();
        let r = decode(&p, &K).unwrap();
        assert!(r.structure_ok && r.title_hash_ok);
        assert_eq!(r.reserialise_identical, Some(true));
        assert_eq!(r.reencrypt_identical, Some(true));
        let c = r.chks.unwrap();
        assert_eq!((c.length_ok, c.checksum_ok), (Some(true), Some(true)));
        assert_eq!(r.blocks.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(), ["PSIN", "CHKS"]);
    }

    #[test]
    fn wrong_key_is_reported_not_trusted() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("SGTA50000");
        std::fs::write(&p, file(vec![Block { id: *b"PSIN", data: vec![5; 4] }, Block { id: *b"CHKS", data: vec![0; 12] }], 0)).unwrap();
        let r = decode(&p, &[4u8; 32]).unwrap();
        assert!(!r.structure_ok);
        assert!(r.verdict.contains("not in the expected block layout"));
    }
}
