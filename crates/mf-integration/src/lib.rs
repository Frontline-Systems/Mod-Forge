//! The game integration contract. One integration is one data file describing one game: how to recognise it,
//! where its saves and configuration live, what its mods may touch, and how far each ModForge feature is
//! supported. The core never contains a game's name; adding a game means adding a file (see
//! docs/GAME_INTEGRATION_SDK.md).
//!
//! Phase 1 establishes and validates the contract. Phase 2 moves detection and the feature modules onto it.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const SCHEMA: u32 = 1;

/// The features an integration must state a position on. Leaving one out is an error, so a gap is never silent.
pub const FEATURES: &[&str] = &["launch", "saves.manage", "saves.edit", "graphics", "mods", "files", "performance", "repair", "backups"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Level {
    /// Works and has been confirmed on the real game.
    Supported,
    /// Works in tests; not confirmed on the real game.
    Experimental,
    /// Shows information only and never writes.
    ReadOnly,
    /// Does not exist for this game. The interface must not offer it.
    Unavailable,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Feature { pub level: Level, pub note: String }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Detection {
    /// Files that must all exist, relative to the game folder.
    pub required_files: Vec<String>,
    /// Files that must not exist (used to tell editions apart).
    #[serde(default)]
    pub forbidden_files: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Base { Documents, LocalAppData, RoamingAppData, GameFolder }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Location { pub base: Base, pub path: String }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModRules {
    /// Mods may only be written beneath these folders, relative to the game folder.
    pub write_roots: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Integration {
    pub schema: u32,
    pub id: String,
    pub name: String,
    pub stores: Vec<String>,
    pub detection: Detection,
    /// Game builds this has been confirmed on. Empty means none, and `supported` may not be claimed anywhere.
    #[serde(default)]
    pub verified_builds: Vec<String>,
    #[serde(default)]
    pub save_locations: Vec<Location>,
    #[serde(default)]
    pub config_files: Vec<Location>,
    #[serde(default)]
    pub mods: Option<ModRules>,
    pub features: BTreeMap<String, Feature>,
    /// Multiplayer executables or services this integration must never touch.
    #[serde(default)]
    pub multiplayer_excluded: Vec<String>,
}

fn id_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A path must stay inside its base: relative, forward slashes, no `..`, drive letters or empty parts.
fn rel_ok(s: &str) -> bool {
    !s.is_empty() && !s.contains(['\\', ':', '\0', '*', '?', '"', '<', '>', '|'])
        && s.split('/').all(|p| !p.is_empty() && p != "." && p != ".." && !p.ends_with(['.', ' ']))
}

impl Integration {
    pub fn parse(json: &str) -> Result<Integration, String> {
        let i: Integration = serde_json::from_str(json).map_err(|e| format!("not a valid integration file: {e}"))?;
        i.check()?;
        Ok(i)
    }

    fn check(&self) -> Result<(), String> {
        let bad = |m: String| Err(format!("{}: {m}", self.id));
        if self.schema != SCHEMA { return bad(format!("schema {} is not supported (expected {SCHEMA})", self.schema)); }
        if !id_ok(&self.id) { return bad("id must be lowercase letters, digits and dashes".into()); }
        if self.name.trim().is_empty() { return bad("name is empty".into()); }
        if self.detection.required_files.is_empty() { return bad("detection needs at least one required file".into()); }
        let mods = self.mods.iter().flat_map(|m| m.write_roots.iter());
        let paths = self.detection.required_files.iter().chain(&self.detection.forbidden_files)
            .chain(self.save_locations.iter().map(|l| &l.path)).chain(self.config_files.iter().map(|l| &l.path)).chain(mods);
        for p in paths { if !rel_ok(p) { return bad(format!("'{p}' is not a safe relative path")); } }
        let known: BTreeSet<&str> = FEATURES.iter().copied().collect();
        for f in FEATURES { if !self.features.contains_key(*f) { return bad(format!("does not say whether '{f}' is supported")); } }
        for (k, f) in &self.features {
            if !known.contains(k.as_str()) { return bad(format!("unknown feature '{k}'")); }
            if f.note.trim().is_empty() { return bad(format!("feature '{k}' needs a note")); }
            if f.level == Level::Supported && self.verified_builds.is_empty() { return bad(format!("'{k}' cannot be 'supported' without a verified game build")); }
        }
        let writes = |k: &str| matches!(self.level(k), Level::Supported | Level::Experimental);
        if writes("mods") && self.mods.as_ref().is_none_or(|m| m.write_roots.is_empty()) { return bad("mods are enabled but no write folder is defined".into()); }
        if self.level("saves.manage") != Level::Unavailable && self.save_locations.is_empty() { return bad("saves are enabled but no save location is defined".into()); }
        if self.level("graphics") != Level::Unavailable && self.config_files.is_empty() { return bad("graphics is enabled but no configuration file is defined".into()); }
        Ok(())
    }

    pub fn level(&self, feature: &str) -> Level {
        self.features.get(feature).map(|f| f.level).unwrap_or(Level::Unavailable)
    }
}

const BUILT_IN: &[&str] = &[
    include_str!("../integrations/gta5-legacy.json"),
    include_str!("../integrations/gta5-enhanced.json"),
    include_str!("../integrations/rdr2.json"),
];

/// Every integration shipped with this build, in priority order.
pub fn built_in() -> Result<Vec<Integration>, String> {
    let all: Vec<Integration> = BUILT_IN.iter().map(|j| Integration::parse(j)).collect::<Result<_, _>>()?;
    let mut seen = BTreeSet::new();
    for i in &all { if !seen.insert(i.id.clone()) { return Err(format!("two integrations use the id '{}'", i.id)); } }
    Ok(all)
}

#[cfg(test)]
mod tests;
