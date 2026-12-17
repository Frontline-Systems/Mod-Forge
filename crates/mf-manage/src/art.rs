//! Find artwork that Steam has already cached on this PC. Nothing is downloaded or bundled:
//! this only points at image files Steam itself keeps in its own library cache.

use std::path::{Path, PathBuf};

/// Steam app ids for games Steam sells. Only games with a known, public app id are listed.
pub fn steam_app_id(game_id: &str) -> Option<u32> {
    match game_id {
        "gta5-legacy" | "gta5-enhanced" => Some(271590),
        "rdr2" => Some(1174180),
        _ => None,
    }
}

/// Wide images first, since cards are landscape.
const NAMES: [&str; 4] = ["library_hero.jpg", "header.jpg", "library_header.jpg", "library_600x900.jpg"];
const MAX_BYTES: u64 = 8 * 1024 * 1024;

/// Steam folders to look in: the one above `steamapps` for this install, plus common defaults.
pub fn steam_roots(install_path: &Path, extra: &[PathBuf]) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for a in install_path.ancestors() {
        if a.file_name().map(|n| n.eq_ignore_ascii_case("steamapps")).unwrap_or(false) {
            if let Some(p) = a.parent() {
                roots.push(p.to_path_buf());
            }
        }
    }
    roots.extend_from_slice(extra);
    for v in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(base) = std::env::var_os(v) {
            roots.push(Path::new(&base).join("Steam"));
        }
    }
    roots
}

/// Look for a cached image for this app under `<steam>/appcache/librarycache/<appid>`. Steam has
/// used both a flat layout and per-image sub-folders, so one level of sub-folders is searched.
pub fn steam_art(roots: &[PathBuf], app_id: u32) -> Option<PathBuf> {
    steam_art_named(roots, app_id, &NAMES)
}

/// Like [`steam_art`], looking only for the given file names (in order).
pub fn steam_art_named(roots: &[PathBuf], app_id: u32, names: &[&str]) -> Option<PathBuf> {
    for root in roots {
        let base = root.join("appcache").join("librarycache");
        let dirs = [base.join(app_id.to_string())];
        for name in names.iter().copied() {
            let mut cands = vec![dirs[0].join(name)];
            if let Ok(rd) = std::fs::read_dir(&dirs[0]) {
                for e in rd.flatten() {
                    if e.path().is_dir() {
                        cands.push(e.path().join(name));
                    }
                }
            }
            for c in cands {
                if let Ok(m) = std::fs::metadata(&c) {
                    if m.is_file() && m.len() > 0 && m.len() <= MAX_BYTES {
                        return Some(c);
                    }
                }
            }
        }
    }
    None
}
