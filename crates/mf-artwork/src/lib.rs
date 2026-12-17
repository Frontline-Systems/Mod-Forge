//! Automatic game artwork: provider lookup, validated download, and a content-addressed local cache.
//!
//! This crate does no networking of its own. A [`Fetcher`] supplied by the application performs
//! requests, which keeps the logic testable and lets the app enforce its own timeouts.
//!
//! Providers, in order of preference:
//! 1. SteamGridDB (only when the user has entered their own API key).
//! 2. The Steam CDN (no key; games with a Steam app id only).
//!
//! Artwork belongs to its owners. It is fetched on the user's PC for display in their own library
//! and is never bundled with ModForge.

mod cache;
mod games;
mod service;

pub use cache::{Cache, Entry};
pub use games::{lookup, GameArt};
pub use service::{alternatives, choose, fetch_game, Alt, Options, Outcome};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Portrait box art, 600x900.
    Cover,
    /// Landscape banner for library cards, about 460x215.
    Banner,
    /// Wide cinematic background, about 1920x620.
    Hero,
    /// Transparent title logo.
    Logo,
    /// Small square icon.
    Icon,
}

impl Kind {
    pub const ALL: [Kind; 5] = [Kind::Cover, Kind::Banner, Kind::Hero, Kind::Logo, Kind::Icon];
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Cover => "cover",
            Kind::Banner => "banner",
            Kind::Hero => "hero",
            Kind::Logo => "logo",
            Kind::Icon => "icon",
        }
    }
    pub fn parse(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
    /// Seconds from a `Retry-After` header, when sent.
    pub retry_after: Option<u64>,
}

pub trait Fetcher: Send + Sync {
    /// GET `url`. `bearer` is sent as an `Authorization: Bearer` header when present.
    fn get(&self, url: &str, bearer: Option<&str>) -> Result<Response, String>;
}

pub const MAX_IMAGE_BYTES: usize = 12 * 1024 * 1024;

/// Only these hosts are ever contacted. Anything else, including redirects to elsewhere, is refused.
pub fn allowed_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() || host.contains('@') || host.contains(':') {
        return false;
    }
    let h = host.to_ascii_lowercase();
    h == "steamgriddb.com" || h.ends_with(".steamgriddb.com") || h.ends_with(".steamstatic.com")
}

/// Identify an image by its first bytes. Returns the file extension.
pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

#[cfg(test)]
mod tests;
