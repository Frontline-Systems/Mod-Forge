//! Import pipeline: inspect -> refuse unsafe packages -> extract to staging -> library -> record metadata.
use crate::package::{self, Limits, PackageReport};
use mf_core::{ids::new_id, Error, Result};
use mf_db::{Db, ModDependency, ModPackage, ModRecord};
use mf_studio::mods;
use std::path::{Path, PathBuf};

pub struct Imported {
    pub record: ModRecord,
    pub report: PackageReport,
}

fn now() -> String {
    mf_core::time::now_iso()
}

/// Read-only look at a package, for the "inspect before importing" step.
pub fn inspect(source: &Path) -> Result<PackageReport> {
    package::inspect(source, &Limits::default())
}

pub fn import_package(db: &Db, source: &Path, game_id: &str, lib_root: &Path, staging_root: &Path, limits: &Limits, progress: &mut dyn FnMut(&mf_studio::Progress)) -> Result<Imported> {
    import_package_at(db, source, game_id, lib_root, staging_root, limits, None, progress)
}

/// Manual placement: move everything the package contains under `prefix` (a safe relative folder such as `update/x64`)
/// inside ModForge's own staging folder before it is stored. The package and the game are never touched.
fn reroot(stage: &Path, prefix: &str) -> Result<()> {
    let prefix = crate::package::safe_rel(prefix, 200).map_err(|e| Error::Invalid(format!("That folder is not allowed: {e}")))?;
    let io = |c: &str, e: std::io::Error| Error::Io { context: c.to_string(), source: e };
    let hold = stage.join(".reroot");
    std::fs::create_dir_all(&hold).map_err(|e| io("Could not prepare the staging folder", e))?;
    for entry in std::fs::read_dir(stage).map_err(|e| io("Could not read the staging folder", e))?.flatten() {
        let name = entry.file_name();
        if name == ".reroot" || name.to_string_lossy().eq_ignore_ascii_case("modforge.json") { continue; }
        std::fs::rename(entry.path(), hold.join(&name)).map_err(|e| io("Could not move a file into place", e))?;
    }
    let dest = mf_backup::util::safe_join(stage, &prefix)?;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| io("Could not create the folder", e))?;
    }
    std::fs::rename(&hold, &dest).map_err(|e| io("Could not place the files", e))
}

#[allow(clippy::too_many_arguments)]
pub fn import_package_at(db: &Db, source: &Path, game_id: &str, lib_root: &Path, staging_root: &Path, limits: &Limits, dest_prefix: Option<&str>, progress: &mut dyn FnMut(&mf_studio::Progress)) -> Result<Imported> {
    let report = package::inspect(source, limits)?;
    if let Some(m) = &report.manifest {
        if !m.editions.is_empty() && !m.editions.iter().any(|e| e == game_id) {
            return Err(Error::Blocked(format!("This package says it is not for the selected game (it declares: {}).", m.editions.join(", "))));
        }
    }
    let stage: PathBuf = staging_root.join(new_id());
    std::fs::create_dir_all(&stage).map_err(|e| Error::Io { context: "create staging".into(), source: e })?;
    let result = (|| {
        let default_name = source.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "mod".into());
        let report = package::materialise(source, &stage, &default_name, limits)?;
        if let Some(p) = dest_prefix.map(str::trim).filter(|p| !p.is_empty()) {
            reroot(&stage, p)?;
        }
        let rec = mods::import(db, &stage, game_id, lib_root, progress)?;
        let m = report.manifest.clone().unwrap_or_default();
        let pkg = ModPackage {
            mod_id: rec.id.clone(),
            source_kind: report.kind.to_string(),
            source_path: source.to_string_lossy().to_string(),
            package_blake3: report.package_blake3.clone(),
            author: m.author.clone(),
            description: m.description.clone(),
            instructions: m.instructions.clone(),
            source_url: m.source.clone(),
            editions: m.editions.clone(),
            manifest_declared: report.manifest.is_some(),
            warnings: report.warnings.iter().map(|w| format!("{}:{}:{}", w.level, w.code, w.detail)).collect(),
            layout_note: report.layout_note.clone().unwrap_or_default(),
            created_at: now(),
        };
        let deps: Vec<ModDependency> = m.requires.iter().map(|r| ModDependency { dep_name: r.name.clone(), min_version: r.min_version.clone(), optional: r.optional, note: r.note.clone() }).collect();
        db.insert_mod_package(&pkg, &deps)?;
        Ok(Imported { record: rec, report })
    })();
    let _ = std::fs::remove_dir_all(&stage);
    result
}
