//! The protocol between ModForge (standard permissions) and its narrowly scoped elevated helper.
//!
//! ModForge always runs with standard Windows permissions. When an approved operation needs to write to a protected folder
//! (a game under Program Files, say) it starts *the same program* once, through the normal Windows permission prompt (UAC),
//! in helper mode. The helper performs exactly one operation from the closed list in [`Op`], writes a reply, and exits.
//!
//! Design rules, enforced here and tested:
//! * A request names an operation and database ids only. It never carries a path, a file or a command line, so a tampered
//!   request file cannot make the helper write somewhere new: every folder is looked up again from ModForge's own records.
//! * A request is single use, expires after a few minutes and must carry the nonce passed on the helper's command line.
//! * The helper refuses to run for a different Windows account than the one that asked.
//! * Declining the prompt cancels the operation; nothing is changed. UAC and Windows security settings are never touched.

use crate::Error;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const PROTOCOL: u32 = 1;
/// The command-line switch that puts the program into helper mode.
pub const HELPER_FLAG: &str = "--mf-elevated-helper";
/// A request older than this is refused.
pub const MAX_AGE_SECS: u64 = 300;
/// Windows' "the user cancelled" code from ShellExecute (ERROR_CANCELLED).
pub const ERROR_CANCELLED: u32 = 1223;

/// The closed list of things the helper will do. Each is something the person has already approved in the normal (unelevated) window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Op {
    /// Runtime Centre: install or update the ModForge Loader and runtime. `typed` is the confirmation word for a migration (empty otherwise).
    RuntimeAuto { typed: String },
    /// Runtime Centre: repair or uninstall the runtime file. `action` is "install" | "update" | "repair" | "uninstall".
    RuntimeAction { action: String },
    /// Runtime Centre: put back the loader ModForge replaced.
    LoaderRestore,
    /// Mods Centre: install a library mod into an installation.
    ModInstall { mod_id: String, installation_id: i64 },
    /// Mods Centre: remove an installed mod.
    ModUninstall { mod_id: String },
    /// Mods Centre: swap a mod for another version. `kind` is "update" | "restore_previous".
    ModUpdate { installation_id: i64, from_id: String, to_id: String, kind: String },
    /// Mods Centre: apply a mod profile.
    ProfileApply { installation_id: i64, profile_id: String },
    /// Repair Centre: repair one mod.
    RepairExecute { mod_id: String },
    /// Repair Centre: roll back interrupted operations on an installation.
    RepairRecover { installation_id: i64 },
}

