//! The runtime bundle shipped inside the ModForge installer: `modforge_runtime.asi`, `manifest.json`,
//! optionally an ASI loader. Everything is verified against the manifest before anything is installed.
use mf_core::{Error, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

pub const MANIFEST_NAME: &str = "manifest.json";
pub const SCHEMA: u32 = 1;

pub fn sha256_hex(b: &[u8]) -> String { Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect() }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry { pub name: String, pub sha256: String, pub size: u64 }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LoaderEntry {
    #[serde(flatten)]
    pub file: FileEntry,
    pub version: String,
    pub licence: String,
    /// Name of the licence/notice file shipped next to it. Required for redistribution.
    pub licence_file: String,
}

/// ModForge's own experimental loader (crates/mf-loader). Shipped as `modforge-loader.dll`, installed as `dinput8.dll` only on request.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OwnLoaderEntry {
    #[serde(flatten)]
    pub file: FileEntry,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Compat {
    pub game: String,
    pub editions: Vec<String>,
    /// Build fingerprints verified in a real game. Empty until a real in-game test has passed.
    pub known_builds: Vec<String>,
    pub native_access: bool,
    pub requires_loader: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BundleManifest {
    pub schema: u32,
    pub runtime_version: String,
    pub protocol: u32,
    pub asi: FileEntry,
    #[serde(default)]
    pub loader: Option<LoaderEntry>,
    #[serde(default)]
    pub modforge_loader: Option<OwnLoaderEntry>,
    pub compat: Compat,
    #[serde(default)]
    pub commit: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Bundle { pub manifest: BundleManifest, pub asi: Vec<u8>, pub loader: Option<Vec<u8>>, pub modforge_loader: Option<Vec<u8>>, /** Licence and attribution text for the bundled loader (shown in Runtime Centre). */ pub notices: Option<String> }

impl Bundle {
    /// Load and verify a bundle directory. `app_version` must equal the runtime version (versions travel together).
    pub fn load(dir: &Path, app_version: &str) -> Result<Bundle> {
        let rd = |p: &Path| std::fs::read(p).map_err(|e| Error::Io { context: format!("Could not read {}", p.display()), source: e });
        let manifest: BundleManifest = serde_json::from_slice(&rd(&dir.join(MANIFEST_NAME))?).map_err(|e| Error::Invalid(format!("The runtime manifest is damaged: {e}")))?;
        if manifest.schema != SCHEMA { return Err(Error::Invalid("The runtime manifest is from a different ModForge version.".into())); }
        if manifest.runtime_version != app_version { return Err(Error::Invalid(format!("Runtime {} does not match this app ({app_version}).", manifest.runtime_version))); }
        if manifest.protocol != crate::protocol::PROTOCOL_VERSION { return Err(Error::Invalid("The runtime speaks a different protocol version.".into())); }
        let check = |e: &FileEntry| -> Result<Vec<u8>> {
            if e.name.contains(['/', '\\']) || e.name.contains("..") { return Err(Error::Invalid("Unsafe file name in manifest.".into())); }
            let b = rd(&dir.join(&e.name))?;
            if b.len() as u64 != e.size || sha256_hex(&b) != e.sha256 { return Err(Error::Invalid(format!("{} does not match its recorded hash. The bundle is damaged.", e.name))); }
            Ok(b)
        };
        let asi = check(&manifest.asi)?;
        let (loader, notices) = match &manifest.loader {
            Some(l) => {
                if l.licence_file.is_empty() || l.licence_file.contains(['/', '\\']) || l.licence_file.contains("..") || !dir.join(&l.licence_file).is_file() { return Err(Error::Invalid("A bundled loader must ship with its licence file.".into())); }
                let text = String::from_utf8_lossy(&rd(&dir.join(&l.licence_file))?).into_owned();
                if text.trim().is_empty() { return Err(Error::Invalid("The bundled loader's licence file is empty.".into())); }
                (Some(check(&l.file)?), Some(text))
            }
            None => (None, None),
        };
        let modforge_loader = match &manifest.modforge_loader { Some(l) => Some(check(&l.file)?), None => None };
        Ok(Bundle { manifest, asi, loader, modforge_loader, notices })
    }
}
