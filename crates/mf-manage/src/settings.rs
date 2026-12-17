//! Graphics configuration through per-game adapters. A setting is only shown when it really exists in
//! the game's configuration file, with the value actually stored there. Anything an adapter cannot
//! change safely is read-only or unavailable. The file is backed up (verified) before any change.
use mf_backup::{execute as backup_execute, plan_backup, util::hash_file, Kind};
use mf_core::{ids::new_id, time, Error, Result};
use mf_db::{Db, Installation, SettingsChange};
use mf_studio::journal;
use mf_studio::Progress;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub enum Kind_ {
    Int { min: i64, max: i64 },
    Choice(&'static [i64]),
    Float { min: f64, max: f64 },
    /// Shown, never changed: what its values mean is not verified.
    ReadOnly,
}

#[derive(Debug, Clone)]
pub struct Def {
    pub id: &'static str,
    pub label: &'static str,
    pub section: &'static str,
    pub tag: &'static str,
    pub kind: Kind_,
    pub note: &'static str,
}

pub struct Adapter {
    pub game_id: &'static str,
    /// "experimental" or "research-required".
    pub status: &'static str,
    pub summary: &'static str,
    pub file_name: &'static str,
    /// Folders under Documents where the file is expected.
    pub documents_subdir: &'static [&'static str],
    pub defs: Vec<Def>,
}

const NOTE_RAW: &str = "Shown as stored. What the numbers mean has not been verified, so ModForge does not change it.";

/// GTA V Legacy: `settings.xml` under Documents\Rockstar Games\GTA V (community documentation).
pub fn gta5_legacy() -> Adapter {
    let int = |id, label, section, tag, min, max, note| Def { id, label, section, tag, kind: Kind_::Int { min, max }, note };
    Adapter {
        game_id: "gta5-legacy",
        status: "experimental",
        summary: "Reads and edits settings.xml. Element names and ranges come from community documentation and are only tested against fixture files, not a real game.",
        file_name: "settings.xml",
        documents_subdir: &["Rockstar Games", "GTA V"],
        defs: vec![
            int("width", "Resolution width", "video", "ScreenWidth", 320, 16384, "Pixels."),
            int("height", "Resolution height", "video", "ScreenHeight", 240, 16384, "Pixels."),
            int("refresh", "Refresh rate", "video", "RefreshRate", 1, 1000, "Hz. Use a rate your display supports."),
            Def { id: "vsync", label: "VSync", section: "video", tag: "VSync", kind: Kind_::Choice(&[0, 1, 2]), note: "0, 1 or 2 as stored by the game." },
            Def { id: "windowed", label: "Display mode", section: "video", tag: "Windowed", kind: Kind_::ReadOnly, note: NOTE_RAW },
            Def { id: "texture", label: "Texture quality", section: "graphics", tag: "TextureQuality", kind: Kind_::ReadOnly, note: NOTE_RAW },
            Def { id: "shadow", label: "Shadow quality", section: "graphics", tag: "ShadowQuality", kind: Kind_::ReadOnly, note: NOTE_RAW },
            Def { id: "msaa", label: "Anti-aliasing (MSAA)", section: "graphics", tag: "MSAA", kind: Kind_::Choice(&[0, 2, 4, 8]), note: "0 = off." },
            int("aniso", "Anisotropic filtering", "graphics", "AnisotropicFiltering", 0, 16, "0 to 16."),
            Def { id: "density", label: "Population density", section: "graphics", tag: "CityDensity", kind: Kind_::Float { min: 0.0, max: 1.0 }, note: "0.0 to 1.0." },
        ],
    }
}

pub fn adapter_for(game_id: &str) -> Option<Adapter> {
    match game_id {
        "gta5-legacy" => Some(gta5_legacy()),
        _ => None,
    }
}

/// Why a game has no graphics adapter.
pub fn unavailable_reason(game_id: &str) -> &'static str {
    match game_id {
        "gta5-enhanced" => "Research required: the Enhanced edition's configuration file has not been verified, and Legacy settings are never applied to it.",
        "rdr2" => "Research required: the configuration file format has not been verified.",
        _ => "This game has no graphics settings adapter.",
    }
}

pub fn candidates(a: &Adapter, documents: &Path) -> Vec<PathBuf> {
    let mut p = documents.to_path_buf();
    for s in a.documents_subdir {
        p.push(s);
    }
    vec![p.join(a.file_name)]
}

// ---------------------------------------------------------------- tiny xml value locator

