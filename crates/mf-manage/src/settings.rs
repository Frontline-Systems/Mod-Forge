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
    /// Whole-number choices with the names the game's own menu uses.
    Labeled(&'static [(i64, &'static str)]),
    /// Stored as the text `true` or `false`.
    Bool,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    Documents,
    AppData,
}

pub struct Adapter {
    pub game_id: &'static str,
    /// "experimental" or "research-required".
    pub status: &'static str,
    pub summary: &'static str,
    pub file_name: &'static str,
    /// Folders under Documents where the file is expected.
    pub documents_subdir: &'static [&'static str],
    /// Where the folder above lives: the Documents folder, or the user's AppData folders.
    pub base: Base,
    pub defs: Vec<Def>,
}

const NOTE_RAW: &str = "Shown as stored. What the numbers mean has not been verified, so ModForge does not change it.";

const LEVEL4: &[(i64, &str)] = &[(0, "Off"), (1, "Normal"), (2, "High"), (3, "Very High")];
const LEVEL3: &[(i64, &str)] = &[(0, "Normal"), (1, "High"), (2, "Very High")];
const LEVEL4_N: &[(i64, &str)] = &[(0, "Normal"), (1, "High"), (2, "Very High"), (3, "Ultra")];
const MSAA: &[(i64, &str)] = &[(0, "Off"), (2, "2x"), (4, "4x"), (8, "8x")];
const ANISO: &[(i64, &str)] = &[(0, "Off"), (2, "2x"), (4, "4x"), (8, "8x"), (16, "16x")];
const SSAO: &[(i64, &str)] = &[(0, "Off"), (1, "Normal"), (2, "High")];
const SOFT: &[(i64, &str)] = &[(0, "Sharp"), (1, "Soft"), (2, "Softer"), (3, "Softest"), (4, "AMD CHS"), (5, "NVIDIA PCSS")];
const SAMPLING: &[(i64, &str)] = &[(0, "Off"), (1, "x0.5"), (2, "x0.667"), (3, "x0.75"), (4, "x0.833"), (5, "x1.0"), (6, "x1.25"), (7, "x1.5"), (8, "x2.0")];
const DISPLAY: &[(i64, &str)] = &[(0, "Fullscreen"), (1, "Windowed"), (2, "Borderless")];
const VSYNC: &[(i64, &str)] = &[(0, "Off"), (1, "On"), (2, "Half refresh")];
const DXV: &[(i64, &str)] = &[(0, "DirectX 10"), (1, "DirectX 10.1"), (2, "DirectX 11")];
const ASPECT: &[(i64, &str)] = &[(0, "Auto"), (1, "3:2"), (2, "4:3"), (3, "5:3"), (4, "5:4"), (5, "16:9"), (6, "16:10")];
const SHDIST: &[(i64, &str)] = &[(0, "Short"), (1, "Medium"), (2, "Long")];

const NOTE_GTA: &str = "Community documentation: gta5 settings.xml.";

