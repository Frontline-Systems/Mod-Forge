//! Finding candidate folders. Parsers are pure functions so they can be tested
//! on any OS; only `SystemLocator` touches the Windows registry.
use crate::{Candidate, Locator, Origin};
use std::path::{Path, PathBuf};

/// Pull library folder paths out of Steam's `libraryfolders.vdf`.
pub fn parse_steam_libraries(vdf: &str) -> Vec<PathBuf> {
    vdf.lines()
        .filter_map(|line| {
            let mut parts = line.split('"').filter(|s| !s.trim().is_empty());
            let key = parts.next()?;
            let val = parts.next()?;
            (key == "path").then(|| PathBuf::from(val.replace("\\\\", "\\")))
        })
        .collect()
}

/// `InstallLocation` from an Epic launcher `.item` manifest.
pub fn parse_epic_manifest(json: &str) -> Option<PathBuf> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let loc = v.get("InstallLocation")?.as_str()?;
    (!loc.is_empty()).then(|| PathBuf::from(loc))
}

fn children(root: &Path, origin: Origin, out: &mut Vec<Candidate>) {
    let Ok(rd) = std::fs::read_dir(root) else { return };
    for e in rd.flatten().take(300) {
        if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            out.push(Candidate { path: e.path(), origin });
        }
    }
}

/// A fixed list of candidates, used by tests and for custom locations.
pub struct StaticLocator {
    pub direct: Vec<Candidate>,
    /// Folders whose immediate children are candidates (game library roots).
    pub roots: Vec<(PathBuf, Origin)>,
}

impl Locator for StaticLocator {
    fn candidates(&self) -> Vec<Candidate> {
        let mut out = self.direct.clone();
        for (r, o) in &self.roots {
            children(r, *o, &mut out);
        }
        out
    }
}

/// The real locator: common install folders on every drive, Steam libraries,
/// the Rockstar and Epic launchers, and the FiveM data folder. On non-Windows
/// systems it returns nothing.
pub struct SystemLocator;

impl Locator for SystemLocator {
    fn candidates(&self) -> Vec<Candidate> {
        #[cfg(windows)]
        {
            windows::candidates()
        }
        #[cfg(not(windows))]
        {
            Vec::new()
        }
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use winreg::{enums::*, RegKey};

    fn reg(hive: winreg::HKEY, key: &str, value: &str) -> Option<String> {
        RegKey::predef(hive).open_subkey(key).ok()?.get_value::<String, _>(value).ok()
    }

    pub fn candidates() -> Vec<Candidate> {
        let mut out: Vec<Candidate> = Vec::new();

        // Common folders on every present drive.
        for letter in 'C'..='Z' {
            let drive = format!("{letter}:\\");
            if !Path::new(&drive).is_dir() {
                continue;
            }
            for (rel, origin) in [
                ("Program Files\\Rockstar Games", Origin::Rockstar),
                ("Program Files (x86)\\Rockstar Games", Origin::Rockstar),
                ("Rockstar Games", Origin::Rockstar),
                ("Program Files\\Epic Games", Origin::Epic),
                ("Epic Games", Origin::Epic),
                ("Program Files (x86)\\Steam\\steamapps\\common", Origin::Steam),
                ("Program Files\\Steam\\steamapps\\common", Origin::Steam),
                ("SteamLibrary\\steamapps\\common", Origin::Steam),
                ("Steam\\steamapps\\common", Origin::Steam),
                ("Games", Origin::Common),
            ] {
                children(&Path::new(&drive).join(rel), origin, &mut out);
            }
        }

        // Steam libraries registered in libraryfolders.vdf.
        let steam = reg(HKEY_CURRENT_USER, "Software\\Valve\\Steam", "SteamPath")
            .or_else(|| reg(HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\Valve\\Steam", "InstallPath"));
        if let Some(steam) = steam {
            let vdf = Path::new(&steam).join("steamapps").join("libraryfolders.vdf");
            if let Ok(text) = std::fs::read_to_string(vdf) {
                for lib in parse_steam_libraries(&text) {
                    children(&lib.join("steamapps").join("common"), Origin::Steam, &mut out);
                }
            }
            children(&Path::new(&steam).join("steamapps").join("common"), Origin::Steam, &mut out);
        }

        // Rockstar Games Launcher registry entries (best effort).
        for (key, value) in [
            ("SOFTWARE\\WOW6432Node\\Rockstar Games\\Grand Theft Auto V", "InstallFolder"),
            ("SOFTWARE\\WOW6432Node\\Rockstar Games\\Red Dead Redemption 2", "InstallFolder"),
            ("SOFTWARE\\WOW6432Node\\Rockstar Games\\GTAV", "InstallFolderSteam"),
        ] {
            if let Some(p) = reg(HKEY_LOCAL_MACHINE, key, value) {
                out.push(Candidate { path: PathBuf::from(p.trim_end_matches(['\\', '/'])), origin: Origin::Rockstar });
            }
        }

        // Epic Games Launcher manifests.
        if let Ok(pd) = std::env::var("ProgramData") {
            let dir = Path::new(&pd).join("Epic\\EpicGamesLauncher\\Data\\Manifests");
            if let Ok(rd) = std::fs::read_dir(dir) {
                for e in rd.flatten() {
                    if e.path().extension().map(|x| x == "item").unwrap_or(false) {
                        if let Some(p) = std::fs::read_to_string(e.path()).ok().and_then(|t| parse_epic_manifest(&t)) {
                            out.push(Candidate { path: p, origin: Origin::Epic });
                        }
                    }
                }
            }
        }

        // FiveM keeps its client under the local app data folder.
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            out.push(Candidate { path: Path::new(&local).join("FiveM"), origin: Origin::FiveM });
        }
        out
    }
}
