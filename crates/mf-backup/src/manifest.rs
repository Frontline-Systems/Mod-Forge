use mf_core::{Error, IoContext, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestSource {
    pub index: usize,
    pub path: String,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// Path inside the backup's data folder, always `/`-separated: `<source index>/<relative path>`.
    pub rel: String,
    /// Absolute path the file was copied from.
    pub original: String,
    pub size: u64,
    pub blake3: String,
    pub modified: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub version: u32,
    pub id: String,
    pub label: String,
    pub kind: String,
    pub created_at: String,
    pub app_version: String,
    pub sources: Vec<ManifestSource>,
    pub entries: Vec<Entry>,
}

impl Manifest {
    pub fn write(&self, dir: &Path) -> Result<()> {
        let json = serde_json::to_vec_pretty(self).map_err(|e| Error::Other(e.to_string()))?;
        std::fs::write(dir.join(crate::MANIFEST_FILE), json).ctx(|| "Could not write the backup manifest".into())
    }

    pub fn read(dir: &Path) -> Result<Manifest> {
        let p = dir.join(crate::MANIFEST_FILE);
        let bytes = std::fs::read(&p).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => Error::NotFound("That folder is not a ModForge backup (no manifest)".into()),
            _ => Error::Io { context: "Could not read the backup manifest".into(), source: e },
        })?;
        let m: Manifest = serde_json::from_slice(&bytes)
            .map_err(|e| Error::Invalid(format!("The backup manifest is damaged: {e}")))?;
        if m.version != 1 {
            return Err(Error::Invalid(format!("Unsupported backup format version {}", m.version)));
        }
        Ok(m)
    }
}
