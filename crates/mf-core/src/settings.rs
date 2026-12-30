//! Definitions and validation for persisted application settings.
//! The database stores plain strings; this module is the single place that
//! decides which keys exist, their defaults and which values are legal.
use crate::{safety, Error, Result};
use std::path::Path;

pub enum Kind {
    Enum(&'static [&'static str]),
    Bool,
    /// Integer within an inclusive range.
    Int(i64, i64),
    /// Free text up to a length (no control characters).
    Text(usize),
    /// A built-in theme id or `custom:<id>` for a user theme.
    Theme,
    /// A JSON array of objects, up to a size. Holds configuration only; the app never executes it.
    JsonList(usize),
    /// Empty string, or a #RRGGBB colour.
    Colour,
    /// Empty string (use the default) or an absolute, non-protected folder path.
    Folder,
}

pub struct Def {
    pub key: &'static str,
    pub default: &'static str,
    pub kind: Kind,
}

pub const DEFS: &[Def] = &[
    Def { key: "theme", default: "forge", kind: Kind::Theme },
    Def { key: "bg_style", default: "charcoal", kind: Kind::Enum(&["charcoal", "black"]) },
    Def { key: "custom_themes", default: "[]", kind: Kind::JsonList(98_304) },
    // ModForge Live menu preferences: one compact JSON object, validated again by the app when it is read.
    Def { key: "live_prefs", default: "", kind: Kind::Text(8_000) },
    Def { key: "seasonal_auto", default: "false", kind: Kind::Bool },
    Def { key: "seasonal_dismissed", default: "", kind: Kind::Text(40) },
    Def { key: "seasonal_fx", default: "true", kind: Kind::Bool },
    Def { key: "accent_glow", default: "false", kind: Kind::Bool },
    Def { key: "gradient_fx", default: "false", kind: Kind::Bool },
    Def { key: "page_transitions", default: "true", kind: Kind::Bool },
    Def { key: "animate_headers", default: "false", kind: Kind::Bool },
    Def { key: "sidebar_collapsed", default: "false", kind: Kind::Bool },
    Def { key: "sidebar_labels", default: "false", kind: Kind::Bool },
    // Sidebar (navigation) appearance. Layout A (grouped) is the default for new installations.
    Def { key: "sidebar_layout", default: "grouped", kind: Kind::Enum(&["grouped", "expandable", "compact"]) },
    Def { key: "sidebar_width", default: "256", kind: Kind::Int(200, 320) },
    Def { key: "sidebar_spacing", default: "normal", kind: Kind::Enum(&["tight", "normal", "roomy"]) },
    Def { key: "sidebar_icons", default: "true", kind: Kind::Bool },
    Def { key: "sidebar_headings", default: "true", kind: Kind::Bool },
    Def { key: "sidebar_soon", default: "true", kind: Kind::Bool },
    Def { key: "sidebar_anim", default: "true", kind: Kind::Bool },
    // Collapsed group ids for the expandable layout, comma separated.
    Def { key: "sidebar_groups", default: "", kind: Kind::Text(120) },
    Def { key: "ui_scale", default: "100", kind: Kind::Int(90, 125) },
    Def { key: "card_radius", default: "10", kind: Kind::Int(4, 20) },
    Def { key: "banner_mode", default: "spotlight", kind: Kind::Enum(&["spotlight", "original", "installed", "rotating", "seasonal", "custom", "off"]) },
    Def { key: "banner_image", default: "", kind: Kind::Text(600) },
    Def { key: "banner_pos_x", default: "50", kind: Kind::Int(0, 100) },
    Def { key: "banner_pos_y", default: "50", kind: Kind::Int(0, 100) },
    Def { key: "banner_brightness", default: "100", kind: Kind::Int(40, 140) },
    Def { key: "banner_overlay", default: "25", kind: Kind::Int(0, 80) },
    Def { key: "banner_height", default: "190", kind: Kind::Int(120, 360) },
    Def { key: "density", default: "comfortable", kind: Kind::Enum(&["comfortable", "compact"]) },
    Def { key: "reduce_motion", default: "false", kind: Kind::Bool },
    // Accent override: empty follows the theme, otherwise #RRGGBB.
    Def { key: "accent", default: "", kind: Kind::Colour },
    // Application updates. An unset channel follows the running build (mf_update::Channel::resolve).
    Def { key: "update_channel", default: "stable", kind: Kind::Enum(&["stable", "development"]) },
    Def { key: "update_auto_check", default: "true", kind: Kind::Bool },
    Def { key: "start_page", default: "overview", kind: Kind::Enum(&["overview", "library"]) },
    Def { key: "log_level", default: "info", kind: Kind::Enum(&["error", "warn", "info", "debug"]) },
    Def { key: "backup_root", default: "", kind: Kind::Folder },
    // Save Studio (PC): scan on open, user-chosen save folders per game, default export folder.
    Def { key: "ss_autoscan", default: "true", kind: Kind::Bool },
    Def { key: "ss_bg_refresh", default: "true", kind: Kind::Bool },
    Def { key: "ss_last_game", default: "", kind: Kind::Text(40) },
    Def { key: "ss_last_save", default: "", kind: Kind::Text(80) },
    Def { key: "ss_dir_gta5-legacy", default: "", kind: Kind::Folder },
    Def { key: "ss_dir_gta5-enhanced", default: "", kind: Kind::Folder },
    Def { key: "ss_dir_rdr2", default: "", kind: Kind::Folder },
    Def { key: "ss_export_dir", default: "", kind: Kind::Folder },
];

