//! What ModForge is allowed to do for each game and edition. The UI shows this
//! table and every write operation checks it, so nothing is enabled by accident.
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Support {
    /// Works, but has only been tested on simulated installs. Writes are enabled.
    Experimental,
    /// Looks but never changes anything.
    ReadOnly,
    NotSupported,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capability {
    pub id: &'static str,
    pub label: &'static str,
    pub support: Support,
    pub note: &'static str,
}

pub const BROWSE: &str = "browse";
pub const ARCHIVE_HEADER: &str = "archive_header";
pub const MODS_FOLDER: &str = "mods_folder";
pub const MOD_INSTALL: &str = "mod_install";

fn cap(id: &'static str, label: &'static str, support: Support, note: &'static str) -> Capability {
    Capability { id, label, support, note }
}

pub fn capabilities(game_id: &str) -> Vec<Capability> {
    use Support::*;
    match game_id {
        "gta5-legacy" => vec![
            cap(BROWSE, "Browse files", ReadOnly, "Read-only. ModForge never changes anything while you browse."),
            cap(ARCHIVE_HEADER, "Inspect RPF archive headers", Experimental, "Header only. Archive contents are not read."),
            cap(MODS_FOLDER, "Mods folder manager", Experimental, "Copies update and x64 content into a mods folder. Tested on simulated installs only."),
            cap(MOD_INSTALL, "Mod library and install tracking", Experimental, "Folder or single-file mods laid out relative to the mods folder. Tested on simulated installs only."),
        ],
        "gta5-enhanced" => vec![
            cap(BROWSE, "Browse files", ReadOnly, "Read-only."),
            cap(ARCHIVE_HEADER, "Inspect RPF archive headers", Experimental, "Header only. Not compared against Legacy."),
            cap(MODS_FOLDER, "Mods folder manager", NotSupported, "Not enabled. Enhanced may use a different file structure, and nothing has been tested on it."),
            cap(MOD_INSTALL, "Mod library and install tracking", NotSupported, "Not enabled until Enhanced has been tested."),
        ],
        "rdr2" => vec![
            cap(BROWSE, "Browse files", ReadOnly, "Read-only."),
            cap(ARCHIVE_HEADER, "Inspect RPF archive headers", Experimental, "Header only. Archive contents are not read."),
            cap(MODS_FOLDER, "Mods folder manager", NotSupported, "Not supported for this game."),
            cap(MOD_INSTALL, "Mod library and install tracking", NotSupported, "Not supported for this game."),
        ],
        "fivem" => vec![
            cap(BROWSE, "Browse files", ReadOnly, "Read-only. Resource management is planned for a later phase."),
            cap(ARCHIVE_HEADER, "Inspect RPF archive headers", NotSupported, "Not applicable."),
            cap(MODS_FOLDER, "Mods folder manager", NotSupported, "Not supported for this game."),
            cap(MOD_INSTALL, "Mod library and install tracking", NotSupported, "Not supported for this game."),
        ],
        _ => vec![],
    }
}

pub fn support(game_id: &str, id: &str) -> Support {
    capabilities(game_id).into_iter().find(|c| c.id == id).map(|c| c.support).unwrap_or(Support::NotSupported)
}

/// True when the capability may be used at all (read-only counts for browsing).
pub fn enabled(game_id: &str, id: &str) -> bool {
    support(game_id, id) != Support::NotSupported
}

/// Error for a write operation that is not enabled for this game.
pub fn require_write(game_id: &str, id: &str) -> mf_core::Result<()> {
    match support(game_id, id) {
        Support::Experimental => Ok(()),
        _ => {
            let note = capabilities(game_id).into_iter().find(|c| c.id == id).map(|c| c.note).unwrap_or("Not supported.");
            Err(mf_core::Error::Blocked(note.to_string()))
        }
    }
}
