//! Shared vocabulary for Save Studio. Status words match the Phase 3 brief.
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Pc,
    Ps5,
}
impl Platform {
    pub fn as_str(&self) -> &'static str {
        match self {
            Platform::Pc => "pc",
            Platform::Ps5 => "ps5",
        }
    }
}

/// How a piece of save data can be treated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DataStatus {
    Readable,
    Editable,
    ReadOnly,
    /// Encrypted or otherwise protected. ModForge shows no values for it.
    Protected,
    Unsupported,
}

/// How far ModForge supports a feature. Never "supported" without tests on real data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Support {
    Experimental,
    ReadOnly,
    NotSupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Identified {
    /// Name, size and header agree with the layout we know. That layout comes from third-party
    /// descriptions, not from the game's maker, so this is not a guarantee.
    Matches,
    /// Only partly matches (for example by name alone). Treated as read-only.
    Unverified,
    NoMatch,
}
impl Identified {
    pub fn as_str(&self) -> &'static str {
        match self {
            Identified::Matches => "matches",
            Identified::Unverified => "unverified",
            Identified::NoMatch => "no_match",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    /// "file", "header" or "payload".
    pub group: &'static str,
    pub label: String,
    pub status: DataStatus,
    pub value: Option<String>,
    pub note: Option<String>,
}

impl Section {
    pub fn new(group: &'static str, label: &str, status: DataStatus, value: Option<String>, note: Option<&str>) -> Self {
        Section { group, label: label.to_string(), status, value, note: note.map(str::to_string) }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inspection {
    pub adapter_id: String,
    pub game_id: String,
    pub game_name: String,
    pub platform: Platform,
    pub identified: Identified,
    pub reason: String,
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Feature {
    pub label: String,
    pub support: Support,
    pub note: String,
}
impl Feature {
    pub fn new(label: &str, support: Support, note: &str) -> Self {
        Feature { label: label.into(), support, note: note.into() }
    }
}
