use crate::{Check, GameAdapter, GameInfo, Validation};
use std::path::Path;

fn file(dir: &Path, name: &str) -> bool {
    dir.join(name).is_file()
}
fn folder(dir: &Path, name: &str) -> bool {
    dir.join(name).is_dir()
}
fn check(label: &str, passed: bool, required: bool) -> Check {
    Check { label: label.to_string(), passed, required }
}

/// GTA V Legacy: `GTA5.exe` present and the Enhanced executable absent.
pub struct Gta5Legacy;
/// GTA V Enhanced: identified by `GTA5_Enhanced.exe`.
pub struct Gta5Enhanced;
pub struct Rdr2;
pub struct FiveM;

impl GameAdapter for Gta5Legacy {
    fn info(&self) -> GameInfo {
        GameInfo {
            id: "gta5-legacy",
            name: "Grand Theft Auto V Legacy",
            description: "The original PC release of Grand Theft Auto V.",
        }
    }
    fn validate(&self, dir: &Path) -> Validation {
        Validation::from_checks(vec![
            check("GTA5.exe found", file(dir, "GTA5.exe"), true),
            check("GTA5_Enhanced.exe not present", !file(dir, "GTA5_Enhanced.exe"), true),
            check("PlayGTAV.exe found", file(dir, "PlayGTAV.exe"), false),
            check("x64a.rpf found", file(dir, "x64a.rpf"), false),
            check("update folder found", folder(dir, "update"), false),
        ])
    }
}

impl GameAdapter for Gta5Enhanced {
    fn info(&self) -> GameInfo {
        GameInfo {
            id: "gta5-enhanced",
            name: "Grand Theft Auto V Enhanced",
            description: "The Enhanced edition of Grand Theft Auto V for PC.",
        }
    }
    fn validate(&self, dir: &Path) -> Validation {
        Validation::from_checks(vec![
            check("GTA5_Enhanced.exe found", file(dir, "GTA5_Enhanced.exe"), true),
            check("PlayGTAV.exe found", file(dir, "PlayGTAV.exe"), false),
            check("x64a.rpf found", file(dir, "x64a.rpf"), false),
        ])
    }
}

impl GameAdapter for Rdr2 {
    fn info(&self) -> GameInfo {
        GameInfo { id: "rdr2", name: "Red Dead Redemption 2", description: "Red Dead Redemption 2 for PC." }
    }
    fn validate(&self, dir: &Path) -> Validation {
        Validation::from_checks(vec![
            check("RDR2.exe found", file(dir, "RDR2.exe"), true),
            check("PlayRDR2.exe found", file(dir, "PlayRDR2.exe"), false),
            check("x64 folder found", folder(dir, "x64"), false),
        ])
    }
}

impl GameAdapter for FiveM {
    fn info(&self) -> GameInfo {
        GameInfo { id: "fivem", name: "FiveM", description: "The FiveM multiplayer client for GTA V." }
    }
    fn validate(&self, dir: &Path) -> Validation {
        Validation::from_checks(vec![
            check("FiveM.exe found", file(dir, "FiveM.exe"), true),
            check("FiveM.app folder found", folder(dir, "FiveM.app"), false),
        ])
    }
}

pub fn adapters() -> Vec<Box<dyn GameAdapter>> {
    vec![Box::new(Gta5Legacy), Box::new(Gta5Enhanced), Box::new(Rdr2), Box::new(FiveM)]
}

pub fn adapter_for(game_id: &str) -> Option<Box<dyn GameAdapter>> {
    adapters().into_iter().find(|a| a.info().id == game_id)
}