/// The settings shared by GTA V's `settings.xml` (Legacy) and the same-schema file FiveM keeps.
fn gta5_defs() -> Vec<Def> {
    let int = |id, label, section, tag, min, max, note| Def { id, label, section, tag, kind: Kind_::Int { min, max }, note };
    let lab = |id, label, section, tag, o: &'static [(i64, &'static str)], note| Def { id, label, section, tag, kind: Kind_::Labeled(o), note };
    let flt = |id, label, tag, note| Def { id, label, section: "graphics", tag, kind: Kind_::Float { min: 0.0, max: 1.0 }, note };
    let boo = |id, label, tag, note| Def { id, label, section: "graphics", tag, kind: Kind_::Bool, note };
    vec![
        int("width", "Resolution width", "video", "ScreenWidth", 320, 16384, "Pixels."),
        int("height", "Resolution height", "video", "ScreenHeight", 240, 16384, "Pixels."),
        int("refresh", "Refresh rate", "video", "RefreshRate", 1, 1000, "Hz. Use a rate your display supports."),
        lab("windowed", "Display mode", "video", "Windowed", DISPLAY, ""),
        lab("vsync", "VSync", "video", "VSync", VSYNC, ""),
        lab("aspect", "Aspect ratio", "video", "AspectRatio", ASPECT, ""),
        lab("dx", "DirectX version", "graphics", "DX_Version", DXV, "Changing this needs a graphics card that supports it."),
        lab("sampling", "Frame scaling", "graphics", "SamplingMode", SAMPLING, "Resolution scaling inside the game. This is not DLSS or FSR."),
        lab("texture", "Texture quality", "graphics", "TextureQuality", LEVEL3, "Very High needs plenty of video memory."),
        lab("shader", "Shader quality", "graphics", "ShaderQuality", LEVEL3, ""),
        lab("shadow", "Shadow quality", "graphics", "ShadowQuality", LEVEL4, ""),
        lab("softshadows", "Soft shadows", "graphics", "Shadow_SoftShadows", SOFT, "AMD CHS and NVIDIA PCSS need a matching graphics card."),
        lab("shadowdist", "Shadow distance", "graphics", "Shadow_Distance", SHDIST, ""),
        lab("reflection", "Reflection quality", "graphics", "ReflectionQuality", LEVEL4_N, ""),
        lab("reflmsaa", "Reflection MSAA", "graphics", "ReflectionMSAA", MSAA, ""),
        lab("msaa", "Anti-aliasing (MSAA)", "graphics", "MSAA", MSAA, "Off = 0."),
        lab("aniso", "Anisotropic filtering", "graphics", "AnisotropicFiltering", ANISO, ""),
        lab("ssao", "Ambient occlusion", "graphics", "SSAO", SSAO, ""),
        lab("tess", "Tessellation", "graphics", "Tessellation", LEVEL4, ""),
        lab("particle", "Particle quality", "graphics", "ParticleQuality", LEVEL3, ""),
        lab("water", "Water quality", "graphics", "WaterQuality", LEVEL3, ""),
        lab("grass", "Grass quality", "graphics", "GrassQuality", LEVEL4_N, ""),
        lab("postfx", "Post FX", "graphics", "PostFX", LEVEL4_N, ""),
        flt("density", "Population density", "CityDensity", "0.0 to 1.0."),
        flt("pedvariety", "Population variety (pedestrians)", "PedVarietyMultiplier", "0.0 to 1.0."),
        flt("vehvariety", "Population variety (vehicles)", "VehicleVarietyMultiplier", "0.0 to 1.0."),
        flt("lodscale", "Distance scaling", "LodScale", "0.0 to 1.0."),
        flt("pedlod", "Extended distance scaling (pedestrians)", "PedLodBias", "0.0 to 1.0."),
        flt("vehlod", "Extended distance scaling (vehicles)", "VehicleLodBias", "0.0 to 1.0."),
        flt("motionblur", "Motion blur strength", "MotionBlurStrength", "0.0 to 1.0."),
        boo("fxaa", "FXAA", "FXAA_Enabled", "On or off."),
        boo("txaa", "TXAA", "TXAA_Enabled", "On or off. Needs a supported graphics card."),
        boo("ultrashadows", "High resolution shadows", "UltraShadows_Enabled", "On or off."),
        boo("longshadows", "Long shadows", "Shadow_LongShadows", "On or off."),
        boo("particleshadows", "Particle shadows", "Shadow_ParticleShadows", "On or off."),
        boo("mipblur", "Reflection mip blur", "Reflection_MipBlur", "On or off."),
        boo("fogvolumes", "Fog volumes", "Lighting_FogVolumes", "On or off."),
        boo("dof", "Depth of field", "DoF", "On or off."),
        boo("hdstream", "HD streaming while flying", "HdStreamingInFlight", "On or off."),
    ]
}

/// GTA V Legacy: `settings.xml` under Documents\Rockstar Games\GTA V (community documentation).
pub fn gta5_legacy() -> Adapter {
    Adapter {
        game_id: "gta5-legacy",
        status: "experimental",
        summary: "Reads and edits settings.xml. Element names and ranges come from community documentation and are only tested against fixture files, not a real game. Only settings that exist in your file are shown.",
        file_name: "settings.xml",
        documents_subdir: &["Rockstar Games", "GTA V"],
        base: Base::Documents,
        defs: gta5_defs(),
    }
}

/// FiveM keeps its own copy of the same settings schema in `gta5_settings.xml` under CitizenFX.
pub fn fivem() -> Adapter {
    Adapter {
        game_id: "fivem",
        status: "experimental",
        summary: "FiveM keeps its graphics settings in its own gta5_settings.xml (CitizenFX folder), using the same layout as GTA V. Only tested against fixture files, not a real install. Only settings that exist in your file are shown.",
        file_name: "gta5_settings.xml",
        documents_subdir: &["CitizenFX"],
        base: Base::AppData,
        defs: gta5_defs(),
    }
}