impl Op {
    pub fn describe(&self) -> &'static str {
        match self {
            Op::RuntimeAuto { .. } => "install or update the ModForge Loader and runtime",
            Op::RuntimeAction { .. } => "change the ModForge runtime",
            Op::LoaderRestore => "restore the previous loader",
            Op::ModInstall { .. } => "install a mod",
            Op::ModUninstall { .. } => "remove a mod",
            Op::ModUpdate { .. } => "update a mod",
            Op::ProfileApply { .. } => "switch mod profile",
            Op::RepairExecute { .. } => "repair a mod",
            Op::RepairRecover { .. } => "recover interrupted operations",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Request {
    pub v: u32,
    pub nonce: String,
    pub created_at: u64,
    /// The data folder the asking copy uses. The helper must arrive at the same folder by itself or it refuses.
    pub data_dir: String,
    pub op: Op,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reply {
    pub nonce: String,
    /// The operation's own result, serialised exactly as the standard path would return it.
    pub ok: Option<serde_json::Value>,
    pub error: Option<ErrorInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorInfo { pub kind: String, pub message: String }

impl ErrorInfo {
    pub fn from_error(e: &Error) -> Self { ErrorInfo { kind: e.kind().into(), message: match e { Error::Io { context, source } => format!("{context}: {source}"), other => other.to_string() } } }
    /// Rebuilds an error of the same kind, so the window shows the same wording as it would without elevation.
    pub fn into_error(self) -> Error {
        match self.kind.as_str() {
            "invalid" => Error::Invalid(self.message), "blocked" => Error::Blocked(self.message), "not_found" => Error::NotFound(self.message),
            "verification" => Error::Verification(self.message.trim_start_matches("Verification failed: ").to_string()), "database" => Error::Db(self.message),
            _ => Error::Other(self.message),
        }
    }
}

pub fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

/// 128 random-ish bits as hex. Not a secret (it is on the command line); it only ties a reply to its request and stops stale files being reused.
pub fn new_nonce() -> String {
    let mut seed = format!("{:?}-{}-{}", std::time::SystemTime::now(), std::process::id(), std::thread::current().name().unwrap_or(""));
    let addr = &seed as *const String as usize;
    seed.push_str(&addr.to_string());
    blake3::hash(seed.as_bytes()).to_hex()[..32].to_string()
}

pub fn valid_nonce(n: &str) -> bool { n.len() == 32 && n.bytes().all(|b| b.is_ascii_hexdigit()) }

pub fn dir(data_dir: &Path) -> PathBuf { data_dir.join("elevated") }
pub fn request_path(data_dir: &Path, nonce: &str) -> PathBuf { dir(data_dir).join(format!("req-{nonce}.json")) }
pub fn reply_path(data_dir: &Path, nonce: &str) -> PathBuf { dir(data_dir).join(format!("reply-{nonce}.json")) }

pub fn new_request(data_dir: &Path, op: Op) -> Request { Request { v: PROTOCOL, nonce: new_nonce(), created_at: now(), data_dir: data_dir.display().to_string(), op } }

pub fn write_request(data_dir: &Path, req: &Request) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir(data_dir))?;
    let p = request_path(data_dir, &req.nonce);
    std::fs::write(&p, serde_json::to_vec(req).map_err(std::io::Error::other)?)?;
    Ok(p)
}

/// The helper's side: load and check a request. `nonce` is the one given on the command line; `own_data_dir` is the folder the helper derived itself.
pub fn load_request(own_data_dir: &Path, nonce: &str, now_secs: u64) -> Result<Request, String> {
    if !valid_nonce(nonce) { return Err("The request id is not valid.".into()); }
    let p = request_path(own_data_dir, nonce);
    let bytes = std::fs::read(&p).map_err(|_| "The request file is missing. Nothing was changed.".to_string())?;
    // single use: remove it before doing anything, so it cannot be replayed
    let _ = std::fs::remove_file(&p);
    let req: Request = serde_json::from_slice(&bytes).map_err(|_| "The request file is not valid. Nothing was changed.".to_string())?;
    if req.v != PROTOCOL { return Err("The request is from a different version of ModForge. Nothing was changed.".into()); }
    if req.nonce != nonce { return Err("The request does not match its id. Nothing was changed.".into()); }
    if now_secs.saturating_sub(req.created_at) > MAX_AGE_SECS || req.created_at > now_secs + 60 { return Err("The request has expired. Nothing was changed.".into()); }
    if !same_dir(Path::new(&req.data_dir), own_data_dir) {
        return Err("Windows ran the helper as a different account, whose ModForge data is somewhere else. Nothing was changed. Approve the permission prompt with the same account you use for ModForge.".into());
    }
    Ok(req)
}

fn same_dir(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()).display().to_string().to_ascii_lowercase().replace('/', "\\").trim_end_matches('\\').to_string();
    norm(a) == norm(b)
}

pub fn write_reply(data_dir: &Path, reply: &Reply) -> std::io::Result<()> {
    std::fs::create_dir_all(dir(data_dir))?;
    std::fs::write(reply_path(data_dir, &reply.nonce), serde_json::to_vec(reply).map_err(std::io::Error::other)?)
}

/// The asking side: read the reply, then remove both files.
pub fn take_reply(data_dir: &Path, nonce: &str) -> Option<Reply> {
    let r = std::fs::read(reply_path(data_dir, nonce)).ok().and_then(|b| serde_json::from_slice::<Reply>(&b).ok()).filter(|r| r.nonce == nonce);
    cleanup(data_dir, nonce);
    r
}
pub fn cleanup(data_dir: &Path, nonce: &str) { let _ = std::fs::remove_file(request_path(data_dir, nonce)); let _ = std::fs::remove_file(reply_path(data_dir, nonce)); }

/// Remove request and reply files left by an interrupted helper run.
pub fn sweep(data_dir: &Path, now_secs: u64) -> usize {
    let mut n = 0;
    if let Ok(rd) = std::fs::read_dir(dir(data_dir)) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !(name.starts_with("req-") || name.starts_with("reply-")) { continue; }
            let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| now_secs.saturating_sub(d.as_secs()) > MAX_AGE_SECS * 2).unwrap_or(true);
            if old && std::fs::remove_file(e.path()).is_ok() { n += 1; }
        }
    }
    n
}

