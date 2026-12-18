//! The only door to the game. Everything above this trait is game-agnostic.
use mf_core::{Error, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Character { Michael, Franklin, Trevor, Unknown }

/// Supported live values. Each one is added only after it has been read and verified in a real game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ValueId { Cash }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameInfo {
    pub game: String,
    pub edition: String,
    pub online: bool,
    pub battleye_active: bool,
    /// Build fingerprint reported by the in-game side (see compat::BuildFingerprint).
    pub build_hash: String,
    /// True for the test backend. Surfaced to the UI so synthetic data is never mistaken for a real game.
    pub synthetic: bool,
    /// True only when the in-game side has positively confirmed Story Mode. Unknown is false: fail closed.
    #[serde(default)]
    pub story_verified: bool,
    /// Whether the in-game side can reach game natives at all. False until a legitimate native provider exists.
    #[serde(default)]
    pub natives_available: bool,
}

pub trait GameBackend {
    fn info(&mut self) -> Result<GameInfo>;
    fn active_character(&mut self) -> Result<Character>;
    fn read(&mut self, who: Character, v: ValueId) -> Result<i64>;
    fn write(&mut self, who: Character, v: ValueId, value: i64) -> Result<()>;
}

/// Synthetic backend for tests and previews. Not a game.
#[derive(Debug, Clone)]
pub struct MockBackend { pub info: GameInfo, pub active: Character, pub cash: [i64; 3] }

impl MockBackend {
    pub fn new() -> Self {
        Self {
            info: GameInfo { game: "gta5".into(), edition: "legacy".into(), online: false, battleye_active: false, build_hash: "mock".into(), synthetic: true, story_verified: true, natives_available: true },
            active: Character::Franklin,
            cash: [1_000, 2_000, 3_000],
        }
    }
    fn idx(c: Character) -> Result<usize> {
        match c { Character::Michael => Ok(0), Character::Franklin => Ok(1), Character::Trevor => Ok(2), Character::Unknown => Err(Error::Invalid("The active character is not known.".into())) }
    }
}
impl Default for MockBackend { fn default() -> Self { Self::new() } }

impl GameBackend for MockBackend {
    fn info(&mut self) -> Result<GameInfo> { Ok(self.info.clone()) }
    fn active_character(&mut self) -> Result<Character> { Ok(self.active) }
    fn read(&mut self, who: Character, _v: ValueId) -> Result<i64> { Ok(self.cash[Self::idx(who)?]) }
    fn write(&mut self, who: Character, _v: ValueId, value: i64) -> Result<()> { self.cash[Self::idx(who)?] = value; Ok(()) }
}
