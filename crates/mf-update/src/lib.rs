//! Update policy for the ModForge application itself: which feed a channel reads, and whether a
//! release manifest is acceptable. Pure logic with no network or file access, so all of it is tested.
//!
//! This sits *in front of* signature checking, it does not replace it. A manifest that passes here still
//! only leads to an install if the downloaded package matches the public key built into the app.

use semver::Version;
use serde::Serialize;
use serde_json::Value;
use url::Url;

/// The only repository update packages may come from.
pub const REPO: &str = "Frontline-Systems/Mod-Forge";
/// Rolling release that holds the development feed. GitHub's "latest" link never points at a pre-release.
pub const DEVELOPMENT_TAG: &str = "channel-development";
const MAX_NOTES: usize = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Stable,
    Development,
}

impl Channel {
    pub fn parse(s: &str) -> Channel {
        if s == "development" { Channel::Development } else { Channel::Stable }
    }
    /// The channel in use. Until the user chooses one, a development build follows development, so testers are
    /// offered the next test build, and a finished build follows stable.
    pub fn resolve(chosen: Option<&str>, running: &str) -> Channel {
        match chosen {
            Some(c) if !c.is_empty() => Channel::parse(c),
            _ if Version::parse(running).is_ok_and(|v| !v.pre.is_empty()) => Channel::Development,
            _ => Channel::Stable,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self { Channel::Stable => "stable", Channel::Development => "development" }
    }
    /// Feeds to ask. Development also reads the stable feed, so a tester is never stranded on an old
    /// development build after a newer stable release.
    pub fn feeds(self) -> Vec<String> {
        let stable = format!("https://github.com/{REPO}/releases/latest/download/latest.json");
        match self {
            Channel::Stable => vec![stable],
            Channel::Development => vec![format!("https://github.com/{REPO}/releases/download/{DEVELOPMENT_TAG}/latest.json"), stable],
        }
    }
}

/// Why a manifest was refused. The text is shown to the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejected(pub String);
impl std::fmt::Display for Rejected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(&self.0) }
}
impl std::error::Error for Rejected {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub version: String,
    pub notes: Option<String>,
    pub published: Option<String>,
    pub url: String,
}

/// Where packages may be downloaded from. Production uses [`Origin::GitHub`]. `Local` exists only so the
/// end-to-end update test can serve a package from this machine; release builds never construct it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin { GitHub, Local }

fn origin_ok(u: &Url, origin: Origin) -> bool {
    if !u.username().is_empty() || u.password().is_some() { return false; }
    match origin {
        Origin::GitHub => u.scheme() == "https" && u.host_str() == Some("github.com") && u.port().is_none()
            && u.path().to_ascii_lowercase().starts_with(&format!("/{}/releases/download/", REPO.to_ascii_lowercase())),
        Origin::Local => matches!(u.host_str(), Some("127.0.0.1" | "localhost")),
    }
}

/// Check a `latest.json` before anything is downloaded. `targets` are tried in order.
pub fn validate(raw: &Value, channel: Channel, targets: &[&str], origin: Origin) -> Result<Release, Rejected> {
    let no = |m: &str| Rejected(format!("The release information was refused: {m}"));
    let o = raw.as_object().ok_or_else(|| no("it is not in the expected format."))?;
    let vs = o.get("version").and_then(Value::as_str).ok_or_else(|| no("it has no version."))?;
    let version = Version::parse(vs.trim_start_matches('v')).map_err(|_| no("its version number is not valid."))?;
    if channel == Channel::Stable && !version.pre.is_empty() {
        return Err(no("it is a development build, and you are on the stable channel."));
    }
    let platforms = o.get("platforms").and_then(Value::as_object).ok_or_else(|| no("it lists no packages."))?;
    let p = targets.iter().find_map(|t| platforms.get(*t)).ok_or_else(|| no("it has no package for this version of Windows."))?;
    let sig = p.get("signature").and_then(Value::as_str).unwrap_or("").trim();
    if sig.len() < 40 { return Err(no("its package is not signed.")); }
    let url = p.get("url").and_then(Value::as_str).unwrap_or("");
    let parsed = Url::parse(url).map_err(|_| no("its download address is not valid."))?;
    if !origin_ok(&parsed, origin) { return Err(no("its download address is not the official ModForge repository.")); }
    let notes = o.get("notes").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(|s| s.chars().take(MAX_NOTES).collect());
    Ok(Release { version: version.to_string(), notes, published: o.get("pub_date").and_then(Value::as_str).map(String::from), url: parsed.to_string() })
}

/// Is `candidate` newer than `current`? Anything unparseable is treated as not newer.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    matches!((Version::parse(candidate), Version::parse(current)), (Ok(a), Ok(b)) if a > b)
}