/// Whether an operation failed only because Windows denied permission, which is the one case where asking for elevation can help.
pub fn is_permission_denied(e: &Error) -> bool {
    let io_denied = |s: &std::io::Error| s.raw_os_error() == Some(5) || (s.raw_os_error().is_none() && s.kind() == std::io::ErrorKind::PermissionDenied);
    match e {
        Error::Io { source, .. } => io_denied(source),
        Error::Other(m) | Error::Blocked(m) => m.contains("(os error 5)") || m.contains("error 5)") || m.to_ascii_lowercase().contains("access is denied"),
        _ => false,
    }
}

/// What the person sees when they decline the prompt.
pub const DECLINED: &str = "Windows asked for permission and it was not given, so nothing was changed. You can try again whenever you like.";

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> tempfile::TempDir { tempfile::tempdir().unwrap() }

    #[test]
    fn a_request_round_trips_once_and_is_then_gone() {
        let d = data();
        let req = new_request(d.path(), Op::ModUninstall { mod_id: "m1".into() });
        write_request(d.path(), &req).unwrap();
        let got = load_request(d.path(), &req.nonce, now()).unwrap();
        assert_eq!(got.op, Op::ModUninstall { mod_id: "m1".into() });
        assert!(load_request(d.path(), &req.nonce, now()).is_err(), "single use: the file is removed when read");
    }

    #[test]
    fn requests_never_carry_paths_or_commands() {
        // The wire form of every operation contains only its tag, ids and fixed words.
        let ops = vec![Op::RuntimeAuto { typed: "REPLACE".into() }, Op::RuntimeAction { action: "repair".into() }, Op::LoaderRestore, Op::ModInstall { mod_id: "a".into(), installation_id: 1 }, Op::ModUninstall { mod_id: "a".into() },
            Op::ModUpdate { installation_id: 1, from_id: "a".into(), to_id: "b".into(), kind: "update".into() }, Op::ProfileApply { installation_id: 1, profile_id: "p".into() }, Op::RepairExecute { mod_id: "a".into() }, Op::RepairRecover { installation_id: 1 }];
        for o in ops {
            let j = serde_json::to_string(&o).unwrap();
            assert!(!j.contains('\\') && !j.contains(":/") && !j.to_ascii_lowercase().contains(".exe"), "{j}");
            let back: Op = serde_json::from_str(&j).unwrap();
            assert_eq!(back, o);
        }
    }

    #[test]
    fn unknown_operations_are_refused() {
        let j = r#"{"op":"runCommand","cmd":"cmd.exe /c del C:\\x"}"#;
        assert!(serde_json::from_str::<Op>(j).is_err());
        let j = r#"{"op":"writeFile","path":"C:\\Windows\\x"}"#;
        assert!(serde_json::from_str::<Op>(j).is_err());
    }

    #[test]
    fn stale_future_mismatched_and_foreign_account_requests_are_refused() {
        let d = data();
        let mk = |f: &dyn Fn(&mut Request)| { let mut r = new_request(d.path(), Op::LoaderRestore); f(&mut r); write_request(d.path(), &r).unwrap(); r };
        let r = mk(&|r| r.created_at = now() - MAX_AGE_SECS - 5);
        assert!(load_request(d.path(), &r.nonce, now()).unwrap_err().contains("expired"));
        let r = mk(&|r| r.created_at = now() + 3600);
        assert!(load_request(d.path(), &r.nonce, now()).unwrap_err().contains("expired"));
        let r = mk(&|r| r.v = 99);
        assert!(load_request(d.path(), &r.nonce, now()).unwrap_err().contains("different version"));
        let r = mk(&|r| r.data_dir = "C:\\Users\\someone-else\\AppData\\Roaming\\ModForge".into());
        assert!(load_request(d.path(), &r.nonce, now()).unwrap_err().contains("different account"));
        // a request filed under another id
        let r = new_request(d.path(), Op::LoaderRestore);
        let other = new_nonce();
        std::fs::create_dir_all(dir(d.path())).unwrap();
        std::fs::write(request_path(d.path(), &other), serde_json::to_vec(&r).unwrap()).unwrap();
        assert!(load_request(d.path(), &other, now()).unwrap_err().contains("does not match"));
        // a nonce that tries to climb out of the folder
        assert!(load_request(d.path(), "..\\..\\evil", now()).is_err());
        assert!(!valid_nonce("../x") && !valid_nonce("short") && valid_nonce(&new_nonce()));
    }

    #[test]
    fn replies_carry_results_and_errors_with_their_kind() {
        let d = data();
        let n = new_nonce();
        write_reply(d.path(), &Reply { nonce: n.clone(), ok: Some(serde_json::json!({"message":"done"})), error: None }).unwrap();
        assert_eq!(take_reply(d.path(), &n).unwrap().ok.unwrap()["message"], "done");
        assert!(take_reply(d.path(), &n).is_none(), "taken once");
        let e = ErrorInfo::from_error(&Error::Blocked("Close GTA V first.".into())).into_error();
        assert!(matches!(e, Error::Blocked(ref m) if m == "Close GTA V first."));
        let e = ErrorInfo::from_error(&Error::Verification("copy differs".into())).into_error();
        assert_eq!(e.to_string(), "Verification failed: copy differs");
        // a reply with the wrong nonce is ignored
        write_reply(d.path(), &Reply { nonce: "x".repeat(32), ok: None, error: None }).unwrap();
        std::fs::rename(reply_path(d.path(), &"x".repeat(32)), reply_path(d.path(), &n)).unwrap();
        assert!(take_reply(d.path(), &n).is_none());
    }

    #[test]
    fn only_permission_denials_ask_for_elevation() {
        let denied = std::io::Error::from_raw_os_error(5);
        assert!(is_permission_denied(&Error::Io { context: "x".into(), source: denied }));
        assert!(is_permission_denied(&Error::Io { context: "x".into(), source: std::io::Error::from(std::io::ErrorKind::PermissionDenied) }));
        assert!(is_permission_denied(&Error::Other("Could not copy: Access is denied. (os error 5)".into())));
        assert!(!is_permission_denied(&Error::Io { context: "x".into(), source: std::io::Error::from_raw_os_error(32) }));
        assert!(!is_permission_denied(&Error::Blocked("Close GTA V first.".into())));
        assert!(!is_permission_denied(&Error::Verification("x".into())));
    }

    #[test]
    fn sweep_removes_only_old_helper_files() {
        let d = data();
        std::fs::create_dir_all(dir(d.path())).unwrap();
        std::fs::write(dir(d.path()).join("req-aaaa.json"), b"{}").unwrap();
        std::fs::write(dir(d.path()).join("keep.txt"), b"x").unwrap();
        assert_eq!(sweep(d.path(), now()), 0, "fresh files are left for their run");
        assert_eq!(sweep(d.path(), now() + MAX_AGE_SECS * 3), 1);
        assert!(dir(d.path()).join("keep.txt").exists());
    }
}
