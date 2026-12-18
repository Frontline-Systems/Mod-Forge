//! Definitions and validation for persisted application settings.
//! The database stores plain strings; this module is the single place that
//! decides which keys exist, their defaults and which values are legal.
use crate::{safety, Error, Result};
use std::path::Path;

pub enum Kind {
    Enum(&'static [&'static str]),
    Bool,
    /// Empty string (use the default) or an absolute, non-protected folder path.
    Folder,
    /// Empty (not configured) or an https URL; plain http only for localhost development.
    Url,
}

pub struct Def {
    pub key: &'static str,
    pub default: &'static str,
    pub kind: Kind,
}

pub const DEFS: &[Def] = &[
    Def { key: "theme", default: "charcoal", kind: Kind::Enum(&["charcoal", "black"]) },
    Def { key: "density", default: "comfortable", kind: Kind::Enum(&["comfortable", "compact"]) },
    Def { key: "reduce_motion", default: "false", kind: Kind::Bool },
    Def { key: "start_page", default: "overview", kind: Kind::Enum(&["overview", "library"]) },
    Def { key: "log_level", default: "info", kind: Kind::Enum(&["error", "warn", "info", "debug"]) },
    Def { key: "backup_root", default: "", kind: Kind::Folder },
    Def { key: "cloud_api_url", default: "", kind: Kind::Url },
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
        Kind::Url => validate_url(value),
    }
}

fn validate_url(value: &str) -> Result<String> {
    if value.is_empty() {
        return Ok(String::new());
    }
    let bad = || Error::Invalid("Enter an https:// address (http:// is only allowed for localhost)".into());
    if value.chars().any(|c| c.is_whitespace() || c.is_control()) || value.contains('@') || value.contains('?') || value.contains('#') {
        return Err(bad());
    }
    let (scheme, rest) = value.split_once("://").ok_or_else(bad)?;
    let host_port = rest.split('/').next().unwrap_or("");
    let host = if host_port.starts_with('[') {
        host_port.split(']').next().unwrap_or("").trim_start_matches('[')
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    if host.is_empty() {
        return Err(bad());
    }
    let local = matches!(host, "localhost" | "127.0.0.1" | "::1");
    match scheme {
        "https" => {}
        "http" if local => {}
        _ => return Err(bad()),
    }
    Ok(value.trim_end_matches('/').to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cloud_url_rules() {
        assert_eq!(validate("cloud_api_url", "").unwrap(), "");
        assert_eq!(validate("cloud_api_url", "https://api.example.com/").unwrap(), "https://api.example.com");
        assert!(validate("cloud_api_url", "http://localhost:8787").is_ok());
        assert!(validate("cloud_api_url", "http://example.com").is_err());
        assert!(validate("cloud_api_url", "https://user@example.com").is_err());
        assert!(validate("cloud_api_url", "ftp://x").is_err());
        assert!(validate("cloud_api_url", "https://").is_err());
        assert!(validate("cloud_api_url", "https://a b.com").is_err());
    }

    #[test]
    fn validates_values() {
        assert!(validate("theme", "black").is_ok());
        assert!(validate("theme", "neon").is_err());
        assert!(validate("reduce_motion", "yes").is_err());
        assert!(validate("nope", "x").is_err());
        assert_eq!(validate("backup_root", "").unwrap(), "");
        assert!(validate("backup_root", "relative").is_err());
    }
}
