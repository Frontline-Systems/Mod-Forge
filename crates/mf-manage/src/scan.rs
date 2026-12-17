//! Discovering, adding and locating game installations. Scanning only reads.
use mf_core::{safety, Error, Result};
use mf_db::{Db, Installation, NewInstallation};
use mf_games::{adapter_for, adapters, Locator, Validation};
use serde::Serialize;
use std::path::{Path, PathBuf};

fn key(p: &Path) -> String {
    safety::canonical(p).unwrap_or_else(|_| p.to_path_buf()).to_string_lossy().to_lowercase()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Discovery {
    pub game_id: String,
    pub name: String,
    pub path: String,
    pub origin: String,
    pub already_added: bool,
    pub checks: Validation,
}

/// What a scan found, without adding anything.
pub fn preview(db: &Db, locator: &dyn Locator) -> Result<Vec<Discovery>> {
    let existing: Vec<(String, String)> = db.list_installations()?.into_iter().map(|i| (i.game_id, key(Path::new(&i.path)))).collect();
    Ok(mf_games::detect(locator)
        .into_iter()
        .map(|d| {
            let already = existing.contains(&(d.game_id.to_string(), key(&d.path)));
            let name = adapter_for(d.game_id).map(|a| a.info().name.to_string()).unwrap_or_default();
            Discovery { game_id: d.game_id.to_string(), name, path: d.path.to_string_lossy().into_owned(), origin: d.origin.as_str().to_string(), already_added: already, checks: d.validation }
        })
        .collect())
}

const ORIGINS: &[&str] = &["steam", "epic", "rockstar", "fivem", "common", "manual"];

/// Add the chosen discoveries. Each is validated again here; duplicates are skipped.
pub fn add_selected(db: &Db, items: &[(String, String, String)]) -> Result<Vec<Installation>> {
    let mut out = Vec::new();
    for (game_id, path, origin) in items {
        let (adapter, p, v) = checked(game_id, path)?;
        if !v.valid {
            return Err(Error::Invalid(format!("{} no longer looks like {}.", path, adapter.info().name)));
        }
        let resolved = safety::canonical(&p)?;
        if db.list_installations()?.iter().any(|i| i.game_id == *game_id && key(Path::new(&i.path)) == key(&resolved)) {
            continue;
        }
        db.upsert_game(game_id, adapter.info().name)?;
        let origin = if ORIGINS.contains(&origin.as_str()) { origin.as_str() } else { "common" };
        out.push(db.upsert_installation(&NewInstallation { game_id, path: &resolved.to_string_lossy(), source: "auto", origin, validated: true })?);
    }
    Ok(out)
}

fn checked(game_id: &str, path: &str) -> Result<(Box<dyn mf_games::GameAdapter>, PathBuf, Validation)> {
    let adapter = adapter_for(game_id).ok_or_else(|| Error::Invalid("Unknown game".into()))?;
    let p = PathBuf::from(path);
    safety::require_clean_absolute(&p, "The game folder")?;
    if !p.is_dir() {
        return Err(Error::Invalid("That path is not a folder, or it cannot be reached.".into()));
    }
    let v = adapter.validate(&p);
    Ok((adapter, p, v))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Identified {
    pub path: String,
    /// Every supported game this folder validates as (normally one).
    pub matches: Vec<(String, String)>,
    pub already_added: bool,
    /// Per-game checks, so a rejected folder can show what was missing.
    pub checks: Vec<(String, Validation)>,
}

/// Work out which game a folder is. Never assumes from the folder name.
pub fn identify(db: &Db, path: &str) -> Result<Identified> {
    let p = PathBuf::from(path);
    safety::require_clean_absolute(&p, "The game folder")?;
    if !p.is_dir() {
        return Err(Error::Invalid("That path is not a folder, or it cannot be reached.".into()));
    }
    let mut matches = Vec::new();
    let mut checks = Vec::new();
    for a in adapters() {
        let v = a.validate(&p);
        let i = a.info();
        if v.valid {
            matches.push((i.id.to_string(), i.name.to_string()));
        }
        checks.push((i.id.to_string(), v));
    }
    let k = key(&p);
    let already = db.list_installations()?.iter().any(|i| matches.iter().any(|m| m.0 == i.game_id) && key(Path::new(&i.path)) == k);
    Ok(Identified { path: p.to_string_lossy().into_owned(), matches, already_added: already, checks })
}

/// Add a folder chosen by the user (Add Game). The game must be one it validates as.
pub fn add_manual(db: &Db, game_id: &str, path: &str) -> Result<Installation> {
    let (adapter, p, v) = checked(game_id, path)?;
    if !v.valid {
        let missing: Vec<_> = v.checks.iter().filter(|c| c.required && !c.passed).map(|c| c.label.as_str()).collect();
        return Err(Error::Invalid(format!("That folder does not look like {}. Missing: {}", adapter.info().name, missing.join(", "))));
    }
    let resolved = safety::canonical(&p)?;
    if db.list_installations()?.iter().any(|i| i.game_id == game_id && key(Path::new(&i.path)) == key(&resolved)) {
        return Err(Error::Blocked("That folder is already in your library.".into()));
    }
    db.upsert_game(game_id, adapter.info().name)?;
    db.upsert_installation(&NewInstallation { game_id, path: &resolved.to_string_lossy(), source: "manual", origin: "manual", validated: true })
}

/// Number of mods installed into this installation (by recorded install folder).
pub fn installed_mod_count(db: &Db, inst: &Installation) -> Result<usize> {
    let root = key(Path::new(&inst.path));
    Ok(db.list_mods()?.into_iter().filter(|m| m.installed && m.game_id == inst.game_id && m.install_root.as_deref().map(|r| key(Path::new(r)).starts_with(&root)).unwrap_or(false)).count())
}

/// Change where an installation points. Only the record changes; no game file is moved or touched.
pub fn relocate(db: &Db, installation_id: i64, path: &str) -> Result<Installation> {
    let inst = db.get_installation(installation_id)?;
    let (adapter, p, v) = checked(&inst.game_id, path)?;
    if !v.valid {
        // Say what it is instead, so Legacy and Enhanced are never mixed up.
        let other: Vec<String> = adapters().iter().filter(|a| a.info().id != inst.game_id && a.validate(&p).valid).map(|a| a.info().name.to_string()).collect();
        let missing: Vec<_> = v.checks.iter().filter(|c| c.required && !c.passed).map(|c| c.label.as_str()).collect();
        let mut msg = format!("That folder is not {}. Missing: {}.", adapter.info().name, missing.join(", "));
        if !other.is_empty() {
            msg += &format!(" It looks like {}. Add it as that game instead.", other.join(" / "));
        }
        return Err(Error::Invalid(msg));
    }
    let resolved = safety::canonical(&p)?;
    if key(&resolved) == key(Path::new(&inst.path)) {
        return Err(Error::Blocked("That is already the recorded folder.".into()));
    }
    let tied = installed_mod_count(db, &inst)?;
    if tied > 0 {
        return Err(Error::Blocked(format!(
            "{tied} installed mod(s) are tied to the current folder. Uninstall them first, or add the new folder as a separate game entry. Nothing was changed."
        )));
    }
    db.update_installation_path(installation_id, &inst.game_id, &resolved.to_string_lossy())
}
