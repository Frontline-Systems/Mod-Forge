use mf_backup::{BackupPlan, RestorePlan};
use mf_core::paths::AppPaths;
use mf_db::Db;
use mf_studio::{modsfolder, mods};
use mf_log::LogGuard;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct StudioPlans {
    pub mods_folder: HashMap<String, modsfolder::Plan>,
    pub install: HashMap<String, mods::InstallPlan>,
    pub uninstall: HashMap<String, mods::UninstallPlan>,
    pub repair: HashMap<String, mf_installer::repair::RepairPlan>,
    pub profile_apply: HashMap<String, mf_installer::profiles::ApplyPlan>,
    pub graphics: HashMap<String, mf_manage::settings::SettingsPlan>,
}

pub struct Inner {
    pub db: Db,
    pub paths: AppPaths,
    /// Plans prepared by the backend. The UI executes a plan by id, so it can
    /// only ever run exactly what was previewed.
    pub backup_plans: Mutex<HashMap<String, BackupPlan>>,
    pub restore_plans: Mutex<HashMap<String, RestorePlan>>,
    pub studio_plans: Mutex<StudioPlans>,
    pub log_guard: Mutex<Option<LogGuard>>,
}

#[derive(Clone)]
pub struct AppState(pub Arc<Inner>);

impl Inner {
    /// Record an event in the log file and the activity table.
    pub fn activity(&self, level: &str, category: &str, message: &str) {
        match level {
            "error" => tracing::error!(category, "{message}"),
            "warn" => tracing::warn!(category, "{message}"),
            _ => tracing::info!(category, "{message}"),
        }
        if let Err(e) = self.db.log_activity(level, category, message, None) {
            tracing::error!("could not write to the activity log: {e}");
        }
    }

    /// ModForge's own copy of imported mods.
    pub fn library_root(&self) -> PathBuf {
        self.paths.data_dir.join("mod-library")
    }

    /// ModForge's own copies of imported saves. Originals are never stored here.
    pub fn saves_imports_root(&self) -> PathBuf {
        self.paths.data_dir.join("saves").join("imports")
    }

    /// Where backups are stored: the user's setting, or the default folder.
    pub fn backup_root(&self) -> PathBuf {
        match self.db.get_setting("backup_root") {
            Ok(Some(v)) if !v.is_empty() => PathBuf::from(v),
            _ => self.paths.default_backup_root.clone(),
        }
    }
}
