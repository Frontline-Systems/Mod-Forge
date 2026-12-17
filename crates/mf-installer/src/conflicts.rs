//! Conflict manager. Finds problems and explains them. It never picks a winner and never changes anything.
use crate::deps;
use mf_core::Result;
use mf_db::{Db, ModRecord};
use mf_studio::mods::{lib_dir, read_manifest};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictMod {
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    pub id: String,
    /// "same-file", "duplicate", "version", "dependency" or "library".
    pub kind: &'static str,
    /// "blocking" stops an install; "warning" is for your information.
    pub severity: &'static str,
    pub title: String,
    pub detail: String,
    pub files: Vec<String>,
    pub more_files: usize,
    pub mods: Vec<ConflictMod>,
    pub resolutions: Vec<String>,
}

fn cm(m: &ModRecord) -> ConflictMod {
    ConflictMod { id: m.id.clone(), name: m.name.clone(), version: m.version.clone(), installed: m.installed }
}
fn label(m: &ModRecord) -> String {
    match &m.version {
        Some(v) => format!("{} {v}", m.name),
        None => m.name.clone(),
    }
}
fn cap(mut v: Vec<String>) -> (Vec<String>, usize) {
    v.sort();
    let more = v.len().saturating_sub(20);
    v.truncate(20);
    (v, more)
}

pub fn scan(db: &Db, game_id: Option<&str>) -> Result<Vec<Conflict>> {
    let mods: Vec<ModRecord> = db.list_mods()?.into_iter().filter(|m| game_id.map(|g| g == m.game_id).unwrap_or(true)).collect();
    let mut out = Vec::new();

    // Files by lowercase path across the library.
    let mut by_file: BTreeMap<(String, String), Vec<(usize, String)>> = BTreeMap::new();
    for (i, m) in mods.iter().enumerate() {
        match read_manifest(&lib_dir(m)) {
            Ok(man) => {
                for f in man.files {
                    by_file.entry((m.game_id.clone(), f.rel.to_ascii_lowercase())).or_default().push((i, f.blake3));
                }
            }
            Err(e) => out.push(Conflict {
                id: format!("library-{}", m.id), kind: "library", severity: "warning", title: format!("Library copy of {} cannot be read", label(m)),
                detail: e.to_string(), files: vec![], more_files: 0, mods: vec![cm(m)], resolutions: vec!["Import the mod again.".into()],
            }),
        }
    }
    // Pair up mods that share files.
    let mut pairs: BTreeMap<(usize, usize), (Vec<String>, usize)> = BTreeMap::new();
    for ((_, rel), owners) in &by_file {
        for a in 0..owners.len() {
            for b in a + 1..owners.len() {
                let (x, y) = (owners[a].0.min(owners[b].0), owners[a].0.max(owners[b].0));
                if x == y {
                    continue;
                }
                let e = pairs.entry((x, y)).or_default();
                e.0.push(rel.clone());
                if owners[a].1 == owners[b].1 {
                    e.1 += 1;
                }
            }
        }
    }
    for ((x, y), (files, same_hash)) in pairs {
        let (a, b) = (&mods[x], &mods[y]);
        // Two versions of the same mod are handled below as a version conflict.
        if a.name.eq_ignore_ascii_case(&b.name) {
            continue;
        }
        let identical = same_hash == files.len();
        let any_installed = a.installed || b.installed;
        let n = files.len();
        let (list, more) = cap(files);
        let (kind, severity, title) = if identical {
            ("duplicate", "warning", format!("{} and {} contain identical files", label(a), label(b)))
        } else if any_installed {
            ("same-file", "blocking", format!("{} and {} replace the same files", label(a), label(b)))
        } else {
            ("same-file", "warning", format!("{} and {} replace the same files, so they cannot both be installed", label(a), label(b)))
        };
        let mut res = Vec::new();
        if !identical {
            for (inst, other) in [(a, b), (b, a)] {
                if inst.installed && !other.installed {
                    res.push(format!("Uninstall {} first, then install {}.", label(inst), label(other)));
                }
            }
            if !a.installed && !b.installed {
                res.push(format!("Choose one: install {} or {}, not both.", label(a), label(b)));
            }
            if a.installed && b.installed {
                res.push("Both are marked installed. Run Revalidate in the Repair Centre, then uninstall the one you do not want.".into());
            }
        } else {
            res.push("Installing either is fine. The duplicate files are identical, but only one mod can own them in ModForge.".into());
        }
        out.push(Conflict {
            id: format!("file-{}-{}", a.id, b.id), kind, severity, title, detail: format!("{n} file(s) overlap. ModForge will not choose which mod wins."),
            files: list, more_files: more, mods: vec![cm(a), cm(b)], resolutions: res,
        });
    }

    // Several installed versions of the same mod.
    let mut by_name: BTreeMap<(String, String), Vec<&ModRecord>> = BTreeMap::new();
    for m in &mods {
        by_name.entry((m.game_id.clone(), m.name.to_ascii_lowercase())).or_default().push(m);
    }
    for (_, group) in by_name {
        let inst: Vec<&&ModRecord> = group.iter().filter(|m| m.installed).collect();
        if inst.len() > 1 {
            out.push(Conflict {
                id: format!("version-{}", inst[0].id), kind: "version", severity: "blocking", title: format!("More than one version of {} is installed", inst[0].name),
                detail: "Only one version of a mod can be installed at a time.".into(), files: vec![], more_files: 0, mods: inst.iter().map(|m| cm(m)).collect(),
                resolutions: vec!["Uninstall the versions you do not want in the Repair Centre.".into()],
            });
        }
    }

    // Installed mods whose requirements are no longer met.
    for m in mods.iter().filter(|m| m.installed) {
        for d in deps::check(db, &m.id)?.into_iter().filter(|d| d.blocks()) {
            out.push(Conflict {
                id: format!("dep-{}-{}", m.id, d.name), kind: "dependency", severity: "blocking", title: format!("{} is missing a requirement", label(m)),
                detail: d.message(), files: vec![], more_files: 0, mods: vec![cm(m)],
                resolutions: vec![format!("Import and install {} (any version that meets the requirement), or uninstall {}.", d.name, m.name)],
            });
        }
    }
    Ok(out)
}
