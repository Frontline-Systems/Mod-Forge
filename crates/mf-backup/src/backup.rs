use crate::manifest::{Entry, Manifest, ManifestSource};
use crate::util::{copy_hashed, hash_file, resolve_future, safe_join};
use crate::{Kind, Progress, DATA_DIR};
use mf_core::{ids, safety, time, Error, IoContext, Result};
use serde::Serialize;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

const MAX_SOURCES: usize = 50;
const MAX_FILES: u64 = 500_000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanItem {
    pub source_index: usize,
    pub src: PathBuf,
    pub rel: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupPlan {
    pub id: String,
    pub label: String,
    #[serde(skip)]
    pub kind: Kind,
    pub sources: Vec<PathBuf>,
    #[serde(skip)]
    pub source_is_dir: Vec<bool>,
    pub dest_root: PathBuf,
    pub dest_dir: PathBuf,
    pub items: Vec<PlanItem>,
    pub file_count: u64,
    pub total_bytes: u64,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupResult {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub dest_dir: PathBuf,
    pub sources: Vec<String>,
    pub file_count: u64,
    pub total_bytes: u64,
    pub verified: bool,
    pub created_at: String,
}

fn clean_label(label: &str) -> String {
    let s: String = label
        .trim()
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else if c == ' ' { '-' } else { '\0' })
        .filter(|c| *c != '\0')
        .take(40)
        .collect();
    if s.is_empty() { "backup".into() } else { s }
}

/// Inspect the sources and describe exactly what a backup would copy. Reads only.
pub fn plan_backup(sources: &[PathBuf], dest_root: &Path, label: &str, kind: Kind) -> Result<BackupPlan> {
    if sources.is_empty() {
        return Err(Error::Invalid("Choose at least one file or folder to back up".into()));
    }
    if sources.len() > MAX_SOURCES {
        return Err(Error::Invalid(format!("Choose {MAX_SOURCES} sources or fewer")));
    }
    safety::require_clean_absolute(dest_root, "The backup destination")?;
    if let Some(why) = safety::protected_write_reason(dest_root) {
        return Err(Error::Blocked(format!("Backups cannot be stored there because {why}")));
    }
    if dest_root.exists() && !dest_root.is_dir() {
        return Err(Error::Invalid("The backup destination is a file, not a folder".into()));
    }
    let dest_resolved = resolve_future(dest_root);

    let mut warnings = Vec::new();
    let mut canon: Vec<PathBuf> = Vec::new();
    let mut is_dir = Vec::new();
    for s in sources {
        safety::require_clean_absolute(s, "A source")?;
        if !s.exists() {
            return Err(Error::NotFound(format!("{} does not exist", s.display())));
        }
        let c = safety::canonical(s)?;
        if c.parent().is_none() {
            return Err(Error::Blocked("A whole drive cannot be used as a backup source".into()));
        }
        if c.is_dir() && dest_resolved.starts_with(&c) {
            return Err(Error::Blocked(format!(
                "The destination is inside {}, which is being backed up. Choose a destination outside the source.",
                c.display()
            )));
        }
        if canon.contains(&c) {
            return Err(Error::Invalid(format!("{} was selected twice", c.display())));
        }
        is_dir.push(c.is_dir());
        canon.push(c);
    }
    for (i, a) in canon.iter().enumerate() {
        for (j, b) in canon.iter().enumerate() {
            if i != j && is_dir[i] && b.starts_with(a) {
                warnings.push(format!("{} is inside {}, so its files will be copied twice.", b.display(), a.display()));
            }
        }
    }

    let mut items = Vec::new();
    let mut total_bytes = 0u64;
    for (i, src) in canon.iter().enumerate() {
        if is_dir[i] {
            for entry in WalkDir::new(src).follow_links(false).sort_by_file_name() {
                let entry = entry.map_err(|e| Error::Other(format!("Could not read {}: {e}", src.display())))?;
                let ft = entry.file_type();
                if ft.is_symlink() {
                    warnings.push(format!("Skipped link {}", entry.path().display()));
                    continue;
                }
                if !ft.is_file() {
                    continue;
                }
                let rel_path = entry.path().strip_prefix(src).map_err(|e| Error::Other(e.to_string()))?;
                let parts: Vec<String> = rel_path.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
                let size = entry.metadata().map_err(|e| Error::Other(e.to_string()))?.len();
                total_bytes += size;
                items.push(PlanItem { source_index: i, src: entry.path().to_path_buf(), rel: format!("{i}/{}", parts.join("/")), size });
                if items.len() as u64 > MAX_FILES {
                    return Err(Error::Blocked(format!("That is more than {MAX_FILES} files. Choose a smaller selection.")));
                }
            }
        } else {
            let name = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
            let size = std::fs::metadata(src).ctx(|| format!("Could not read {}", src.display()))?.len();
            total_bytes += size;
            items.push(PlanItem { source_index: i, src: src.clone(), rel: format!("{i}/{name}"), size });
        }
    }
    if items.is_empty() {
        return Err(Error::Blocked("There are no files to back up in that selection".into()));
    }

    let id = ids::new_id();
    let name = format!("{}-{}-{}", clean_label(label), time::compact(time::unix_now()), &id[..4]);
    Ok(BackupPlan {
        file_count: items.len() as u64,
        total_bytes,
        label: label.trim().to_string(),
        kind,
        dest_root: dest_root.to_path_buf(),
        dest_dir: dest_root.join(name),
        sources: canon,
        source_is_dir: is_dir,
        items,
        warnings,
        id,
    })
}

/// Copy, hash, write the manifest, verify, then publish the finished folder.
pub fn execute(plan: &BackupPlan, progress: &mut dyn FnMut(&Progress)) -> Result<BackupResult> {
    if plan.dest_dir.exists() {
        return Err(Error::Blocked("A backup folder with that name already exists".into()));
    }
    let name = plan.dest_dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let partial = plan.dest_dir.with_file_name(format!("{name}.partial"));
    if partial.exists() {
        return Err(Error::Blocked("An unfinished backup with that name already exists".into()));
    }
    std::fs::create_dir_all(partial.join(DATA_DIR)).ctx(|| format!("Could not create {}", partial.display()))?;
    tracing::info!(id = %plan.id, files = plan.file_count, bytes = plan.total_bytes, "backup started");

    match run(plan, &partial, progress) {
        Ok(manifest) => {
            std::fs::rename(&partial, &plan.dest_dir).ctx(|| "Could not finalise the backup folder".to_string())?;
            tracing::info!(id = %plan.id, "backup completed and verified");
            Ok(BackupResult {
                id: plan.id.clone(),
                label: manifest.label,
                kind: manifest.kind,
                dest_dir: plan.dest_dir.clone(),
                sources: plan.sources.iter().map(|p| p.to_string_lossy().into_owned()).collect(),
                file_count: plan.file_count,
                total_bytes: plan.total_bytes,
                verified: true,
                created_at: manifest.created_at,
            })
        }
        Err(e) => {
            tracing::error!(id = %plan.id, error = %e, "backup failed; removing unfinished copy");
            let _ = std::fs::remove_dir_all(&partial); // our own incomplete output only
            Err(e)
        }
    }
}

fn run(plan: &BackupPlan, partial: &Path, progress: &mut dyn FnMut(&Progress)) -> Result<Manifest> {
    let data = partial.join(DATA_DIR);
    let mut entries = Vec::with_capacity(plan.items.len());
    let mut p = Progress { phase: "copy", done_files: 0, total_files: plan.file_count, done_bytes: 0, total_bytes: plan.total_bytes };
    progress(&p);
    for item in &plan.items {
        let dst = safe_join(&data, &item.rel)?;
        let (hash, size, modified) = copy_hashed(&item.src, &dst)?;
        entries.push(Entry {
            rel: item.rel.clone(),
            original: item.src.to_string_lossy().into_owned(),
            size,
            blake3: hash,
            modified,
        });
        p.done_files += 1;
        p.done_bytes += size;
        progress(&p);
    }
    let manifest = Manifest {
        version: 1,
        id: plan.id.clone(),
        label: plan.label.clone(),
        kind: plan.kind.as_str().to_string(),
        created_at: time::now_iso(),
        app_version: mf_core::APP_VERSION.to_string(),
        sources: plan
            .sources
            .iter()
            .enumerate()
            .map(|(index, path)| ManifestSource { index, path: path.to_string_lossy().into_owned(), is_dir: plan.source_is_dir[index] })
            .collect(),
        entries,
    };
    manifest.write(partial)?;
    let report = verify_dir(partial, progress)?;
    if !report.problems.is_empty() {
        return Err(Error::Verification(report.problems.join("; ")));
    }
    Ok(manifest)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyReport {
    pub checked: u64,
    pub problems: Vec<String>,
}

/// Re-read every file in a backup and compare it with the manifest.
pub fn verify_dir(dir: &Path, progress: &mut dyn FnMut(&Progress)) -> Result<VerifyReport> {
    let manifest = Manifest::read(dir)?;
    let total_bytes: u64 = manifest.entries.iter().map(|e| e.size).sum();
    let mut p = Progress { phase: "verify", done_files: 0, total_files: manifest.entries.len() as u64, done_bytes: 0, total_bytes };
    let mut problems = Vec::new();
    for e in &manifest.entries {
        let path = safe_join(&dir.join(DATA_DIR), &e.rel)?;
        match hash_file(&path) {
            Ok((h, size)) => {
                if size != e.size {
                    problems.push(format!("{} has the wrong size", e.rel));
                } else if h != e.blake3 {
                    problems.push(format!("{} does not match its checksum", e.rel));
                }
            }
            Err(_) => problems.push(format!("{} is missing or unreadable", e.rel)),
        }
        p.done_files += 1;
        p.done_bytes += e.size;
        progress(&p);
    }
    Ok(VerifyReport { checked: p.done_files, problems })
}