/// What an attempt left in `installing` state turned out to be, judged by the version now running.
/// Success is only ever claimed when the new version is the one actually running.
pub fn settle(to_version: &str, running: &str) -> bool {
    matches!((Version::parse(to_version), Version::parse(running)), (Ok(a), Ok(b)) if a == b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const T: &[&str] = &["windows-x86_64-nsis", "windows-x86_64"];
    fn m(version: &str, url: &str) -> Value {
        json!({ "version": version, "notes": " Fixes ", "pub_date": "2026-12-30T10:00:00Z",
            "platforms": { "windows-x86_64": { "signature": "x".repeat(80), "url": url } } })
    }
    const GOOD: &str = "https://github.com/Frontline-Systems/Mod-Forge/releases/download/v2.0.0/ModForge_2.0.0_x64-setup.exe";

    #[test]
    fn accepts_an_official_release() {
        let r = validate(&m("2.0.0", GOOD), Channel::Stable, T, Origin::GitHub).unwrap();
        assert_eq!((r.version.as_str(), r.notes.as_deref()), ("2.0.0", Some("Fixes")));
        assert!(validate(&m("v2.0.0", GOOD), Channel::Stable, T, Origin::GitHub).is_ok());
    }
    #[test]
    fn stable_refuses_prereleases_and_development_takes_both() {
        let v = m("2.0.0-alpha.2", GOOD);
        assert!(validate(&v, Channel::Stable, T, Origin::GitHub).is_err());
        assert!(validate(&v, Channel::Development, T, Origin::GitHub).is_ok());
        assert!(validate(&m("2.0.0", GOOD), Channel::Development, T, Origin::GitHub).is_ok());
    }
    #[test]
    fn refuses_other_download_locations() {
        for u in ["http://github.com/Frontline-Systems/Mod-Forge/releases/download/v2/a.exe", "https://github.com/evil/Mod-Forge/releases/download/v2/a.exe",
            "https://github.com.evil.example/Frontline-Systems/Mod-Forge/releases/download/v2/a.exe", "https://github.com@evil.example/Frontline-Systems/Mod-Forge/releases/download/a.exe",
            "https://github.com/Frontline-Systems/Mod-Forge/releases/download/../../../../evil/x/a.exe", "https://github.com:8443/Frontline-Systems/Mod-Forge/releases/download/v2/a.exe",
            "http://127.0.0.1/a.exe", "file:///c:/a.exe", "", "nonsense"] {
            assert!(validate(&m("2.0.0", u), Channel::Stable, T, Origin::GitHub).is_err(), "{u}");
        }
    }
    #[test]
    fn refuses_malformed_manifests() {
        for v in [json!([]), json!({}), json!({"version":"2.0.0"}), json!({"version":"two","platforms":{}}), json!({"version":"2.0.0","platforms":{"darwin-aarch64":{}}}),
            json!({"version":"2.0.0","platforms":{"windows-x86_64":{"url":GOOD}}}), json!({"version":"2.0.0","platforms":{"windows-x86_64":{"url":GOOD,"signature":""}}})] {
            assert!(validate(&v, Channel::Stable, T, Origin::GitHub).is_err(), "{v}");
        }
    }
    #[test]
    fn every_built_in_feed_is_the_official_https_repository() {
        for c in [Channel::Stable, Channel::Development] {
            for f in c.feeds() { assert!(f.starts_with("https://github.com/Frontline-Systems/Mod-Forge/releases/"), "{f}"); }
        }
        assert_eq!(Channel::Stable.feeds().len(), 1);
        assert_eq!(Channel::parse("anything else"), Channel::Stable);
    }
    #[test]
    fn an_unchosen_channel_follows_the_kind_of_build_that_is_running() {
        assert_eq!(Channel::resolve(None, "2.0.0-alpha.1"), Channel::Development);
        assert_eq!(Channel::resolve(None, "2.0.0"), Channel::Stable);
        assert_eq!(Channel::resolve(Some("stable"), "2.0.0-alpha.1"), Channel::Stable);
        assert_eq!(Channel::resolve(Some("development"), "2.0.0"), Channel::Development);
        assert_eq!(Channel::resolve(Some(""), "rubbish"), Channel::Stable);
    }
    #[test]
    fn version_order_covers_the_move_from_0_4_to_2_0() {
        assert!(is_newer("2.0.0-alpha.1", "0.4.29"));
        assert!(is_newer("2.0.0-alpha.2", "2.0.0-alpha.1"));
        assert!(is_newer("2.0.0-alpha.10", "2.0.0-alpha.9"));
        assert!(is_newer("2.0.0", "2.0.0-alpha.10"));
        assert!(!is_newer("0.4.29", "2.0.0-alpha.1") && !is_newer("2.0.0", "2.0.0") && !is_newer("x", "1.0.0"));
    }
    #[test]
    fn an_update_only_counts_when_the_new_version_runs() {
        assert!(settle("2.0.0-alpha.2", "2.0.0-alpha.2"));
        assert!(!settle("2.0.0-alpha.2", "2.0.0-alpha.1") && !settle("", ""));
    }
}
