use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use hmac::{Hmac, Mac};
use rand::RngCore;
use sha2::Sha256;
use subtle::ConstantTimeEq;

type HmacSha256 = Hmac<Sha256>;

pub fn random_bytes(n: usize) -> Vec<u8> {
    let mut v = vec![0u8; n];
    rand::rngs::OsRng.fill_bytes(&mut v);
    v
}
pub fn random_hex(n: usize) -> String { hex::encode(random_bytes(n)) }

pub fn ct_eq(a: &str, b: &str) -> bool {
    !a.is_empty() && a.len() == b.len() && a.as_bytes().ct_eq(b.as_bytes()).into()
}

/// Message a client signs to prove it holds its private key.
pub fn challenge_message(nonce: &str) -> Vec<u8> {
    format!("modforge-save-cloud-auth-v1:{nonce}").into_bytes()
}

pub fn issue_token(secret: &[u8], client_id: &str, now: i64, ttl: i64) -> String {
    let claims = serde_json::json!({ "sub": client_id, "iat": now, "exp": now + ttl }).to_string();
    let body = B64.encode(claims);
    let mut mac = HmacSha256::new_from_slice(secret).expect("hmac key");
    mac.update(body.as_bytes());
    format!("{body}.{}", B64.encode(mac.finalize().into_bytes()))
}

/// Returns the client id when the token is authentic and unexpired.
pub fn verify_token(secret: &[u8], token: &str, now: i64) -> Option<String> {
    let (body, sig) = token.split_once('.')?;
    let sig = B64.decode(sig).ok()?;
    let mut mac = HmacSha256::new_from_slice(secret).ok()?;
    mac.update(body.as_bytes());
    mac.verify_slice(&sig).ok()?;
    let v: serde_json::Value = serde_json::from_slice(&B64.decode(body).ok()?).ok()?;
    if v.get("exp")?.as_i64()? <= now { return None; }
    Some(v.get("sub")?.as_str()?.to_string())
}

pub fn verify_signature(public_key_hex: &str, message: &[u8], signature_hex: &str) -> bool {
    use ed25519_dalek::{Signature, Verifier, VerifyingKey};
    let (Ok(pk), Ok(sig)) = (hex::decode(public_key_hex), hex::decode(signature_hex)) else { return false };
    let (Ok(pk), Ok(sig)) = (<[u8; 32]>::try_from(pk), <[u8; 64]>::try_from(sig)) else { return false };
    let Ok(vk) = VerifyingKey::from_bytes(&pk) else { return false };
    vk.verify(message, &Signature::from_bytes(&sig)).is_ok()
}
