//! ModForge's own updates: channel feeds, manifest validation, signed download, database snapshot, install, and an
//! honest record of the outcome. The interface can only start these steps; it never supplies an address or a key.
//!
//! Order of protection: official feed address -> `mf_update::validate` (version, channel, signed, official download
//! address) -> signature check against the public key in tauri.conf.json -> database snapshot -> installer.
//! An update is only recorded as installed when the next start is running that version.

use crate::state::AppState;
use mf_core::{time, Error, APP_VERSION};
use mf_db::AppUpdate;
use mf_update::{Channel, Origin, Release};
use serde::Serialize;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

type CmdResult<T> = Result<T, Error>;
const MODULE: &str = "updates";

/// The update found by the last check. Installing uses exactly this, never something the interface sends.
#[derive(Default)]
pub struct Pending(Mutex<Option<(Update, Channel)>>);

#[cfg(windows)]
const TARGETS: &[&str] = &["windows-x86_64-nsis", "windows-x86_64"];
#[cfg(not(windows))]
const TARGETS: &[&str] = &["linux-x86_64"];

/// Rehearsal builds read their feed from this PC so a complete signed update can be tested without publishing anything.
/// Compiled in only with the `rehearsal` feature. The throwaway public key comes from that build's own configuration.
#[cfg(feature = "rehearsal")]
fn feeds(ch: Channel) -> (Vec<String>, Origin) {
    let at = |c: &str| format!("http://127.0.0.1:47820/modforge-rehearsal/{c}/latest.json");
    (match ch { Channel::Stable => vec![at("stable")], Channel::Development => vec![at("development"), at("stable")] }, Origin::Local)
}
#[cfg(not(feature = "rehearsal"))]
fn feeds(ch: Channel) -> (Vec<String>, Origin) { (ch.feeds(), Origin::GitHub) }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    version: &'static str,
    channel: &'static str,
    /// Updates install through the Windows installer; other systems are for development only.
    supported: bool,
    /// True only in update rehearsal builds, which the interface labels.
    rehearsal: bool,
    last_check: Option<String>,
    history: Vec<AppUpdate>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckResult {
    /// "available", "current" or "unpublished".
    state: &'static str,
    release: Option<Release>,
    checked_at: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Progress { phase: &'static str, done: u64, total: Option<u64> }

pub fn channel(st: &AppState) -> Channel {
    Channel::resolve(st.0.db.get_setting("update_channel").ok().flatten().as_deref(), APP_VERSION)
}

#[tauri::command]
pub fn update_status(state: State<'_, AppState>) -> CmdResult<Status> {
    Ok(Status {
        version: APP_VERSION,
        channel: channel(&state).as_str(),
        supported: cfg!(windows) || cfg!(feature = "rehearsal"),
        rehearsal: cfg!(feature = "rehearsal"),
        last_check: state.0.db.get_module_config(MODULE, "last_check")?,
        history: state.0.db.updates_history(10)?,
    })
}

/// Turn a plugin error into something a person can act on.
fn explain(e: &tauri_plugin_updater::Error) -> String {
    use tauri_plugin_updater::Error as E;
    match e {
        E::Reqwest(r) if r.is_timeout() => "The update server took too long to answer. Try again later.".into(),
        E::Reqwest(_) => "ModForge could not reach the update server. Check your internet connection and try again.".into(),
        E::Minisign(_) | E::SignatureUtf8(_) | E::Base64(_) => "The downloaded update is not signed by Frontline Systems, or was changed on the way. It was discarded and nothing was installed.".into(),
        E::SignedVersionMismatch { .. } | E::MissingSignedVersion => "The update's signature does not match the version it claims to be. It was discarded and nothing was installed.".into(),
        E::Network(m) => format!("The download failed ({m}). Nothing was installed."),
        E::Serialization(_) | E::Semver(_) => "The release information could not be read. Nothing was installed.".into(),
        other => format!("The update did not complete: {other}"),
    }
}

#[tauri::command]
pub async fn update_check(app: AppHandle, state: State<'_, AppState>, pending: State<'_, Pending>) -> CmdResult<CheckResult> {
    let ch = channel(&state);
    let (feeds, origin) = feeds(ch);
    let (mut best, mut reached, mut problem): (Option<(Update, Release)>, bool, Option<String>) = (None, false, None);
    for feed in feeds {
        let url = tauri::Url::parse(&feed).map_err(|e| Error::Other(e.to_string()))?;
        let b = app.updater_builder().timeout(std::time::Duration::from_secs(20)).endpoints(vec![url]).map_err(|e| Error::Other(explain(&e)))?;
        match b.build().map_err(|e| Error::Other(explain(&e)))?.check().await {
            Ok(None) => reached = true,
            Ok(Some(u)) => match mf_update::validate(&u.raw_json, ch, TARGETS, origin) {
                Ok(r) => {
                    reached = true;
                    if best.as_ref().is_none_or(|(_, b)| mf_update::is_newer(&r.version, &b.version)) { best = Some((u, r)); }
                }
                Err(why) => { tracing::warn!(feed = %feed, "{why}"); problem = Some(why.to_string()); }
            },
            // Nothing at that address: no release published on this channel yet.
            Err(tauri_plugin_updater::Error::ReleaseNotFound) => tracing::info!(feed = %feed, "no release published at this feed"),
            Err(e) => { tracing::warn!(feed = %feed, error = %e, "update check failed"); problem = Some(explain(&e)); }
        }
    }
    if let (None, false, Some(p)) = (&best, reached, problem) { return Err(Error::Other(p)); }
    let checked_at = time::now_iso();
    state.0.db.set_module_config(MODULE, "last_check", &checked_at)?;
    let result = match &best {
        Some((_, r)) => { state.0.activity("info", "updates", &format!("ModForge {} is available", r.version)); ("available", Some(r.clone())) }
        None if reached => ("current", None),
        None => ("unpublished", None),
    };
    if let Ok(mut p) = pending.0.lock() { *p = best.map(|(u, _)| (u, ch)); }
    Ok(CheckResult { state: result.0, release: result.1, checked_at })
}

#[tauri::command]
pub async fn update_install(app: AppHandle, state: State<'_, AppState>, pending: State<'_, Pending>) -> CmdResult<()> {
    let (update, ch) = pending.0.lock().map_err(|_| Error::Other("The update is busy".into()))?.take()
        .ok_or_else(|| Error::Invalid("Check for updates first.".into()))?;
    let db = &state.0.db;
    let id = db.update_begin(APP_VERSION, &update.version, ch.as_str())?;
    let fail = |m: String| -> Error {
        let _ = db.update_state(id, "failed", &m);
        state.0.activity("error", "updates", &format!("Update to {} failed. {m}", update.version));
        Error::Other(m)
    };
    let mut done = 0u64;
    let checking = app.clone();
    let mut last = std::time::Instant::now();
    let bytes = update.download(|n, total| {
        done += n as u64;
        if last.elapsed().as_millis() > 80 || Some(done) == total {
            last = std::time::Instant::now();
            let _ = app.emit("update-progress", Progress { phase: "downloading", done, total });
        }
    }, move || { let _ = checking.emit("update-progress", Progress { phase: "verifying", done: 0, total: None }); }).await.map_err(|e| fail(match e {
        tauri_plugin_updater::Error::Reqwest(_) => "The download was interrupted, so nothing was installed. Check your internet connection and try again.".into(),
        e => explain(&e),
    }))?;
    // The signature has been verified by now; `install` verifies it again before running anything.
    let _ = app.emit("update-progress", Progress { phase: "installing", done, total: Some(done) });
    let snap = db.snapshot(&format!("before-{}", update.version)).map_err(|e| fail(format!("Your settings and database could not be backed up first, so the update was not installed. {e}")))?;
    db.update_state(id, "installing", &snap.map(|p| format!("Database copied to {}", p.display())).unwrap_or_default())?;
    state.0.activity("info", "updates", &format!("Installing ModForge {}", update.version));
    // On Windows this starts the installer and closes ModForge; the installer opens the new version.
    update.install(bytes).map_err(|e| fail(explain(&e)))?;
    Ok(())
}

#[tauri::command]
pub fn update_restart(app: AppHandle) { app.restart(); }

/// Decide, at startup, how any update that was in progress turned out.
pub fn settle(app: &AppHandle) {
    let state = app.state::<AppState>();
    let inner = &state.0;
    for u in inner.db.updates_open().unwrap_or_default() {
        let (s, msg) = if u.state == "installing" && mf_update::settle(&u.to_version, APP_VERSION) {
            ("installed", format!("Updated from {} to {}.", u.from_version, u.to_version))
        } else if u.state == "installing" {
            ("failed", format!("The installer for {} did not finish. ModForge is still {APP_VERSION}, and your data was not changed.", u.to_version))
        } else {
            ("failed", format!("ModForge closed before {} had finished downloading. Nothing was installed.", u.to_version))
        };
        if inner.db.update_state(u.id, s, &msg).is_ok() { inner.activity(if s == "installed" { "info" } else { "warn" }, "updates", &msg); }
    }
}
