//! Desktop side of cloud processing: consent, gating and secure transfer.
//!
//! Nothing is uploaded unless (1) the service lists the operation as `operational`, (2) the user has
//! seen the exact summary of what will leave the PC and confirmed it, and (3) the file on disk still
//! matches what the summary described. With no capability available this module refuses everything.
use crate::model::Identified;
use ed25519_dalek::{Signer, SigningKey};
use mf_db::SaveRecord;
use serde::Serialize;
use serde_json::Value;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Consent {
    pub host: String,
    pub operation: String,
    pub file_name: String,
    pub bytes: i64,
    pub blake3: String,
    pub game_id: String,
    pub platform: String,
    pub retention_hours: Option<i64>,
    pub max_upload_bytes: Option<u64>,
    pub leaves_pc: Vec<String>,
    pub stays_on_pc: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityView {
    pub id: String,
    pub state: String,
    pub note: String,
    pub available: bool,
}

pub fn host_of(base: &str) -> String {
    base.split("://").nth(1).unwrap_or(base).split('/').next().unwrap_or("").to_string()
}

pub fn capabilities_from(doc: &Value) -> Vec<CapabilityView> {
    doc.get("operations").and_then(|o| o.as_array()).map(|a| {
        a.iter().filter_map(|o| {
            let id = o.get("id")?.as_str()?.to_string();
            let state = o.get("state")?.as_str()?.to_string();
            Some(CapabilityView { available: state == "operational", note: o.get("note").and_then(|n| n.as_str()).unwrap_or("").into(), id, state })
        }).collect()
    }).unwrap_or_default()
}

/// Ok only if the service itself says the operation is operational right now.
pub fn gate(doc: &Value, operation: &str) -> Result<(), String> {
    match capabilities_from(doc).iter().find(|c| c.id == operation) {
        None => Err("The service does not offer that operation.".into()),
        Some(c) if c.available => Ok(()),
        Some(c) => Err(format!("This capability is not available ({}). Nothing was uploaded.", c.state)),
    }
}

pub fn consent(rec: &SaveRecord, operation: &str, base: &str, caps: &Value) -> Consent {
    Consent {
        host: host_of(base),
        operation: operation.into(),
        file_name: rec.name.clone(),
        bytes: rec.size,
        blake3: rec.blake3.clone(),
        game_id: rec.game_id.clone(),
        platform: rec.platform.clone(),
        retention_hours: caps.get("retentionSecs").and_then(|v| v.as_i64()).map(|s| (s + 3599) / 3600),
        max_upload_bytes: caps.get("maxUploadBytes").and_then(|v| v.as_u64()),
        leaves_pc: vec![
            format!("The complete save file “{}” ({} bytes).", rec.name, rec.size),
            "The game and platform it belongs to.".into(),
            "An anonymous client key (not your name, email or console account).".into(),
        ],
        stays_on_pc: vec![
            "Your original save file, which is never modified.".into(),
            "Your file paths, Windows username and other files.".into(),
            "Your backups.".into(),
        ],
    }
}

/// Everything that must hold before bytes leave the PC.
pub fn check_ready(rec: &SaveRecord, consent: &Consent, confirmed_hash: &str, path_hash: &str, size: u64) -> Result<(), String> {
    if rec.missing { return Err("That save is no longer on disk.".into()); }
    if confirmed_hash != consent.blake3 { return Err("The confirmation does not match this file. Nothing was uploaded.".into()); }
    if path_hash != consent.blake3 { return Err("The file changed since you reviewed it. Review it again.".into()); }
    if let Some(max) = consent.max_upload_bytes { if size > max { return Err(format!("The file is larger than this service accepts ({max} bytes).")); } }
    if rec.identified == Identified::NoMatch.as_str() { return Err("This file was not recognised as a save for a supported game.".into()); }
    Ok(())
}

pub struct Identity(SigningKey);
impl Identity {
    pub fn load_or_create(dir: &Path) -> std::io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let p = dir.join("identity.key");
        if let Ok(s) = std::fs::read_to_string(&p) {
            if let Ok(b) = hex::decode(s.trim()) {
                if let Ok(arr) = <[u8; 32]>::try_from(b) { return Ok(Self(SigningKey::from_bytes(&arr))); }
            }
        }
        let mut seed = [0u8; 32];
        rand::RngCore::fill_bytes(&mut rand::rngs::OsRng, &mut seed);
        std::fs::write(&p, hex::encode(seed))?;
        Ok(Self(SigningKey::from_bytes(&seed)))
    }
    pub fn public_hex(&self) -> String { hex::encode(self.0.verifying_key().to_bytes()) }
}

