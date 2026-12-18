//! GTA V PC save container (`SGTA5xxxx`): header, title hash and the AES-256-ECB body.
//!
//! Status: **Experimental**. The header layout and title hash were reproduced on two real GTA V Legacy
//! saves. The body cipher parameters (AES-256, ECB, zero padding) come from public research
//! (see docs/GTAV_SAVE_FEASIBILITY.md) and are consistent with the repeated-block evidence in those saves,
//! but they have **not** been verified here by decrypting a real save, because ModForge ships no key.
//!
//! ModForge does not contain, derive or distribute the key. A key can only come from a file the user
//! supplies ([`load_key_file`]). Nothing in this module is wired to an editing feature yet.

use aes::cipher::{generic_array::GenericArray, BlockDecrypt, BlockEncrypt, KeyInit};
use aes::Aes256;
use mf_core::{Error, Result};

pub const VERSION_OFF: usize = 0;
pub const TITLE_OFF: usize = 0x004;
pub const TITLE_BYTES: usize = 0x100;
pub const HASH_OFF: usize = 0x104;
pub const BODY_OFF: usize = 0x108;
pub const KEY_LEN: usize = 32;
const BLOCK: usize = 16;

/// A parsed save file. Unknown bytes are kept verbatim so an untouched save round-trips byte for byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sgta {
    pub version: u32,
    title_field: [u8; TITLE_BYTES],
    pub title_hash: u32,
    pub body: Vec<u8>,
}

impl Sgta {
    pub fn parse(file: &[u8]) -> Result<Self> {
        if file.len() < BODY_OFF + BLOCK {
            return Err(Error::Invalid("The file is too small to be a GTA V PC save.".into()));
        }
        if (file.len() - BODY_OFF) % BLOCK != 0 {
            return Err(Error::Invalid("The data length is not a multiple of 16 bytes.".into()));
        }
        let version = u32::from_be_bytes(file[VERSION_OFF..4].try_into().unwrap());
        if version != 1 {
            return Err(Error::Invalid(format!("Unsupported header version {version}.")));
        }
        let mut title_field = [0u8; TITLE_BYTES];
        title_field.copy_from_slice(&file[TITLE_OFF..TITLE_OFF + TITLE_BYTES]);
        Ok(Self { version, title_field, title_hash: u32::from_be_bytes(file[HASH_OFF..HASH_OFF + 4].try_into().unwrap()), body: file[BODY_OFF..].to_vec() })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut v = vec![0u8; BODY_OFF];
        v[VERSION_OFF..4].copy_from_slice(&self.version.to_be_bytes());
        v[TITLE_OFF..TITLE_OFF + TITLE_BYTES].copy_from_slice(&self.title_field);
        v[HASH_OFF..HASH_OFF + 4].copy_from_slice(&self.title_hash.to_be_bytes());
        v.extend_from_slice(&self.body);
        v
    }

    pub fn title(&self) -> String {
        let units: Vec<u16> = self.title_field.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&u| u != 0).collect();
        String::from_utf16_lossy(&units)
    }

    pub fn title_hash_is_valid(&self) -> bool {
        self.title_hash == crate::adapters::joaat_seeded(&self.title_field, crate::adapters::GTA_TITLE_HASH_SEED)
    }

    /// Replace the title and recompute its hash. 127 UTF-16 units at most (the field is 256 bytes, zero terminated).
    pub fn set_title(&mut self, title: &str) -> Result<()> {
        let units: Vec<u16> = title.encode_utf16().collect();
        if units.len() > TITLE_BYTES / 2 - 1 || units.contains(&0) {
            return Err(Error::Invalid("The title is too long or contains a null character.".into()));
        }
        self.title_field = [0u8; TITLE_BYTES];
        for (i, u) in units.iter().enumerate() {
            self.title_field[i * 2..i * 2 + 2].copy_from_slice(&u.to_le_bytes());
        }
        self.title_hash = crate::adapters::joaat_seeded(&self.title_field, crate::adapters::GTA_TITLE_HASH_SEED);
        Ok(())
    }
}

fn cipher(key: &[u8]) -> Result<Aes256> {
    if key.len() != KEY_LEN {
        return Err(Error::Invalid(format!("The key must be exactly {KEY_LEN} bytes (got {}).", key.len())));
    }
    Ok(Aes256::new(GenericArray::from_slice(key)))
}

/// AES-256-ECB decrypt. `cipher_text` must be a multiple of 16 bytes.
pub fn decrypt_body(cipher_text: &[u8], key: &[u8]) -> Result<Vec<u8>> {
    if cipher_text.len() % BLOCK != 0 {
        return Err(Error::Invalid("The data length is not a multiple of 16 bytes.".into()));
    }
    let c = cipher(key)?;
    let mut out = cipher_text.to_vec();
    for chunk in out.chunks_exact_mut(BLOCK) {
        c.decrypt_block(GenericArray::from_mut_slice(chunk));
    }
    Ok(out)
}

