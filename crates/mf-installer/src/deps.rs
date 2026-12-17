//! Dependency manager. Dependencies are matched by name against mods in the library.
//! ModForge never downloads or runs a dependency by itself.
use mf_core::Result;
use mf_db::{Db, ModRecord};
use serde::Serialize;
use std::cmp::Ordering;

/// Compare dotted versions numerically where possible ("1.10" > "1.9"). Non-numeric parts compare as text.
pub fn version_cmp(a: &str, b: &str) -> Ordering {
    let norm = |s: &str| s.trim().trim_start_matches(['v', 'V']).to_string();
    let (a, b) = (norm(a), norm(b));
    let (pa, pb): (Vec<&str>, Vec<&str>) = (a.split(['.', '-']).collect(), b.split(['.', '-']).collect());
    for i in 0..pa.len().max(pb.len()) {
        let (x, y) = (pa.get(i).copied().unwrap_or("0"), pb.get(i).copied().unwrap_or("0"));
        let o = match (x.parse::<u64>(), y.parse::<u64>()) {
            (Ok(x), Ok(y)) => x.cmp(&y),
            _ => x.to_ascii_lowercase().cmp(&y.to_ascii_lowercase()),
        };
        if o != Ordering::Equal {
            return o;
        }
    }
    Ordering::Equal
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub id: String,
    pub name: String,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DepStatus {
    pub name: String,
    pub min_version: Option<String>,
    pub optional: bool,
    /// "satisfied", "too-old", "not-installed" (in your library) or "missing".
    pub state: &'static str,
    pub found: Option<Found>,
    pub note: String,
}

impl DepStatus {
    pub fn blocks(&self) -> bool {
        !self.optional && self.state != "satisfied"
    }
    pub fn message(&self) -> String {
        let need = self.min_version.as_ref().map(|v| format!(" {v} or newer")).unwrap_or_default();
        match self.state {
            "too-old" => format!("{} is installed but too old (needs{need}).", self.name),
            "not-installed" => format!("{} is in your library but not installed. Install it first.", self.name),
            _ => format!("{} is required{need} and is not in your library.", self.name),
        }
    }
}

fn found(m: &ModRecord) -> Found {
    Found { id: m.id.clone(), name: m.name.clone(), version: m.version.clone() }
}

pub fn check(db: &Db, mod_id: &str) -> Result<Vec<DepStatus>> {
    let rec = db.get_mod(mod_id)?;
    let all = db.list_mods()?;
    let mut out = Vec::new();
    for d in db.mod_dependencies(mod_id)? {
        let same: Vec<&ModRecord> = all.iter().filter(|m| m.id != rec.id && m.game_id == rec.game_id && m.name.eq_ignore_ascii_case(&d.dep_name)).collect();
        let ok_version = |m: &&ModRecord| match (&d.min_version, &m.version) {
            (None, _) => true,
            (Some(min), Some(v)) => version_cmp(v, min) != Ordering::Less,
            (Some(_), None) => false,
        };
        let installed: Vec<&&ModRecord> = same.iter().filter(|m| m.installed).collect();
        let (state, f) = if let Some(m) = installed.iter().find(|m| ok_version(m)) {
            ("satisfied", Some(found(m)))
        } else if let Some(m) = installed.first() {
            ("too-old", Some(found(m)))
        } else if let Some(m) = same.first() {
            ("not-installed", Some(found(m)))
        } else {
            ("missing", None)
        };
        out.push(DepStatus { name: d.dep_name, min_version: d.min_version, optional: d.optional, state, found: f, note: d.note });
    }
    Ok(out)
}

/// Installed mods that declare a requirement on this mod.
pub fn dependents(db: &Db, mod_id: &str) -> Result<Vec<ModRecord>> {
    let rec = db.get_mod(mod_id)?;
    let mut out = Vec::new();
    for m in db.list_mods()?.into_iter().filter(|m| m.installed && m.id != rec.id && m.game_id == rec.game_id) {
        if db.mod_dependencies(&m.id)?.iter().any(|d| !d.optional && d.dep_name.eq_ignore_ascii_case(&rec.name)) {
            out.push(m);
        }
    }
    Ok(out)
}
