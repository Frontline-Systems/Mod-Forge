//! Launch settings and launching. No shell, no scripts: a validated executable that lives directly
//! in the game folder, plus arguments from a fixed per-game list.
use mf_core::{ids::new_id, safety, Error, Result};
use mf_db::{Db, Installation};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchOption {
    pub arg: &'static str,
    pub label: &'static str,
    pub note: &'static str,
}

/// Executables ModForge will start for a game, preferred first. Others are refused.
pub fn exe_candidates(game_id: &str) -> &'static [&'static str] {
    match game_id {
        "gta5-legacy" => &["PlayGTAV.exe", "GTA5.exe"],
        "gta5-enhanced" => &["PlayGTAV.exe", "GTA5_Enhanced.exe"],
        "rdr2" => &["PlayRDR2.exe", "RDR2.exe"],
        "fivem" => &["FiveM.exe"],
        _ => &[],
    }
}

/// Names from `tasklist /FO CSV /NH` output (first column) that match any of `exes`, case-insensitively.
pub fn match_tasklist(output: &str, exes: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for line in output.lines() {
        let name = line.trim().trim_start_matches('"').split('"').next().unwrap_or("");
        if exes.iter().any(|e| e.eq_ignore_ascii_case(name)) && !found.iter().any(|f: &String| f.eq_ignore_ascii_case(name)) { found.push(name.to_string()); }
    }
    found
}

/// Game processes currently running, by executable name. Windows only (uses the built-in `tasklist`); other systems report none, and
/// callers must say "could not check" rather than "not running" there.
pub fn running_game_processes(game_id: &str) -> Option<Vec<String>> {
    let exes = exe_candidates(game_id);
    if exes.is_empty() { return Some(vec![]); }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let out = std::process::Command::new("tasklist").args(["/FO", "CSV", "/NH"]).creation_flags(0x0800_0000).output().ok()?;
        if !out.status.success() { return None; }
        Some(match_tasklist(&String::from_utf8_lossy(&out.stdout), exes))
    }
    #[cfg(not(windows))]
    { None }
}

/// Arguments the user may enable. Anything not listed is refused. Empty means none are supported.
pub fn options(game_id: &str) -> Vec<LaunchOption> {
    match game_id {
        "gta5-legacy" => vec![
            LaunchOption { arg: "-safemode", label: "Safe mode", note: "Starts with default graphics settings. Experimental: not tested against a real install in this build." },
            LaunchOption { arg: "-verify", label: "Verify game files", note: "Asks the game to check its files. Experimental: not tested against a real install in this build." },
            LaunchOption { arg: "-ignoreprofile", label: "Ignore profile", note: "Experimental: not tested against a real install in this build." },
        ],
        _ => vec![],
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExeChoice {
    pub name: &'static str,
    pub exists: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchConfig {
    pub exe: String,
    pub args: Vec<String>,
    pub block_on_failed: bool,
    pub exes: Vec<ExeChoice>,
    pub options: Vec<LaunchOption>,
    pub saved: bool,
}

pub fn config(db: &Db, inst: &Installation) -> Result<LaunchConfig> {
    let dir = Path::new(&inst.path);
    let exes: Vec<ExeChoice> = exe_candidates(&inst.game_id).iter().map(|n| ExeChoice { name: n, exists: dir.join(n).is_file() }).collect();
    let saved = db.get_launch_settings(inst.id)?;
    let default_exe = exes.iter().find(|e| e.exists).map(|e| e.name.to_string()).unwrap_or_default();
    Ok(match saved {
        Some(s) => LaunchConfig { exe: s.exe, args: s.args, block_on_failed: s.block_on_failed, exes, options: options(&inst.game_id), saved: true },
        None => LaunchConfig { exe: default_exe, args: vec![], block_on_failed: false, exes, options: options(&inst.game_id), saved: false },
    })
}

/// Check an executable name and arguments. Returns the full executable path.
pub fn validate(game_id: &str, game_dir: &Path, exe: &str, args: &[String]) -> Result<PathBuf> {
    if !exe_candidates(game_id).contains(&exe) {
        return Err(Error::Blocked(format!("{exe} is not an executable ModForge will start for this game.")));
    }
    let allowed: Vec<&str> = options(game_id).iter().map(|o| o.arg).collect();
    for a in args {
        if !allowed.contains(&a.as_str()) {
            return Err(Error::Blocked(format!("The argument \"{a}\" is not supported for this game, so it will not be used.")));
        }
    }
    let dir = safety::canonical(game_dir)?;
    let path = dir.join(exe);
    let meta = std::fs::symlink_metadata(&path).map_err(|_| Error::NotFound(format!("{exe} was not found in the game folder.")))?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(Error::Blocked(format!("{exe} is not a regular file, so it will not be started.")));
    }
    Ok(path)
}

pub fn save(db: &Db, inst: &Installation, exe: &str, args: &[String], block_on_failed: bool) -> Result<()> {
    validate(&inst.game_id, Path::new(&inst.path), exe, args)?;
    let mut a: Vec<String> = Vec::new();
    for x in args {
        if !a.contains(x) {
            a.push(x.clone());
        }
    }
    db.set_launch_settings(inst.id, exe, &a, block_on_failed)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchResult {
    pub pid: u32,
    pub message: String,
}

/// Start the game. Success means the operating system created the process, nothing more.
pub fn launch(db: &Db, inst: &Installation) -> Result<LaunchResult> {
    let cfg = config(db, inst)?;
    let exe_path = validate(&inst.game_id, Path::new(&inst.path), &cfg.exe, &cfg.args)?;
    let dir = exe_path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let log = |outcome: &str, pid: Option<i64>, detail: &str| {
        let _ = db.add_launch_log(&new_id(), inst.id, &inst.game_id, &cfg.exe, &cfg.args, outcome, pid, detail);
    };
    match std::process::Command::new(&exe_path).args(&cfg.args).current_dir(&dir).spawn() {
        Ok(child) => {
            let pid = child.id();
            log("started", Some(pid as i64), "The operating system started the process.");
            tracing::info!(game = %inst.game_id, exe = %cfg.exe, pid, "game process started");
            Ok(LaunchResult { pid, message: format!("The operating system started {} (process {pid}). ModForge does not track the game after this.", cfg.exe) })
        }
        Err(e) => {
            log("failed", None, &e.to_string());
            Err(Error::Other(format!("{} could not be started: {e}", cfg.exe)))
        }
    }
}

#[cfg(test)]
mod proc_tests {
    use super::*;
    #[test]
    fn tasklist_matching() {
        let out = "\"System\",\"4\",\"Services\",\"0\",\"1,000 K\"\r\n\"gta5.exe\",\"123\",\"Console\",\"1\",\"2,000,000 K\"\r\n\"notepad.exe\",\"9\",\"Console\",\"1\",\"5 K\"\r\n";
        assert_eq!(match_tasklist(out, exe_candidates("gta5-legacy")), vec!["gta5.exe".to_string()]);
        assert!(match_tasklist(out, exe_candidates("rdr2")).is_empty());
        assert!(match_tasklist("", &["GTA5.exe"]).is_empty());
    }
}