pub struct Session { pub client: reqwest::Client, pub base: String, pub token: String }

fn err(e: impl std::fmt::Display) -> String { format!("Cloud request failed: {e}") }
async fn ok_json(r: reqwest::Response) -> Result<Value, String> {
    let status = r.status();
    let v: Value = r.json().await.unwrap_or(Value::Null);
    if status.is_success() { Ok(v) } else {
        Err(v.pointer("/error/message").and_then(|m| m.as_str()).map(String::from).unwrap_or_else(|| format!("HTTP {status}")))
    }
}

pub fn http() -> Result<reqwest::Client, String> {
    reqwest::Client::builder().timeout(std::time::Duration::from_secs(60)).redirect(reqwest::redirect::Policy::none()).build().map_err(err)
}

pub async fn capabilities(client: &reqwest::Client, base: &str) -> Result<Value, String> {
    ok_json(client.get(format!("{base}/api/v1/processing/capabilities")).send().await.map_err(err)?).await
}

pub async fn login(client: reqwest::Client, base: &str, id: &Identity) -> Result<Session, String> {
    let reg = ok_json(client.post(format!("{base}/api/v1/clients/register")).json(&serde_json::json!({ "publicKey": id.public_hex() })).send().await.map_err(err)?).await?;
    let cid = reg["clientId"].as_str().ok_or("Bad register response")?.to_string();
    let ch = ok_json(client.post(format!("{base}/api/v1/auth/challenge")).json(&serde_json::json!({ "clientId": cid })).send().await.map_err(err)?).await?;
    let nonce = ch["nonce"].as_str().ok_or("Bad challenge response")?.to_string();
    let sig = id.0.sign(format!("modforge-save-cloud-auth-v1:{nonce}").as_bytes());
    let t = ok_json(client.post(format!("{base}/api/v1/auth/token")).json(&serde_json::json!({ "clientId": cid, "nonce": nonce, "signature": hex::encode(sig.to_bytes()) })).send().await.map_err(err)?).await?;
    Ok(Session { client, base: base.into(), token: t["accessToken"].as_str().ok_or("No token")?.into() })
}