/// Red Dead Redemption 2: `system.xml` under Documents\Rockstar Games\Red Dead Redemption 2\Settings.
/// Real stored values are shown. The full list of valid values is not verified, so nothing is editable.
pub fn rdr2() -> Adapter {
    let ro = |id, label, tag| Def { id, label, section: "", tag, kind: Kind_::ReadOnly, note: NOTE_RAW };
    Adapter {
        game_id: "rdr2",
        status: "read-only",
        summary: "Shows the values stored in system.xml. Editing is switched off because the valid values for each setting are not verified. Change them in the game's own menu (close ModForge's view first, the game rewrites this file).",
        file_name: "system.xml",
        documents_subdir: &["Rockstar Games", "Red Dead Redemption 2", "Settings"],
        base: Base::Documents,
        defs: vec![
            ro("preset", "Quality preset", "graphicsQualityPreset"),
            ro("width", "Resolution width", "screenWidth"),
            ro("height", "Resolution height", "screenHeight"),
            ro("windowed", "Display mode", "windowed"),
            ro("vsync", "VSync", "vSync"),
            ro("triple", "Triple buffering", "tripleBuffered"),
            ro("shadow", "Shadow quality", "shadowQuality"),
            ro("aniso", "Anisotropic filtering", "anisotropicFiltering"),
            ro("msaa", "MSAA", "msaa"),
            ro("fxaa", "FXAA", "fxaaEnabled"),
            ro("dlss", "DLSS mode", "dlssIndex"),
            ro("dlssq", "DLSS quality", "dlssQuality"),
            ro("lod", "Level of detail scale", "lodScale"),
            ro("grass", "Grass level of detail", "grassLod"),
            ro("blur", "Motion blur limit", "motionBlurLimit"),
            ro("gamma", "Gamma", "gamma"),
        ],
    }
}

pub fn adapter_for(game_id: &str) -> Option<Adapter> {
    match game_id {
        "gta5-legacy" => Some(gta5_legacy()),
        "fivem" => Some(fivem()),
        "rdr2" => Some(rdr2()),
        _ => None,
    }
}

/// Why a game has no graphics adapter.
pub fn unavailable_reason(game_id: &str) -> &'static str {
    match game_id {
        "gta5-enhanced" => "Research required: the Enhanced edition's configuration file has not been verified, and Legacy settings are never applied to it.",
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

/// Byte range of the value of `<tag ...>` inside `<section>...</section>` (the whole file when the
/// section is empty): the `value="..."` attribute, or the element's text when it has no attribute.
fn locate(xml: &str, section: &str, tag: &str) -> Option<(usize, usize)> {
    let (s_start, s_end) = if section.is_empty() {
        (0, xml.len())
    } else {
        let open = format!("<{section}");
        let s = xml.find(&open).filter(|&i| xml[i + open.len()..].starts_with(['>', ' ', '/', '\r', '\n', '\t']))?;
        (s, xml[s..].find(&format!("</{section}>")).map(|e| s + e).unwrap_or(xml.len()))
    };
    let body = &xml[s_start..s_end];
    let t_open = format!("<{tag}");
    let mut from = 0;
    while let Some(i) = body[from..].find(&t_open) {
        let at = from + i;
        let after = &body[at + t_open.len()..];
        if after.starts_with([' ', '\t', '\r', '\n', '>', '/']) {
            let tag_end = body[at..].find('>')? + at;
            let tag_text = &body[at..tag_end];
            if let Some(k) = tag_text.find("value=\"") {
                let k = k + "value=\"".len();
                let len = tag_text[k..].find('"')?;
                return Some((s_start + at + k, s_start + at + k + len));
            }
            if tag_text.ends_with('/') {
                return None;
            }
            let text_start = tag_end + 1;
            let len = body[text_start..].find(&format!("</{tag}>"))?;
            let t = &body[text_start..text_start + len];
            if t.contains('<') {
                return None;
            }
            return Some((s_start + text_start, s_start + text_start + len));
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
    /// Names for `choices`, in the same order (empty when there are none).
    pub labels: Vec<&'static str>,
    pub editable: bool,
    /// "present" or "not-in-file".
    pub presence: &'static str,
    pub note: &'static str,
}

pub fn read_view(a: &Adapter, xml: &str) -> Vec<SettingView> {
    a.defs.iter().map(|d| {
        let value = locate(xml, d.section, d.tag).map(|(s, e)| xml[s..e].to_string());
        let present = value.is_some();
        let (kind, min, max, choices, labels) = match &d.kind {
            Kind_::Int { min, max } => ("int", Some(*min as f64), Some(*max as f64), vec![], vec![]),
            Kind_::Float { min, max } => ("float", Some(*min), Some(*max), vec![], vec![]),
            Kind_::Choice(c) => ("choice", None, None, c.to_vec(), vec![]),
            Kind_::Labeled(o) => ("choice", None, None, o.iter().map(|x| x.0).collect(), o.iter().map(|x| x.1).collect()),
            Kind_::Bool => ("bool", None, None, vec![], vec![]),
            Kind_::ReadOnly => ("readonly", None, None, vec![], vec![]),
        };
        SettingView { id: d.id, label: d.label, value, kind, min, max, choices, labels, editable: present && !matches!(d.kind, Kind_::ReadOnly), presence: if present { "present" } else { "not-in-file" }, note: d.note }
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
        Kind_::Labeled(o) => match v.parse::<i64>() {
            Ok(n) if o.iter().any(|x| x.0 == n) => Ok(n.to_string()),
            _ => bad(format!("choose one of {}.", o.iter().map(|x| x.1).collect::<Vec<_>>().join(", "))),
        },
        Kind_::Bool => match v {
            "true" | "false" => Ok(v.to_string()),
            _ => bad("choose On or Off.".into()),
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
