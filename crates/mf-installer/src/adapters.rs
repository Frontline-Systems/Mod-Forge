//! Per-game installation adapters. Each game states what ModForge has verified about how its mods are laid out.
//! Only GTA V Legacy has rules. Enhanced and RDR2 have adapters that exist so the UI and installer can say exactly why they
//! are unavailable; they claim no layout, because none has been verified, and they never enable installs.
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutRule {
    /// First path segment (folder) or a file pattern such as `x64*.rpf` at the package root.
    pub pattern: &'static str,
    pub meaning: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdapterInfo {
    pub game_id: &'static str,
    pub name: &'static str,
    /// "experimental" (installs enabled, tested on simulated folders only) or "unavailable".
    pub status: &'static str,
    pub reason: &'static str,
    /// Folder inside the game folder that mods are installed into, when installs are enabled.
    pub install_root: Option<&'static str>,
    pub rules: Vec<LayoutRule>,
}

pub fn adapter(game_id: &str) -> AdapterInfo {
    match game_id {
        "gta5-legacy" => AdapterInfo {
            game_id: "gta5-legacy", name: "GTA V Legacy", status: "experimental",
            reason: "Installs into the mods folder only. Verified against simulated game folders, not a real install.",
            install_root: Some("mods"),
            rules: vec![
                LayoutRule { pattern: "update/", meaning: "Update archive content, mirrored inside the mods folder" },
                LayoutRule { pattern: "x64/", meaning: "Game archive content (x64 folder), mirrored inside the mods folder" },
                LayoutRule { pattern: "x64*.rpf", meaning: "A root x64 archive, mirrored inside the mods folder" },
            ],
        },
        "gta5-enhanced" => AdapterInfo {
            game_id: "gta5-enhanced", name: "GTA V Enhanced", status: "unavailable",
            reason: "Enhanced may use a different file structure and nothing has been tested on it. No layout rules are claimed and installs are refused.",
            install_root: None, rules: vec![],
        },
        "rdr2" => AdapterInfo {
            game_id: "rdr2", name: "Red Dead Redemption 2", status: "unavailable",
            reason: "Red Dead Redemption 2 mod layouts have not been verified. No layout rules are claimed and installs are refused.",
            install_root: None, rules: vec![],
        },
        _ => AdapterInfo { game_id: "", name: "Unknown game", status: "unavailable", reason: "ModForge does not know this game.", install_root: None, rules: vec![] },
    }
}

pub fn adapters() -> Vec<AdapterInfo> {
    ["gta5-legacy", "gta5-enhanced", "rdr2"].iter().map(|g| adapter(g)).collect()
}

/// Does `rel` (forward-slash, relative to the package root) match one of the game's verified layout rules?
pub fn matches_rule(game_id: &str, rel: &str) -> Option<&'static str> {
    let lower = rel.to_ascii_lowercase();
    adapter(game_id).rules.into_iter().find_map(|r| {
        let hit = if let Some(dir) = r.pattern.strip_suffix('/') {
            lower.starts_with(&format!("{dir}/"))
        } else {
            // `x64*.rpf` at the root only
            let (head, tail) = r.pattern.split_once('*').unwrap_or((r.pattern, ""));
            !lower.contains('/') && lower.starts_with(head) && lower.ends_with(tail)
        };
        hit.then_some(r.meaning)
    })
}
