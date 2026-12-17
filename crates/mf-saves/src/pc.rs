//! Finding PC save folders and files. Read-only.
use crate::adapters::{self, SaveAdapter, MAX_SAVE_BYTES};
use mf_core::{IoContext, Result};
use serde::Serialize;
use std::path::{Path, PathBuf};

pub struct PcGameDef {
    pub game_id: &'static str,
    pub name: &'static str,
    /// Under the user's Documents folder, per community documentation.
    pub profiles: &'static [&'static str],
}

pub const GAMES: &[PcGameDef] = &[
    PcGameDef { game_id: "gta5-legacy", name: "Grand Theft Auto V Legacy", profiles: &["Rockstar Games", "GTA V", "Profiles"] },
    PcGameDef { game_id: "gta5-enhanced", name: "Grand Theft Auto V Enhanced", profiles: &["Rockstar Games", "GTAV Enhanced", "Profiles"] },
    PcGameDef { game_id: "rdr2", name: "Red Dead Redemption 2", profiles: &["Rockstar Games", "Red Dead Redemption 2", "Profiles"] },
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub game_id: String,
    pub name: String,
    pub path: PathBuf,
    pub exists: bool,
}

/// Default save folders for each supported PC game. They are candidates: nothing is assumed to exist.
pub fn candidates(documents: &Path) -> Vec<Candidate> {
    GAMES
        .iter()
        .map(|g| {
            let mut p = documents.to_path_buf();
            p.extend(g.profiles);
            Candidate { game_id: g.game_id.into(), name: g.name.into(), exists: p.is_dir(), path: p }
        })
        .collect()
}

/// The Rockstar Games folder under Documents. Exports are never allowed to land inside it.
pub fn rockstar_root(documents: &Path) -> PathBuf {
    documents.join("Rockstar Games")
}

fn plain_files(dir: &Path, adapter: &dyn SaveAdapter, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let Ok(meta) = std::fs::symlink_metadata(e.path()) else { continue };
        if meta.is_file() && meta.len() <= MAX_SAVE_BYTES && adapter.accepts_name(&e.file_name().to_string_lossy()) {
            out.push(e.path());
        }
        if out.len() >= 2000 {
            return;
        }
    }
}

/// Save files in `dir` and in its immediate sub-folders (a Profiles folder holds one folder per account).
/// Symbolic links are skipped.
pub fn find_saves(game_id: &str, dir: &Path) -> Result<Vec<PathBuf>> {
    let adapter = adapters::pc_for_game(game_id).ok_or_else(|| mf_core::Error::Invalid("Unknown PC game".into()))?;
    let mut out = Vec::new();
    plain_files(dir, adapter.as_ref(), &mut out);
    let rd = std::fs::read_dir(dir).ctx(|| format!("Could not read {}", dir.display()))?;
    for e in rd.flatten() {
        if let Ok(meta) = std::fs::symlink_metadata(e.path()) {
            if meta.is_dir() {
                plain_files(&e.path(), adapter.as_ref(), &mut out);
            }
        }
    }
    out.sort();
    Ok(out)
}
