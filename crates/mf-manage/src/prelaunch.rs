//! Pre-launch check. Every item reports what was actually inspected; anything ModForge cannot
//! verify is "unknown" or "not checked", never "passed".
use crate::launch;
use mf_core::Result;
use mf_db::{Db, Installation};
use mf_games::adapter_for;
use mf_installer::{conflicts, repair};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Passed,
    Warning,
    Failed,
    Unknown,
    NotChecked,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Action {
    pub label: &'static str,
    /// Dashboard section to open.
    pub section: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: &'static str,
    pub label: &'static str,
    pub status: Status,
    pub detail: String,
    pub action: Option<Action>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub items: Vec<Item>,
    pub failed: usize,
    pub warnings: usize,
    /// False only when the game cannot be started at all, or the user chose to block on failures.
    pub can_continue: bool,
    pub block_reason: Option<String>,
}

fn it(id: &'static str, label: &'static str, status: Status, detail: impl Into<String>, action: Option<(&'static str, &'static str)>) -> Item {
    Item { id, label, status, detail: detail.into(), action: action.map(|(label, section)| Action { label, section }) }
}

pub fn run(db: &Db, inst: &Installation, settings_file_readable: Option<bool>, pending_settings: bool) -> Result<Report> {
    let dir = Path::new(&inst.path);
    let mut items = Vec::new();
    let mut hard: Option<String> = None;

    // Path and edition.
    let valid = adapter_for(&inst.game_id).map(|a| a.validate(dir).valid).unwrap_or(false);
    if dir.is_dir() && valid {
        items.push(it("path", "Game installation path", Status::Passed, "The folder exists and still matches this game and edition.", None));
    } else {
        hard = Some("The game folder is missing or no longer matches this game. Locate it again in the Games library.".into());
        items.push(it("path", "Game installation path", Status::Failed, "The folder is missing, unreachable, or no longer matches this game.", Some(("Open Overview", "overview"))));
    }

    // Executable.
    let cfg = launch::config(db, inst)?;
    match launch::validate(&inst.game_id, dir, &cfg.exe, &cfg.args) {
        Ok(_) => items.push(it("exe", "Launch executable", Status::Passed, format!("{} is present and allowed.", cfg.exe), None)),
        Err(e) => {
            hard.get_or_insert_with(|| e.to_string());
            items.push(it("exe", "Launch executable", Status::Failed, e.to_string(), Some(("Open Launch Settings", "launch"))));
        }
    }

    // Integrity.
    items.push(it("integrity", "Game file integrity", Status::NotChecked, "ModForge has no trusted reference hashes for the game's own files, so it cannot verify them. Use your launcher's verify option.", None));

    // Configuration.
    if pending_settings {
        items.push(it("config", "Pending configuration changes", Status::Warning, "You have graphics changes that are not applied yet.", Some(("Review Graphics Settings", "graphics"))));
    } else {
        match settings_file_readable {
            Some(true) => items.push(it("config", "Pending configuration changes", Status::Passed, "No unapplied changes, and the settings file could be read.", None)),
            Some(false) => items.push(it("config", "Pending configuration changes", Status::Unknown, "The settings file could not be found or read, so its state is unknown.", Some(("Open Graphics Settings", "graphics")))),
            None => items.push(it("config", "Pending configuration changes", Status::NotChecked, "This game has no graphics settings adapter yet.", None)),
        }
    }

    // Mods.
    let health = repair::scan(db, &inst.game_id, Some(dir))?;
    if health.mods.is_empty() {
        items.push(it("mods", "Installed mod status", Status::Passed, "No mods are installed through ModForge.", None));
    } else if health.damaged == 0 {
        items.push(it("mods", "Installed mod status", Status::Passed, format!("{} installed mod(s); every tracked file matches.", health.mods.len()), None));
    } else {
        items.push(it("mods", "Installed mod status", Status::Warning, format!("{} of {} installed mod(s) have missing or changed files.", health.damaged, health.mods.len()), Some(("Open Repair Centre", "repair"))));
    }

    // Conflicts and dependencies.
    let all = conflicts::scan(db, Some(&inst.game_id))?;
    let blocking = all.iter().filter(|c| c.severity == "blocking" && c.kind != "dependency").count();
    let deps = all.iter().filter(|c| c.kind == "dependency").count();
    items.push(if blocking == 0 { it("conflicts", "Known compatibility conflicts", Status::Passed, "No conflicts between mods in your library were found. This does not prove compatibility with the game.", None) }
        else { it("conflicts", "Known compatibility conflicts", Status::Warning, format!("{blocking} conflict(s) between installed mods."), Some(("Review Compatibility", "compat"))) });
    items.push(if deps == 0 { it("deps", "Missing dependencies", Status::Passed, "Every installed mod's declared requirements are met.", None) }
        else { it("deps", "Missing dependencies", Status::Failed, format!("{deps} installed mod(s) are missing a declared requirement."), Some(("Review Compatibility", "compat"))) });

    // Unfinished operations.
    if health.interrupted.is_empty() {
        items.push(it("ops", "Unfinished operations", Status::Passed, "No interrupted installs or repairs.", None));
    } else {
        items.push(it("ops", "Unfinished operations", Status::Failed, format!("{} operation(s) did not finish and may have left files half-written.", health.interrupted.len()), Some(("Open Repair Centre", "repair"))));
    }

    // Backups.
    let root = inst.path.to_lowercase();
    let backed = db.list_backups()?.iter().any(|b| b.sources.iter().any(|s| s.to_lowercase().starts_with(&root)));
    items.push(if backed { it("backup", "Backup status", Status::Passed, "At least one backup covers files in this game folder.", None) }
        else if health.mods.is_empty() { it("backup", "Backup status", Status::Unknown, "No backup of this game folder exists. Nothing modded is installed, so this is only informational.", Some(("Open Backups", "backups"))) }
        else { it("backup", "Backup status", Status::Warning, "Mods are installed but no backup covers this game folder.", Some(("Open Backups", "backups"))) });

    // Known problems.
    items.push(it("known", "Known launch problems", Status::NotChecked, "ModForge has no database of known launch problems yet.", None));

    let failed = items.iter().filter(|i| i.status == Status::Failed).count();
    let warnings = items.iter().filter(|i| i.status == Status::Warning).count();
    let mut can_continue = hard.is_none();
    let mut block_reason = hard;
    if can_continue && failed > 0 && db.get_launch_settings(inst.id)?.map(|s| s.block_on_failed).unwrap_or(false) {
        can_continue = false;
        block_reason = Some("You chose to block launching when a check fails. Fix the failed items, or turn that option off in Launch Settings.".into());
    }
    Ok(Report { items, failed, warnings, can_continue, block_reason })
}
