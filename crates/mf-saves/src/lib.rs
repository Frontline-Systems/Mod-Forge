//! Save Studio engine (Phase 3). Reuses `mf-backup` for backup and restore; adds save-specific
//! detection, inspection, import, export and comparison. Adapters hold all game knowledge.
//!
//! Rules this crate keeps: originals are read-only; nothing is decrypted; unknown data is never
//! shown as if it were understood; a feature is "not supported" until it passes tests on real data.

pub mod adapters;
pub mod compare;
pub mod blocks;
pub mod decode;
pub mod edit;
pub mod sgta;
pub mod poc;
pub mod model;
pub mod pc;
pub mod report;
pub mod service;

pub use model::*;
pub use service::*;

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capability {
    pub id: &'static str,
    pub label: &'static str,
    pub support: Support,
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameCapabilities {
    pub game_id: &'static str,
    pub name: &'static str,
    pub edition: &'static str,
    pub capabilities: Vec<Capability>,
}

/// Each PC game's declared capabilities. One entry per game and edition, so a new game is one more entry
/// here plus an adapter, with no change to the interface. Nothing is "supported" without tests on real data.
pub fn pc_capabilities() -> Vec<GameCapabilities> {
    use Support::*;
    let cap = |id, label, support, note: &str| Capability { id, label, support, note: note.into() };
    let gta = |game_id, name, edition| GameCapabilities {
        game_id, name, edition,
        capabilities: vec![
            cap("detect", "Save detection", Experimental, "Documents-based default folder from community documentation, plus folders you choose."),
            cap("format", "Format identification", Experimental, "File name, header and data length are checked against a third-party layout description."),
            cap("metadata", "Metadata extraction", ReadOnly, "Header version, save title and title hash only. Everything else is in the encrypted data."),
            cap("read", "Reading game values", NotSupported, "The game data is encrypted. ModForge does not decrypt it."),
            cap("edit", "Editing", NotSupported, "Waits for a validated format and the cryptographic requirements."),
            cap("validate", "Validation", NotSupported, "No validated checks exist beyond the header and length checks above."),
            cap("write", "Writing", NotSupported, "No save is ever rewritten. Only whole-file restores from a verified backup are made."),
            cap("backup", "Backup and restoration", Experimental, "Whole-file, through the shared verified backup engine."),
        ],
    };
    vec![
        gta("gta5-legacy", "Grand Theft Auto V", "Legacy"),
        gta("gta5-enhanced", "Grand Theft Auto V", "Enhanced"),
        GameCapabilities {
            game_id: "rdr2", name: "Red Dead Redemption 2", edition: "PC",
            capabilities: vec![
                cap("detect", "Save detection", Experimental, "By file name in the Documents-based default folder, plus folders you choose."),
                cap("format", "Format identification", ReadOnly, "File name only. The internal layout is not validated."),
                cap("metadata", "Metadata extraction", NotSupported, "Layout not validated."),
                cap("read", "Reading game values", NotSupported, "Not validated."),
                cap("edit", "Editing", NotSupported, "Not validated."),
                cap("validate", "Validation", NotSupported, "Not validated."),
                cap("write", "Writing", NotSupported, "No save is ever rewritten."),
                cap("backup", "Backup and restoration", Experimental, "Whole-file, through the shared verified backup engine."),
            ],
        },
    ]
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod capability_tests {
    use super::*;
    #[test]
    fn no_pc_game_claims_editing_and_editions_stay_separate() {
        let c = pc_capabilities();
        assert_eq!(c.len(), 3);
        assert!(c.iter().all(|g| g.capabilities.iter().filter(|x| matches!(x.id, "edit" | "write")).all(|x| x.support == Support::NotSupported)));
        assert!(c.iter().any(|g| g.game_id == "gta5-legacy") && c.iter().any(|g| g.game_id == "gta5-enhanced"));
        assert!(c.iter().all(|g| g.capabilities.len() == 8));
    }
}

#[cfg(test)]
mod dump {
    /// `cargo test -p mf-saves dump_pc_capabilities -- --ignored --nocapture` prints the real declarations for the browser preview.
    #[test]
    #[ignore]
    fn dump_pc_capabilities() {
        println!("JSON>>{}", serde_json::to_string(&super::pc_capabilities()).unwrap());
    }
}