/// Byte range of the `value="..."` contents of `<tag ...>` inside `<section>...</section>`.
fn locate(xml: &str, section: &str, tag: &str) -> Option<(usize, usize)> {
    let open = format!("<{section}");
    let s_start = xml.find(&open).filter(|&i| xml[i + open.len()..].starts_with(['>', ' ', '/', '\r', '\n', '\t']))?;
    let s_end = xml[s_start..].find(&format!("</{section}>")).map(|e| s_start + e).unwrap_or(xml.len());
    let body = &xml[s_start..s_end];
    let t_open = format!("<{tag}");
    let mut from = 0;
    while let Some(i) = body[from..].find(&t_open) {
        let at = from + i;
        let after = &body[at + t_open.len()..];
        if after.starts_with([' ', '\t', '\r', '\n']) {
            let tag_end = body[at..].find('>')? + at;
            let tag_text = &body[at..tag_end];
            let k = tag_text.find("value=\"")? + "value=\"".len();
            let len = tag_text[k..].find('"')?;
            return Some((s_start + at + k, s_start + at + k + len));
        }
        from = at + t_open.len();
    }
    None
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingView {
    pub id: &'static str,
    pub label: &'static str,
    pub value: Option<String>,
    /// "int", "choice", "float" or "readonly".
    pub kind: &'static str,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub choices: Vec<i64>,
    pub editable: bool,
    /// "present" or "not-in-file".
    pub presence: &'static str,
    pub note: &'static str,
}

pub fn read_view(a: &Adapter, xml: &str) -> Vec<SettingView> {
    a.defs.iter().map(|d| {
        let value = locate(xml, d.section, d.tag).map(|(s, e)| xml[s..e].to_string());
        let present = value.is_some();
        let (kind, min, max, choices) = match &d.kind {
            Kind_::Int { min, max } => ("int", Some(*min as f64), Some(*max as f64), vec![]),
            Kind_::Float { min, max } => ("float", Some(*min), Some(*max), vec![]),
            Kind_::Choice(c) => ("choice", None, None, c.to_vec()),
            Kind_::ReadOnly => ("readonly", None, None, vec![]),
        };
        SettingView { id: d.id, label: d.label, value, kind, min, max, choices, editable: present && !matches!(d.kind, Kind_::ReadOnly), presence: if present { "present" } else { "not-in-file" }, note: d.note }
    }).collect()
}

fn validate(d: &Def, v: &str) -> Result<String> {
    let v = v.trim();
    let bad = |why: String| Err(Error::Invalid(format!("{}: {why}", d.label)));
    match &d.kind {
        Kind_::Int { min, max } => match v.parse::<i64>() {
            Ok(n) if n >= *min && n <= *max => Ok(n.to_string()),
            _ => bad(format!("enter a whole number from {min} to {max}.")),
        },
        Kind_::Choice(c) => match v.parse::<i64>() {
            Ok(n) if c.contains(&n) => Ok(n.to_string()),
            _ => bad(format!("choose one of {}.", c.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))),
        },
        Kind_::Float { min, max } => match v.parse::<f64>() {
            Ok(n) if n.is_finite() && n >= *min && n <= *max => Ok(format!("{n:.6}")),
            _ => bad(format!("enter a number from {min} to {max}.")),
        },
        Kind_::ReadOnly => bad("this setting cannot be changed by ModForge.".into()),
    }
}

// ---------------------------------------------------------------- plan / apply

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub id: String,
    pub label: String,
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone)]
pub struct SettingsPlan {
    pub id: String,
    pub installation_id: i64,
    pub game_id: String,
    pub file: PathBuf,
    pub file_hash: String,
    pub changes: Vec<Change>,
    new_content: String,
}

pub fn plan(inst: &Installation, a: &Adapter, file: &Path, wanted: &[(String, String)]) -> Result<SettingsPlan> {
    let (hash, _) = hash_file(file).map_err(|_| Error::NotFound("The settings file could not be read.".into()))?;
    let xml = std::fs::read_to_string(file).map_err(|e| Error::Io { context: "read settings".into(), source: e })?;
    let mut content = xml.clone();
    let mut changes = Vec::new();
    for (id, raw) in wanted {
        let d = a.defs.iter().find(|d| d.id == id).ok_or_else(|| Error::Invalid(format!("Unknown setting {id}")))?;
        let new = validate(d, raw)?;
        let (s, e) = locate(&content, d.section, d.tag).ok_or_else(|| Error::Blocked(format!("{} is not in this settings file, so it cannot be changed.", d.label)))?;
        let old = content[s..e].to_string();
        if old == new {
            continue;
        }
        content.replace_range(s..e, &new);
        changes.push(Change { id: id.clone(), label: d.label.to_string(), from: old, to: new });
    }
    if changes.is_empty() {
        return Err(Error::Blocked("Nothing would change.".into()));
    }
    Ok(SettingsPlan { id: new_id(), installation_id: inst.id, game_id: inst.game_id.clone(), file: file.to_path_buf(), file_hash: hash, changes, new_content: content })
}

