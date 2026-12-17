use crate::{IoContext, Result};
use std::path::PathBuf;

/// Where ModForge keeps its own data. Everything lives under one directory.
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub data_dir: PathBuf,
    pub db_path: PathBuf,
    pub log_dir: PathBuf,
    pub default_backup_root: PathBuf,
}

impl AppPaths {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            db_path: data_dir.join("modforge.db"),
            log_dir: data_dir.join("logs"),
            default_backup_root: data_dir.join("backups"),
            data_dir,
        }
    }

    /// Create the data and log directories (the backup root is created on first backup).
    pub fn ensure(&self) -> Result<()> {
        std::fs::create_dir_all(&self.data_dir).ctx(|| "Could not create the ModForge data folder".into())?;
        std::fs::create_dir_all(&self.log_dir).ctx(|| "Could not create the ModForge log folder".into())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout() {
        let d = tempfile::tempdir().unwrap();
        let p = AppPaths::new(d.path().join("ModForge"));
        p.ensure().unwrap();
        assert!(p.log_dir.is_dir());
        assert_eq!(p.db_path.file_name().unwrap(), "modforge.db");
    }
}
