//! The shared artwork service. Every page gets its images from here; nothing else fetches artwork.
//! Images are downloaded on this PC (never bundled), cached once by content, and handed to the UI
//! as data URLs so the web view needs no network access of its own.

use crate::state::AppState;
use crate::studio::blocking;
use base64::Engine;
use mf_artwork::{Cache, Fetcher, Kind, Options, Response};
use mf_core::Error;
use mf_games::adapters;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use tauri::{AppHandle, Emitter, State};

type CmdResult<T> = Result<T, Error>;

const KEY_SETTING: &str = "steamgriddb_api_key";
static CACHE: OnceLock<Arc<Cache>> = OnceLock::new();
static BUSY: AtomicBool = AtomicBool::new(false);

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn cache(st: &AppState) -> CmdResult<Arc<Cache>> {
    if let Some(c) = CACHE.get() {
        return Ok(c.clone());
    }
    let c = Cache::open(&st.0.paths.data_dir.join("artwork")).map_err(|e| Error::Other(format!("Could not open the artwork cache: {e}")))?;
    Ok(CACHE.get_or_init(|| Arc::new(c)).clone())
}

fn key(st: &AppState) -> Option<String> {
    st.0.db.get_setting(KEY_SETTING).ok().flatten().filter(|k| !k.trim().is_empty())
}

struct Http(reqwest::Client);

impl Http {
    fn new() -> Option<Http> {
        // Every redirect hop must stay on an allowed artwork host.
        let policy = reqwest::redirect::Policy::custom(|a| {
            if a.previous().len() > 3 || !mf_artwork::allowed_url(a.url().as_str()) {
                a.stop()
            } else {
                a.follow()
            }
        });
        reqwest::Client::builder().timeout(std::time::Duration::from_secs(12)).connect_timeout(std::time::Duration::from_secs(6)).redirect(policy)
            .user_agent(concat!("ModForge/", env!("CARGO_PKG_VERSION"))).build().ok().map(Http)
    }
}

impl Fetcher for Http {
    fn get(&self, url: &str, bearer: Option<&str>) -> Result<Response, String> {
        let mut req = self.0.get(url);
        if let Some(b) = bearer {
            req = req.bearer_auth(b);
        }
        // Called only from worker threads, never from inside the async runtime.
        tauri::async_runtime::block_on(async {
            let r = req.send().await.map_err(|e| e.to_string())?;
            let status = r.status().as_u16();
            let retry_after = r.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok());
            let body = if status == 200 { r.bytes().await.map_err(|e| e.to_string())?.to_vec() } else { Vec::new() };
            Ok(Response { status, body, retry_after })
        })
    }
}

/// Fetch missing artwork for every game that has a recorded folder. Runs in the background and
/// never twice at once; the UI is told whenever new images land.
pub fn kick(app: &AppHandle, st: AppState) {
    refresh_in_background(app.clone(), st, None, false);
}

fn refresh_in_background(app: AppHandle, st: AppState, only: Option<String>, force: bool) {
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        let run = || -> CmdResult<()> {
            let cache = cache(&st)?;
            let Some(http) = Http::new() else { return Ok(()) };
            let key = key(&st);
            let mut ids: Vec<String> = match only {
                Some(g) => vec![g],
                None => st.0.db.list_installations()?.into_iter().map(|i| i.game_id).collect(),
            };
            ids.sort();
            ids.dedup();
            for id in ids {
                mf_artwork::fetch_game(&cache, &http, &id, key.as_deref(), now(), Options { force, ..Options::default() });
                let _ = app.emit("artwork-updated", &id);
            }
            Ok(())
        };
        if let Err(e) = run() {
            tracing::warn!("artwork refresh failed: {e}");
        }
        BUSY.store(false, Ordering::SeqCst);
        let _ = app.emit("artwork-updated", "");
    });
}