pub fn def(key: &str) -> Option<&'static Def> {
    DEFS.iter().find(|d| d.key == key)
}

/// Validate a value for a key and return the normalised value to store.
pub fn validate(key: &str, value: &str) -> Result<String> {
    let d = def(key).ok_or_else(|| Error::Invalid(format!("Unknown setting '{key}'")))?;
    let value = value.trim();
    match &d.kind {
        Kind::Enum(allowed) => {
            if allowed.contains(&value) {
                Ok(value.to_string())
            } else {
                Err(Error::Invalid(format!("'{value}' is not a valid value for {key}")))
            }
        }
        Kind::Bool => match value {
            "true" | "false" => Ok(value.to_string()),
            _ => Err(Error::Invalid(format!("{key} must be true or false"))),
        },
        Kind::Int(lo, hi) => match value.parse::<i64>() {
            Ok(n) if n >= *lo && n <= *hi => Ok(n.to_string()),
            _ => Err(Error::Invalid(format!("{key} must be a whole number from {lo} to {hi}"))),
        },
        Kind::Text(max) => {
            if value.chars().count() > *max || value.chars().any(|c| c.is_control()) {
                Err(Error::Invalid(format!("{key} is too long or has invalid characters")))
            } else {
                Ok(value.to_string())
            }
        }
        Kind::Theme => {
            let builtin = ["forge", "graphite", "midnight", "ember", "blue", "green", "purple", "silver", "gold", "halloween", "christmas", "newyear", "black", "charcoal"];
            let custom = value.strip_prefix("custom:").map(|id| !id.is_empty() && id.len() <= 40 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')).unwrap_or(false);
            if builtin.contains(&value) || custom { Ok(value.to_string()) } else { Err(Error::Invalid(format!("'{value}' is not a valid theme"))) }
        }
        Kind::Colour => {
            let ok = value.is_empty() || (value.len() == 7 && value.starts_with('#') && value[1..].bytes().all(|b| b.is_ascii_hexdigit()));
            if ok { Ok(value.to_string()) } else { Err(Error::Invalid(format!("'{value}' is not a #RRGGBB colour"))) }
        }
        Kind::JsonList(max) => {
            if value.len() > *max {
                return Err(Error::Invalid(format!("{key} is too large")));
            }
            let v: serde_json::Value = serde_json::from_str(value).map_err(|_| Error::Invalid(format!("{key} is not valid JSON")))?;
            match v.as_array() {
                Some(a) if a.len() <= 24 && a.iter().all(|x| x.is_object()) => Ok(value.to_string()),
                _ => Err(Error::Invalid(format!("{key} must be a list of up to 24 themes"))),
            }
        }
        Kind::Folder => {
            if value.is_empty() {
                return Ok(String::new());
            }
            let p = Path::new(value);
            safety::require_clean_absolute(p, "The storage location")?;
            if let Some(why) = safety::protected_write_reason(p) {
                return Err(Error::Blocked(format!("That folder cannot be used because {why}")));
            }
            Ok(value.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sidebar_settings_have_safe_defaults_and_limits() {
        assert_eq!(def("sidebar_layout").unwrap().default, "grouped");
        assert!(validate("sidebar_layout", "expandable").is_ok() && validate("sidebar_layout", "compact").is_ok());
        assert!(validate("sidebar_layout", "wide").is_err());
        assert!(validate("sidebar_width", "250").is_ok() && validate("sidebar_width", "100").is_err() && validate("sidebar_width", "999").is_err());
        assert!(validate("sidebar_spacing", "roomy").is_ok() && validate("sidebar_spacing", "huge").is_err());
        for k in ["sidebar_icons", "sidebar_headings", "sidebar_soon", "sidebar_anim"] { assert_eq!(def(k).unwrap().default, "true"); assert!(validate(k, "maybe").is_err()); }
        assert!(validate("sidebar_groups", "modding,ingame").is_ok() && validate("sidebar_groups", &"x".repeat(200)).is_err());
    }

    #[test]
    fn accent_and_update_settings() {
        assert!(validate("accent", "").is_ok() && validate("accent", "#1E90FF").is_ok());
        for bad in ["1E90FF", "#12345", "#12345g", "red", "#éa1", "#123456;x"] { assert!(validate("accent", bad).is_err(), "{bad}"); }
        assert_eq!(def("update_channel").unwrap().default, "stable");
        assert!(validate("update_channel", "development").is_ok() && validate("update_channel", "nightly").is_err());
        assert_eq!(validate("banner_mode", "original").unwrap(), "original");
    }

    #[test]
    fn validates_values() {
        assert!(validate("theme", "black").is_ok());
        assert!(validate("theme", "blue").is_ok());
        assert!(validate("theme", "green").is_ok());
        assert!(validate("theme", "neon").is_err());
        assert!(validate("theme", "purple").is_ok());
        assert!(validate("theme", "halloween").is_ok());
        assert!(validate("theme", "custom:my-theme-1").is_ok());
        assert!(validate("theme", "custom:Bad Id").is_err());
        assert!(validate("theme", "custom:").is_err());
        assert!(validate("bg_style", "black").is_ok());
        assert_eq!(validate("ui_scale", "110").unwrap(), "110");
        assert!(validate("ui_scale", "300").is_err());
        assert!(validate("banner_height", "abc").is_err());
        assert!(validate("seasonal_dismissed", "line\nbreak").is_err());
        assert!(validate("live_prefs", "{\"layout\":\"B\"}").is_ok());
        assert!(validate("live_prefs", &"x".repeat(8_001)).is_err());
        assert!(validate("custom_themes", "[]").is_ok());
        assert!(validate("custom_themes", "{\"a\":1}").is_err());
        assert!(validate("custom_themes", "[1]").is_err());
        assert!(validate("custom_themes", "not json").is_err());
        assert!(validate("reduce_motion", "yes").is_err());
        assert!(validate("nope", "x").is_err());
        assert_eq!(validate("backup_root", "").unwrap(), "");
        assert!(validate("backup_root", "relative").is_err());
    }
}