pub fn apply(db: &Db, a: &Adapter, plan: &SettingsPlan, backup_root: &Path, confirmed: bool, progress: &mut dyn FnMut(&Progress)) -> Result<String> {
    if !confirmed {
        return Err(Error::Blocked("Applying settings needs explicit confirmation".into()));
    }
    // The file must still be exactly what was previewed.
    match hash_file(&plan.file) {
        Ok((h, _)) if h == plan.file_hash => {}
        _ => return Err(Error::Blocked("The settings file changed since the preview (the game may have rewritten it). Preview again.".into())),
    }
    let bp = plan_backup(&[plan.file.clone()], backup_root, &format!("pre-settings-{}", plan.game_id), Kind::Safety)?;
    let res = backup_execute(&bp, progress)?;
    db.insert_backup(&journal::backup_record(&res))?;
    let tmp = plan.file.with_extension("xml.modforge-part");
    let record = |outcome: &str, detail: &str| {
        let _ = db.add_settings_change(&SettingsChange {
            id: new_id(), installation_id: plan.installation_id, game_id: plan.game_id.clone(), file_path: plan.file.to_string_lossy().into_owned(), backup_id: Some(res.id.clone()),
            kind: "apply".into(), changes: serde_json::to_string(&plan.changes).unwrap_or_default(), outcome: outcome.into(), detail: detail.into(), restored: false, at: time::now_iso(),
        });
    };
    let write = || -> Result<()> {
        std::fs::write(&tmp, &plan.new_content).map_err(|e| Error::Io { context: "write settings".into(), source: e })?;
        std::fs::rename(&tmp, &plan.file).map_err(|e| Error::Io { context: "replace settings".into(), source: e })?;
        // Read it back: every changed value must now be what was previewed.
        let xml = std::fs::read_to_string(&plan.file).map_err(|e| Error::Io { context: "verify settings".into(), source: e })?;
        for c in &plan.changes {
            let d = a.defs.iter().find(|d| d.id == c.id).unwrap();
            let now = locate(&xml, d.section, d.tag).map(|(s, e)| xml[s..e].to_string());
            if now.as_deref() != Some(c.to.as_str()) {
                return Err(Error::Verification(format!("{} did not keep its new value", c.label)));
            }
        }
        Ok(())
    };
    match write() {
        Ok(()) => {
            record("succeeded", "applied");
            Ok(format!("{} setting(s) applied. The previous file is backed up.", plan.changes.len()))
        }
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            // Put the original back from the verified backup.
            let restored = mf_backup::plan_restore(&res.dest_dir, None).and_then(|p| mf_backup::execute_restore(&p, backup_root, true, &mut |_| {}));
            record("failed", &format!("{e}; original {}", if restored.is_ok() { "restored" } else { "could not be restored automatically" }));
            Err(Error::Other(format!("{e}. The original settings file was put back.")))
        }
    }
}

/// Put back the file as it was before a past change. Previews nothing itself: the caller confirms.
pub fn restore_change(db: &Db, inst: &Installation, change_id: &str, backup_root: &Path, confirmed: bool) -> Result<String> {
    if !confirmed {
        return Err(Error::Blocked("Restoring settings needs explicit confirmation".into()));
    }
    let list = db.list_settings_changes(inst.id, 200)?;
    let ch = list.iter().find(|c| c.id == change_id && c.kind == "apply" && c.outcome == "succeeded").ok_or_else(|| Error::NotFound("That change was not found.".into()))?;
    if ch.restored {
        return Err(Error::Blocked("That change was already restored.".into()));
    }
    let bid = ch.backup_id.clone().ok_or_else(|| Error::NotFound("That change has no backup.".into()))?;
    let rec = db.get_backup(&bid)?;
    let plan = mf_backup::plan_restore(Path::new(&rec.dest_path), None)?;
    let r = mf_backup::execute_restore(&plan, backup_root, true, &mut |_| {})?;
    db.mark_settings_change_restored(&ch.id)?;
    let _ = db.add_settings_change(&SettingsChange {
        id: new_id(), installation_id: inst.id, game_id: inst.game_id.clone(), file_path: ch.file_path.clone(), backup_id: Some(bid), kind: "restore".into(),
        changes: ch.changes.clone(), outcome: "succeeded".into(), detail: "restored".into(), restored: false, at: time::now_iso(),
    });
    Ok(format!("Settings restored ({} file). The settings in place before the restore were saved in a safety backup.", r.restored))
}