impl Session {
    pub async fn submit(&self, operation: &str, game: &str, platform: &str, bytes: Vec<u8>) -> Result<Value, String> {
        let job = ok_json(self.client.post(format!("{}/api/v1/jobs", self.base)).bearer_auth(&self.token)
            .json(&serde_json::json!({ "operation": operation, "game": game, "platform": platform })).send().await.map_err(err)?).await?;
        let id = job["id"].as_str().ok_or("Bad job response")?.to_string();
        match ok_json(self.client.put(format!("{}/api/v1/jobs/{id}/input", self.base)).bearer_auth(&self.token).body(bytes).send().await.map_err(err)?).await {
            Ok(j) => Ok(j),
            Err(e) => { let _ = self.delete(&id).await; Err(e) } // never leave an empty job behind
        }
    }
    pub async fn job(&self, id: &str) -> Result<Value, String> {
        ok_json(self.client.get(format!("{}/api/v1/jobs/{id}", self.base)).bearer_auth(&self.token).send().await.map_err(err)?).await
    }
    pub async fn delete(&self, id: &str) -> Result<(), String> {
        let _ = self.client.post(format!("{}/api/v1/jobs/{id}/cancel", self.base)).bearer_auth(&self.token).send().await;
        let r = self.client.delete(format!("{}/api/v1/jobs/{id}", self.base)).bearer_auth(&self.token).send().await.map_err(err)?;
        if r.status().is_success() { Ok(()) } else { Err(format!("HTTP {}", r.status())) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rec() -> SaveRecord {
        SaveRecord { id: "i".into(), platform: "pc".into(), game_id: "gta5-legacy".into(), adapter_id: "a".into(), name: "SGTA50000".into(), path: "p".into(),
            origin: "scan".into(), imported_from: None, size: 100, blake3: "h".into(), modified: None, identified: "matches".into(), note: String::new(),
            missing: false, first_seen_at: "t".into(), last_seen_at: "t".into() }
    }
    fn caps(state: &str) -> Value { json!({ "operations": [{ "id": "ps5_save_process", "state": state, "note": "n" }], "retentionSecs": 86400, "maxUploadBytes": 1000 }) }

    #[test]
    fn unavailable_capability_blocks_upload() {
        let e = gate(&caps("capability_unavailable"), "ps5_save_process").unwrap_err();
        assert!(e.contains("Nothing was uploaded"));
        assert!(gate(&caps("operational"), "ps5_save_process").is_ok());
        assert!(gate(&caps("operational"), "other").is_err());
        assert!(gate(&json!({}), "x").is_err());
    }
    #[test]
    fn consent_says_what_leaves_and_what_stays() {
        let c = consent(&rec(), "ps5_save_process", "https://api.example.com/", &caps("operational"));
        assert_eq!(c.host, "api.example.com");
        assert_eq!(c.retention_hours, Some(24));
        assert!(c.leaves_pc[0].contains("SGTA50000"));
        assert!(c.stays_on_pc.iter().any(|s| s.contains("never modified")));
    }
    #[test]
    fn readiness_checks() {
        let r = rec();
        let c = consent(&r, "op", "https://h", &caps("operational"));
        assert!(check_ready(&r, &c, "h", "h", 100).is_ok());
        assert!(check_ready(&r, &c, "other", "h", 100).is_err(), "confirmation for a different file");
        assert!(check_ready(&r, &c, "h", "changed", 100).is_err(), "file changed after review");
        assert!(check_ready(&r, &c, "h", "h", 5000).is_err(), "too large");
        let mut m = r.clone(); m.missing = true;
        assert!(check_ready(&m, &c, "h", "h", 100).is_err());
        let mut n = r.clone(); n.identified = "no_match".into();
        assert!(check_ready(&n, &c, "h", "h", 100).is_err());
    }
    #[test]
    fn identity_persists() {
        let d = tempfile::tempdir().unwrap();
        let a = Identity::load_or_create(d.path()).unwrap().public_hex();
        assert_eq!(a, Identity::load_or_create(d.path()).unwrap().public_hex());
        assert_eq!(a.len(), 64);
    }

    /// End-to-end against a locally running service started with SAVECLOUD_ENABLE_TEST_OPS=1 and a worker.
    /// Run: SAVECLOUD_TEST_URL=http://127.0.0.1:8787 cargo test -p mf-saves e2e -- --ignored
    #[tokio::test]
    #[ignore]
    async fn e2e_against_local_service() {
        let base = std::env::var("SAVECLOUD_TEST_URL").expect("SAVECLOUD_TEST_URL");
        let d = tempfile::tempdir().unwrap();
        let id = Identity::load_or_create(d.path()).unwrap();
        let c = http().unwrap();
        let caps = capabilities(&c, &base).await.unwrap();
        gate(&caps, "echo").expect("echo not enabled on the service");
        assert!(gate(&caps, "ps5_save_process").is_err(), "PS5 must stay unavailable");
        let s = login(c, &base, &id).await.unwrap();
        let job = s.submit("echo", "gta5-legacy", "pc", b"hello world".to_vec()).await.unwrap();
        let jid = job["id"].as_str().unwrap().to_string();
        let mut done = Value::Null;
        for _ in 0..30 { tokio::time::sleep(std::time::Duration::from_millis(500)).await; done = s.job(&jid).await.unwrap(); if done["state"] == "succeeded" { break; } }
        assert_eq!(done["state"], "succeeded", "{done}");
        assert_eq!(done["result"]["blake3"], blake3::hash(b"hello world").to_hex().to_string());
        s.delete(&jid).await.unwrap();
        assert!(s.job(&jid).await.is_err(), "deleted job must be gone");
    }
}