/// AES-256-ECB encrypt, zero-padding the plain text up to a whole block.
pub fn encrypt_body(plain: &[u8], key: &[u8]) -> Result<Vec<u8>> {
    let c = cipher(key)?;
    let mut out = plain.to_vec();
    out.resize(plain.len().div_ceil(BLOCK) * BLOCK, 0);
    for chunk in out.chunks_exact_mut(BLOCK) {
        c.encrypt_block(GenericArray::from_mut_slice(chunk));
    }
    Ok(out)
}

/// The save checksum (Jenkins one-at-a-time, seed 0x3FAC7125, bytes sign-extended). Public algorithm, own implementation.
/// Where it is stored inside the decrypted data is **not yet confirmed** here, so nothing calls this on a real save yet.
pub fn chks(data: &[u8]) -> u32 {
    crate::adapters::joaat_seeded(data, 0x3FAC_7125)
}

/// Reads a key from a file the user chose. Never searched for, never bundled, never logged.
pub fn load_key_file(path: &std::path::Path) -> Result<Vec<u8>> {
    let meta = std::fs::metadata(path).map_err(|e| Error::Io { context: format!("Could not read {}", path.display()), source: e })?;
    if meta.len() != KEY_LEN as u64 {
        return Err(Error::Invalid(format!("A key file must be exactly {KEY_LEN} bytes.")));
    }
    std::fs::read(path).map_err(|e| Error::Io { context: format!("Could not read {}", path.display()), source: e })
}

#[cfg(test)]
mod tests {
    use super::*;

    // A made-up test key. It is not any game's key.
    const K: [u8; 32] = [7, 1, 9, 3, 5, 8, 2, 6, 4, 0, 11, 13, 12, 10, 15, 14, 21, 23, 20, 22, 25, 24, 27, 26, 31, 29, 30, 28, 17, 19, 16, 18];

    fn sample(plain: &[u8]) -> Vec<u8> {
        let mut s = Sgta { version: 1, title_field: [0; TITLE_BYTES], title_hash: 0, body: encrypt_body(plain, &K).unwrap() };
        s.set_title("Test Save (1.0%)").unwrap();
        s.to_bytes()
    }

    #[test]
    fn untouched_save_round_trips_byte_for_byte() {
        let f = sample(b"PSIN....some synthetic data");
        let s = Sgta::parse(&f).unwrap();
        assert_eq!(s.to_bytes(), f);
        assert!(s.title_hash_is_valid());
        assert_eq!(s.title(), "Test Save (1.0%)");
    }

    #[test]
    fn rejects_bad_files() {
        assert!(Sgta::parse(&[0u8; 10]).is_err());
        let mut f = sample(b"x");
        f.push(0);
        assert!(Sgta::parse(&f).is_err(), "length not a multiple of 16");
        let mut g = sample(b"x");
        g[3] = 2;
        assert!(Sgta::parse(&g).is_err(), "version");
    }

    #[test]
    fn title_change_recomputes_hash_and_limits_length() {
        let mut s = Sgta::parse(&sample(b"x")).unwrap();
        let before = s.title_hash;
        s.set_title("Another").unwrap();
        assert_ne!(before, s.title_hash);
        assert!(s.title_hash_is_valid());
        assert!(s.set_title(&"a".repeat(128)).is_err());
        assert!(s.set_title(&"a".repeat(127)).is_ok());
    }

    #[test]
    fn crypto_round_trip_pads_with_zeros_and_is_ecb() {
        let c = encrypt_body(b"hello", &K).unwrap();
        assert_eq!(c.len(), 16);
        let p = decrypt_body(&c, &K).unwrap();
        assert_eq!(&p[..5], b"hello");
        assert!(p[5..].iter().all(|&b| b == 0));
        // ECB: identical plaintext blocks give identical ciphertext blocks (the property seen in real saves)
        let c2 = encrypt_body(&[9u8; 48], &K).unwrap();
        assert_eq!(c2[..16], c2[16..32]);
        assert_eq!(c2[16..32], c2[32..48]);
        assert!(decrypt_body(&c, &K[..16]).is_err());
        assert!(decrypt_body(&c[..15], &K).is_err());
    }

    #[test]
    fn key_file_must_be_exactly_32_bytes() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("k");
        std::fs::write(&p, [0u8; 31]).unwrap();
        assert!(load_key_file(&p).is_err());
        std::fs::write(&p, K).unwrap();
        assert_eq!(load_key_file(&p).unwrap(), K);
    }

    #[test]
    fn checksum_of_empty_and_seed_are_stable() {
        // Regression anchors for our own implementation (no external vector for the seeded variant is claimed).
        assert_eq!(chks(&[]), crate::adapters::joaat_seeded(&[], 0x3FAC_7125));
        assert_ne!(chks(b"a"), chks(b"b"));
        // standard one-at-a-time, seed 0, "a" = 0xCA2E9442
        assert_eq!(crate::adapters::joaat_seeded(b"a", 0), 0xCA2E_9442);
    }
}