fn data_url(bytes: Vec<u8>) -> Option<String> {
    let mime = match mf_artwork::sniff(&bytes)? {
        "png" => "image/png",
        "jpg" => "image/jpeg",
        _ => "image/webp",
    };
    Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

/// Read a user-chosen banner image. Only png/jpeg/webp content is accepted (checked by content, not name),
/// at most 40 MB, so 4K artwork works. Returns a data URL for the page to display.
#[tauri::command]
pub async fn banner_load(path: String) -> CmdResult<String> {
    const MAX: u64 = 40 * 1024 * 1024;
    blocking(move || {
        let p = Path::new(&path);
        let meta = std::fs::metadata(p).map_err(|_| Error::Other("That image could not be opened.".into()))?;
        if !meta.is_file() || meta.len() > MAX {
            return Err(Error::Other("Choose an image file under 40 MB.".into()));
        }
        let bytes = std::fs::read(p).map_err(|_| Error::Other("That image could not be read.".into()))?;
        data_url(bytes).ok_or_else(|| Error::Other("That file is not a PNG, JPEG or WebP image.".into()))
    })
    .await
}

fn local_steam_names(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Cover => &["library_600x900.jpg"],
        Kind::Banner => &["header.jpg", "library_header.jpg"],
        Kind::Hero => &["library_hero.jpg"],
        Kind::Logo => &["logo.png"],
        Kind::Icon => &[],
    }
}

fn custom_cover(dir: &Path, game: &str) -> Option<String> {
    for ext in ["png", "jpg", "webp"] {
        if let Ok(b) = std::fs::read(dir.join(format!("{game}.{ext}"))) {
            return data_url(b);
        }
    }
    None
}

