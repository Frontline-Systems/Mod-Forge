//! Game detection. Every supported game is a `GameAdapter` that validates a
//! folder against file markers. Detection only reads; it never writes.

mod adapters;
mod locate;

pub use adapters::{adapters, adapter_for};
pub use locate::{parse_epic_manifest, parse_steam_libraries, StaticLocator, SystemLocator};

use mf_core::safety;
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub label: String,
    pub passed: bool,
    /// A failed required check makes the folder invalid; optional ones are informational.
    pub required: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Validation {
    pub valid: bool,
    pub checks: Vec<Check>,
}

impl Validation {
    pub fn from_checks(checks: Vec<Check>) -> Self {
        let valid = checks.iter().all(|c| c.passed || !c.required);
        Validation { valid, checks }
    }
}

pub trait GameAdapter: Send + Sync {
    fn info(&self) -> GameInfo;
    /// Inspect a folder. Read-only.
    fn validate(&self, dir: &Path) -> Validation;
}

/// Where a candidate folder came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    Steam,
    Epic,
    Rockstar,
    FiveM,
    Common,
    Manual,
}

impl Origin {
    pub fn as_str(&self) -> &'static str {
        match self {
            Origin::Steam => "steam",
            Origin::Epic => "epic",
            Origin::Rockstar => "rockstar",
            Origin::FiveM => "fivem",
            Origin::Common => "common",
            Origin::Manual => "manual",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Candidate {
    pub path: PathBuf,
    pub origin: Origin,
}

pub trait Locator {
    /// Folders that might be a game install. Implementations only read.
    fn candidates(&self) -> Vec<Candidate>;
}

#[derive(Debug, Clone)]
pub struct Detected {
    pub game_id: &'static str,
    pub path: PathBuf,
    pub origin: Origin,
    pub validation: Validation,
}

/// Run every adapter against every candidate folder. Results are de-duplicated
/// by game and resolved path.
pub fn detect(locator: &dyn Locator) -> Vec<Detected> {
    let adapters = adapters();
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut out = Vec::new();
    for c in locator.candidates() {
        if !c.path.is_dir() {
            continue;
        }
        let key_path = safety::canonical(&c.path).unwrap_or_else(|_| c.path.clone()).to_string_lossy().to_lowercase();
        for a in &adapters {
            let v = a.validate(&c.path);
            if v.valid && seen.insert((a.info().id.to_string(), key_path.clone())) {
                tracing::info!(game = a.info().id, origin = c.origin.as_str(), path = %c.path.display(), "game installation detected");
                out.push(Detected { game_id: a.info().id, path: c.path.clone(), origin: c.origin, validation: v });
            }
        }
    }
    tracing::info!(found = out.len(), "game detection finished");
    out
}

#[cfg(test)]
mod tests;
