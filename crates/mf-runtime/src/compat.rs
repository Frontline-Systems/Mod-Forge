//! Game version detection and the compatibility decision. Unknown builds are never assumed to work.
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildFingerprint { pub size: u64, pub blake3: String }

/// Fingerprint an executable the user owns. Read-only.
pub fn fingerprint_file(path: &Path) -> std::io::Result<BuildFingerprint> {
    let bytes = std::fs::read(path)?;
    Ok(BuildFingerprint { size: bytes.len() as u64, blake3: blake3::hash(&bytes).to_hex().to_string() })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownBuild { pub game: String, pub edition: String, pub build_hash: String, pub label: String }

/// Builds that have actually been verified. Ships EMPTY: entries are added only after a real in-game test.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BuildRegistry { pub builds: Vec<KnownBuild> }

impl BuildRegistry {
    pub fn from_json(s: &str) -> Result<Self, String> { serde_json::from_str(s).map_err(|e| e.to_string()) }
    pub fn find(&self, game: &str, edition: &str, hash: &str) -> Option<&KnownBuild> {
        self.builds.iter().find(|b| b.game == game && b.edition == edition && b.build_hash == hash)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind", content = "reason")]
pub enum Verdict {
    /// Verified build, Story Mode: reads and writes allowed.
    Supported,
    /// Not verified: read-only diagnostics, writes refused.
    UnknownBuild(String),
    /// Hard stop: nothing is touched.
    Blocked(String),
}

impl Verdict {
    pub fn allows_write(&self) -> bool { matches!(self, Verdict::Supported) }
    pub fn allows_read(&self) -> bool { !matches!(self, Verdict::Blocked(_)) }
}

pub fn decide(reg: &BuildRegistry, info: &crate::backend::GameInfo) -> Verdict {
    if info.game != "gta5" { return Verdict::Blocked("This game is not supported.".into()); }
    if info.online { return Verdict::Blocked("Online play detected. ModForge Core Runtime is Story Mode only.".into()); }
    if info.edition != "legacy" { return Verdict::Blocked("Only GTA V Legacy is supported at present.".into()); }
    if info.battleye_active { return Verdict::Blocked("Anti-cheat is active. ModForge never works alongside it; use Rockstar's own Story Mode setting.".into()); }
    if !info.story_verified { return Verdict::UnknownBuild("Story Mode has not been confirmed in-game, so writes stay off.".into()); }
    if !info.natives_available { return Verdict::UnknownBuild("No supported native access is available, so values cannot be read or changed yet.".into()); }
    match reg.find(&info.game, &info.edition, &info.build_hash) {
        Some(_) => Verdict::Supported,
        None => Verdict::UnknownBuild("This game build has not been verified with ModForge yet.".into()),
    }
}
