//! Looks at an inspected package and suggests where it belongs. Suggestions only: nothing here installs or writes.
//! Everything is derived from the package's own file names, what the author declared, and each game adapter's verified rules.
use crate::adapters::{self, matches_rule};
use crate::package::PackageReport;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameGuess {
    pub game_id: String,
    pub name: String,
    /// "declared" (the package author says so, unverified) or "layout" (file layout matches the game's verified rules).
    pub basis: &'static str,
    pub supported: bool,
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Placement {
    pub rel: String,
    /// Where the file would go, relative to the game's mods folder, or None when no rule recognises it.
    pub target: Option<String>,
    pub meaning: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    /// "recognised" (every file matches a rule), "partly" or "unrecognised".
    pub layout: &'static str,
    pub detected: Vec<GameGuess>,
    pub placements: Vec<Placement>,
    pub recognised: usize,
    pub unrecognised: usize,
    /// Native plugins and scripts belong in the game folder itself, which the installer does not write to.
    pub outside_mods_folder: Vec<String>,
    pub notes: Vec<String>,
    /// Folders a manual placement can use for the selected game.
    pub wizard_roots: Vec<String>,
    pub needs_wizard: bool,
}

const NATIVE: &[&str] = &["asi", "dll", "lua", "cs", "vb", "ini", "exe"];

fn ext(rel: &str) -> String {
    rel.rsplit('.').next().filter(|e| !e.contains('/')).map(|e| e.to_ascii_lowercase()).unwrap_or_default()
}

/// `selected_game` is the installation the user is looking at; `known` lists every game id ModForge has an adapter for.
pub fn suggest(report: &PackageReport, selected_game: &str) -> Suggestion {
    let mut detected: Vec<GameGuess> = Vec::new();
    if let Some(m) = &report.manifest {
        for e in &m.editions {
            let a = adapters::adapter(e);
            if a.game_id.is_empty() { continue; }
            detected.push(GameGuess { game_id: a.game_id.into(), name: a.name.into(), basis: "declared", supported: a.status == "experimental",
                note: "Declared by the package author, not verified.".into() });
        }
    }
    let legacy = adapters::adapter("gta5-legacy");
    let mut placements = Vec::new();
    let (mut recognised, mut unrecognised) = (0usize, 0usize);
    let mut outside: Vec<String> = Vec::new();
    for f in &report.files {
        let meaning = matches_rule(selected_game, &f.rel);
        if meaning.is_some() { recognised += 1; } else { unrecognised += 1; }
        if meaning.is_none() && NATIVE.contains(&ext(&f.rel).as_str()) && !f.rel.contains('/') && ext(&f.rel) != "ini" {
            outside.push(f.rel.clone());
        }
        if placements.len() < 60 {
            placements.push(Placement { rel: f.rel.clone(), target: meaning.map(|_| format!("mods/{}", f.rel)), meaning });
        }
    }
    let legacy_hits = report.files.iter().filter(|f| matches_rule("gta5-legacy", &f.rel).is_some()).count();
    if legacy_hits > 0 && !detected.iter().any(|d| d.game_id == "gta5-legacy") {
        detected.push(GameGuess { game_id: "gta5-legacy".into(), name: legacy.name.into(), basis: "layout", supported: true,
            note: format!("{legacy_hits} file(s) use the update/ or x64 folder layout this game's mods folder mirrors.") });
    }
    let mut notes = Vec::new();
    if legacy_hits > 0 {
        notes.push("Folder layout alone cannot tell GTA V Legacy from Enhanced, so ModForge only suggests the game you have selected. Check that the mod says it supports it.".to_string());
    }
    if detected.iter().any(|d| !d.supported) {
        notes.push("The package declares a game ModForge cannot install for yet. That does not stop you importing it for later.".to_string());
    }
    if !detected.is_empty() && !detected.iter().any(|d| d.game_id == selected_game) {
        notes.push("The package does not mention the game you have selected. Importing is blocked if it declares other games only.".to_string());
    }
    if !outside.is_empty() {
        notes.push(format!("{} file(s) look like plugins or scripts that go in the game folder itself. The installer only writes into the mods folder, so these must be placed by hand and are not tracked.", outside.len()));
    }
    let a = adapters::adapter(selected_game);
    if a.status != "experimental" {
        notes.push(format!("{}: {}", a.name, a.reason));
    }
    let layout = if unrecognised == 0 && recognised > 0 { "recognised" } else if recognised > 0 { "partly" } else { "unrecognised" };
    let wizard_roots = a.rules.iter().filter_map(|r| r.pattern.strip_suffix('/')).map(|s| s.to_string()).collect();
    Suggestion { layout, detected, placements, recognised, unrecognised, outside_mods_folder: outside, notes, wizard_roots, needs_wizard: a.status == "experimental" && layout != "recognised" }
}
