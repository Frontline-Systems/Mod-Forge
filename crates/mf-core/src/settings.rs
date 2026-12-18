//! Definitions and validation for persisted application settings.
//! The database stores plain strings; this module is the single place that
//! decides which keys exist, their defaults and which values are legal.
use crate::{safety, Error, Result};
use std::path::Path;

pub enum Kind {
    Enum(&'static [&'static str]),
    Bool,
    /// Empty string (use the default) or a #RRGGBB colour.
    Color,
    /// Empty string (use the default) or an absolute, non-protected folder path.
    Folder,
}

pub struct Def {
    pub key: &'static str,
    pub default: &'static str,
    pub kind: Kind,
}

pub const DEFS: &[Def] = &[
    Def { key: "theme", default: "forge", kind: Kind::Enum(&["forge", "blue", "green", "purple", "silver", "gold", "custom", "black", "charcoal"]) },
    Def { key: "bg_style", default: "charcoal", kind: Kind::Enum(&["charcoal", "black"]) },
    Def { key: "accent_glow", default: "true", kind: Kind::Bool },
    Def { key: "page_transitions", default: "true", kind: Kind::Bool },
    Def { key: "animate_headers", default: "true", kind: Kind::Bool },
    Def { key: "custom_accent", default: "", kind: Kind::Color },
    Def { key: "custom_bg", default: "", kind: Kind::Color },
    Def { key: "density", default: "comfortable", kind: Kind::Enum(&["comfortable", "compact"]) },
    Def { key: "reduce_motion", default: "false", kind: Kind::Bool },
    Def { key: "start_page", default: "overview", kind: Kind::Enum(&["overview", "library"]) },
    Def { key: "log_level", default: "info", kind: Kind::Enum(&["error", "warn", "info", "debug"]) },
    Def { key: "backup_root", default: "", kind: Kind::Folder },
    // Save Studio (PC): scan on open, user-chosen save folders per game, default export folder.
    Def { key: "ss_autoscan", default: "true", kind: Kind::Bool },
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
        Kind::Color => {
            let ok = value.is_empty() || (value.len() == 7 && value.starts_with('#') && value[1..].chars().all(|c| c.is_ascii_hexdigit()));
            if ok { Ok(value.to_string()) } else { Err(Error::Invalid(format!("{key} must be a colour like #E51E35"))) }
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
    fn validates_values() {
        assert!(validate("theme", "black").is_ok());
        assert!(validate("theme", "blue").is_ok());
        assert!(validate("theme", "green").is_ok());
        assert!(validate("theme", "neon").is_err());
        assert!(validate("theme", "purple").is_ok());
        assert!(validate("custom_accent", "#E51E35").is_ok());
        assert!(validate("custom_accent", "red").is_err());
        assert!(validate("custom_accent", "").is_ok());
        assert!(validate("bg_style", "black").is_ok());
        assert!(validate("reduce_motion", "yes").is_err());
        assert!(validate("nope", "x").is_err());
        assert_eq!(validate("backup_root", "").unwrap(), "");
        assert!(validate("backup_root", "relative").is_err());
    }
}