/// Everything available right now: `{ gameId: { kind: dataUrl } }`. Order of preference for each
/// image: the user's own picture, cached provider artwork, artwork Steam already stores on this PC.
/// Kinds with nothing are simply absent and the UI shows the ModForge fallback.
#[tauri::command]
pub async fn artwork_all(state: State<'_, AppState>) -> CmdResult<HashMap<String, HashMap<String, String>>> {
    let st = state.inner().clone();
    blocking(move || {
        let cache = cache(&st)?;
        let covers: PathBuf = crate::manage::covers_dir(&st);
        let installs = st.0.db.list_installations().unwrap_or_default();
        let mut out = HashMap::new();
        for a in adapters() {
            let id = a.info().id;
            let custom = custom_cover(&covers, id);
            let mut m = HashMap::new();
            for kind in Kind::ALL {
                let k = kind.as_str();
                let mut found = None;
                // A user's own picture stands in for the landscape and portrait slots, not logos or icons.
                if matches!(kind, Kind::Cover | Kind::Banner | Kind::Hero) {
                    found = custom.clone();
                }
                if found.is_none() {
                    found = cache.get(id, k).and_then(|(p, _)| std::fs::read(p).ok()).and_then(data_url);
                }
                if found.is_none() {
                    if let Some(app) = mf_artwork::lookup(id).and_then(|g| g.steam_app) {
                        let mut roots = Vec::new();
                        for i in installs.iter().filter(|i| i.game_id == id) {
                            roots.extend(mf_manage::art::steam_roots(Path::new(&i.path), &[]));
                        }
                        if roots.is_empty() {
                            roots = mf_manage::art::steam_roots(Path::new(""), &[]);
                        }
                        found = mf_manage::art::steam_art_named(&roots, app, local_steam_names(kind)).and_then(|p| std::fs::read(p).ok()).and_then(data_url);
                    }
                }
                if let Some(f) = found {
                    m.insert(k.to_string(), f);
                }
            }
            out.insert(id.to_string(), m);
        }
        Ok(out)
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtStatus {
    has_key: bool,
    cache_bytes: u64,
    entries: usize,
    busy: bool,
}

#[tauri::command]
pub fn artwork_status(state: State<'_, AppState>) -> CmdResult<ArtStatus> {
    let c = cache(&state)?;
    Ok(ArtStatus { has_key: key(&state).is_some(), cache_bytes: c.size_bytes(), entries: c.entry_count(), busy: BUSY.load(Ordering::SeqCst) })
}

/// Re-check artwork for one game, or all recorded games. `force` also replaces automatic images with
/// current ones; artwork the user picked is never replaced.
#[tauri::command]
pub fn artwork_refresh(app: AppHandle, state: State<'_, AppState>, game_id: Option<String>, force: bool) -> CmdResult<()> {
    refresh_in_background(app, state.inner().clone(), game_id, force);
    Ok(())
}

#[derive(Serialize)]
pub struct AltOut {
    url: String,
    thumb: String,
    width: u32,
    height: u32,
    style: String,
}

#[tauri::command]
pub async fn artwork_alternatives(state: State<'_, AppState>, game_id: String, kind: String) -> CmdResult<Vec<AltOut>> {
    let st = state.inner().clone();
    let kind = Kind::parse(&kind).ok_or_else(|| Error::Other("Unknown artwork type.".into()))?;
    blocking(move || {
        let k = key(&st).ok_or_else(|| Error::Other("Alternative artwork comes from SteamGridDB. Add a free SteamGridDB API key in Settings first.".into()))?;
        let http = Http::new().ok_or_else(|| Error::Other("Could not start the network client.".into()))?;
        let alts = mf_artwork::alternatives(&http, &k, &game_id, kind).map_err(Error::Other)?;
        Ok(alts.into_iter().map(|a| AltOut { url: a.url, thumb: a.thumb, width: a.width, height: a.height, style: a.style }).collect())
    })
    .await
}

#[tauri::command]
pub async fn artwork_choose(app: AppHandle, state: State<'_, AppState>, game_id: String, kind: String, url: String) -> CmdResult<()> {
    let st = state.inner().clone();
    let kind = Kind::parse(&kind).ok_or_else(|| Error::Other("Unknown artwork type.".into()))?;
    blocking(move || {
        let http = Http::new().ok_or_else(|| Error::Other("Could not start the network client.".into()))?;
        mf_artwork::choose(&*cache(&st)?, &http, &game_id, kind, &url, now()).map_err(Error::Other)
    })
    .await?;
    let _ = app.emit("artwork-updated", "");
    Ok(())
}

/// Back to automatic artwork for a game: drops the user's own picture and any chosen alternatives,
/// then fetches the defaults again.
#[tauri::command]
pub async fn artwork_restore(app: AppHandle, state: State<'_, AppState>, game_id: String) -> CmdResult<()> {
    let st = state.inner().clone();
    let id = game_id.clone();
    blocking(move || {
        crate::manage::remove_covers(&crate::manage::covers_dir(&st), &id);
        cache(&st)?.reset_game(&id);
        Ok(())
    })
    .await?;
    let _ = app.emit("artwork-updated", "");
    refresh_in_background(app, state.inner().clone(), Some(game_id), true);
    Ok(())
}

#[tauri::command]
pub async fn artwork_clear_cache(app: AppHandle, state: State<'_, AppState>) -> CmdResult<()> {
    let st = state.inner().clone();
    blocking(move || {
        cache(&st)?.clear_all();
        Ok(())
    })
    .await?;
    let _ = app.emit("artwork-updated", "");
    Ok(())
}

/// Save (or, when empty, remove) the user's own SteamGridDB key. It is kept only in this PC's local
/// ModForge database, never sent anywhere but SteamGridDB, and never returned to the interface.
#[tauri::command]
pub fn artwork_set_key(state: State<'_, AppState>, key: String) -> CmdResult<()> {
    let k = key.trim();
    if k.len() > 200 || !k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(Error::Other("That does not look like a SteamGridDB API key.".into()));
    }
    state.0.db.set_setting(KEY_SETTING, k)?;
    Ok(())
}
