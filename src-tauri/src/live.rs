//! ModForge Live ↔ Desktop: the shared preferences file and the in-game menu's status file (both under %LOCALAPPDATA%\ModForge\live).
//! Format and rules: `mf_live::sync`. Best effort: a failure here never blocks saving a setting.
use serde::Serialize;
use std::path::PathBuf;

fn dir() -> PathBuf { std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("ModForge").join("live") }
fn secs() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

/// Called whenever the Desktop saves `live_prefs`: mirror it to the file the in-game menu reads.
pub fn write_desktop(json: &str) {
    let d = dir();
    if std::fs::create_dir_all(&d).is_err() { return; }
    let text = mf_live::sync::desktop_text(json, secs());
    if let Err(e) = std::fs::write(d.join("prefs.json"), text) { tracing::warn!("could not write the in-game menu preferences file: {e}"); }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameChange { json: String, at: u64 }

/// Preferences the game changed since `last_seen_at` (Unix seconds), if any.
#[tauri::command]
pub fn live_game_changes(last_seen_at: u64) -> Option<GameChange> {
    let text = std::fs::read_to_string(dir().join("prefs.json")).ok()?;
    mf_live::sync::game_change_for_desktop(&text, last_seen_at).map(|(json, at)| GameChange { json, at })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveStatus {
    /// Parsed status.json written by the in-game menu, when the game has run it.
    status: Option<serde_json::Value>,
    prefs_file: bool,
    folder: String,
    /// overlay-disabled.json: why the overlay switched itself off (present until the person re-enables it).
    recovery: Option<serde_json::Value>,
    /// GTA V's display mode read from its settings.xml (works with the game closed).
    display: serde_json::Value,
}

/// GTA V's display mode, read (never written) from Documents\Rockstar Games\GTA V\settings.xml.
fn read_display() -> serde_json::Value {
    let mut roots: Vec<PathBuf> = vec![];
    if let Some(u) = std::env::var_os("USERPROFILE").map(PathBuf::from) { roots.push(u.join("Documents")); roots.push(u.join("OneDrive").join("Documents")); }
    for r in roots {
        let f = r.join("Rockstar Games").join("GTA V").join("settings.xml");
        if let Ok(t) = std::fs::read_to_string(&f) {
            return match mf_live::health::display_mode_from_settings(&t) {
                Some((m, raw)) => serde_json::json!({ "mode": m, "raw": raw, "advice": mf_live::health::display_advice(m), "pauseOnFocusLoss": mf_live::health::pause_on_focus_loss(&t) }),
                None => serde_json::json!({ "mode": "unknown", "advice": mf_live::health::display_advice(mf_live::health::DisplayMode::Unknown) }),
            };
        }
    }
    serde_json::json!({ "mode": "unknown", "advice": "GTA V's settings.xml was not found." })
}

/// Turn the in-game overlay back on after it switched itself off. The game notices within a second.
#[tauri::command]
pub fn live_clear_recovery() -> Result<(), String> {
    match std::fs::remove_file(dir().join("overlay-disabled.json")) { Ok(()) => Ok(()), Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()), Err(e) => Err(e.to_string()) }
}

#[tauri::command]
pub fn live_status() -> LiveStatus {
    let d = dir();
    LiveStatus { status: std::fs::read_to_string(d.join("status.json")).ok().and_then(|t| serde_json::from_str(&t).ok()), prefs_file: d.join("prefs.json").is_file(), folder: d.display().to_string(), recovery: std::fs::read_to_string(d.join("overlay-disabled.json")).ok().and_then(|t| serde_json::from_str(&t).ok()), display: read_display() }
}
