use crate::{allowed_url, lookup, sniff, Cache, Fetcher, GameArt, Kind, MAX_IMAGE_BYTES};
use serde::{Deserialize, Serialize};

const SGDB: &str = "https://www.steamgriddb.com/api/v2";
const STEAM_CDN: &str = "https://cdn.cloudflare.steamstatic.com/steam/apps";

#[derive(Clone, Copy)]
pub struct Options {
    pub force: bool,
    /// Attempts per request for network errors and 5xx answers.
    pub attempts: u32,
    pub backoff_ms: u64,
}

impl Default for Options {
    fn default() -> Self {
        Options { force: false, attempts: 3, backoff_ms: 400 }
    }
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Cached,
    Fetched(&'static str),
    Unavailable,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Alt {
    pub url: String,
    pub thumb: String,
    pub width: u32,
    pub height: u32,
    pub style: String,
}

enum Fail {
    RateLimited(Option<u64>),
    NotFound,
    Other,
}

fn get(f: &dyn Fetcher, url: &str, bearer: Option<&str>, o: &Options) -> Result<Vec<u8>, Fail> {
    if !allowed_url(url) {
        return Err(Fail::Other);
    }
    for attempt in 0..o.attempts.max(1) {
        match f.get(url, bearer) {
            Ok(r) if r.status == 200 => return Ok(r.body),
            Ok(r) if r.status == 429 => return Err(Fail::RateLimited(r.retry_after)),
            Ok(r) if r.status == 404 => return Err(Fail::NotFound),
            Ok(r) if r.status < 500 => return Err(Fail::Other),
            _ => {}
        }
        if attempt + 1 < o.attempts.max(1) && o.backoff_ms > 0 {
            std::thread::sleep(std::time::Duration::from_millis(o.backoff_ms * (attempt as u64 + 1)));
        }
    }
    Err(Fail::Other)
}

fn steam_url(app: u32, kind: Kind) -> Option<String> {
    let file = match kind {
        Kind::Cover => "library_600x900.jpg",
        Kind::Banner => "header.jpg",
        Kind::Hero => "library_hero.jpg",
        Kind::Logo => "logo.png",
        Kind::Icon => return None, // Steam icons need a per-app hash that is not public in this API.
    };
    Some(format!("{STEAM_CDN}/{app}/{file}"))
}

fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[derive(Deserialize)]
struct Wrap<T> {
    data: Option<Vec<T>>,
}
#[derive(Deserialize)]
struct Found {
    id: u64,
}
#[derive(Deserialize)]
struct Item {
    url: String,
    #[serde(default)]
    thumb: String,
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
    #[serde(default)]
    style: String,
}

fn sgdb_list(f: &dyn Fetcher, key: &str, g: &GameArt, kind: Kind, o: &Options) -> Result<Vec<Item>, Fail> {
    let (res, q) = match kind {
        Kind::Cover => ("grids", "?dimensions=600x900&mimes=image/png,image/jpeg,image/webp"),
        Kind::Banner => ("grids", "?dimensions=460x215,920x430&mimes=image/png,image/jpeg,image/webp"),
        Kind::Hero => ("heroes", "?mimes=image/png,image/jpeg,image/webp"),
        Kind::Logo => ("logos", "?mimes=image/png,image/webp"),
        Kind::Icon => ("icons", "?mimes=image/png,image/webp"),
    };
    let path = match (g.steam_app, g.sgdb_by_name) {
        (Some(app), false) => format!("{SGDB}/{res}/steam/{app}{q}"),
        _ => {
            let body = get(f, &format!("{SGDB}/search/autocomplete/{}", encode(g.sgdb_name)), Some(key), o)?;
            let id = serde_json::from_slice::<Wrap<Found>>(&body).ok().and_then(|w| w.data).and_then(|d| d.first().map(|x| x.id)).ok_or(Fail::NotFound)?;
            format!("{SGDB}/{res}/game/{id}{q}")
        }
    };
    let body = get(f, &path, Some(key), o)?;
    let items = serde_json::from_slice::<Wrap<Item>>(&body).ok().and_then(|w| w.data).unwrap_or_default();
    Ok(items.into_iter().filter(|i| allowed_url(&i.url)).collect())
}

fn now_provider_block(cache: &Cache, provider: &str, f: Fail, now: u64) {
    if let Fail::RateLimited(r) = f {
        cache.set_blocked(provider, now + r.unwrap_or(300).clamp(30, 3600));
    }
}

/// Make sure `game_id` has every available kind of artwork cached. Never replaces artwork the user chose.
pub fn fetch_game(cache: &Cache, f: &dyn Fetcher, game_id: &str, key: Option<&str>, now: u64, o: Options) -> Vec<(Kind, Outcome)> {
    let Some(g) = lookup(game_id) else { return Vec::new() };
    let key = key.filter(|k| !k.is_empty());
    let mut out = Vec::new();
    for kind in Kind::ALL {
        if let Some((_, e)) = cache.get(game_id, kind.as_str()) {
            if e.chosen || !o.force {
                out.push((kind, Outcome::Cached));
                continue;
            }
        }
        let mut done = None;
        // SteamGridDB first when the user has a key.
        if let Some(k) = key {
            let mk = format!("{game_id}|{}|steamgriddb", kind.as_str());
            if !cache.blocked("steamgriddb", now) && (o.force || !cache.missed(&mk, now)) {
                match sgdb_list(f, k, g, kind, &o) {
                    Ok(items) => match items.first() {
                        Some(it) => match get(f, &it.url, None, &o) {
                            Ok(b) => done = store(cache, game_id, kind, &b, "steamgriddb", &it.url, now),
                            Err(e) => now_provider_block(cache, "steamgriddb", e, now),
                        },
                        None => cache.set_miss(&mk, now),
                    },
                    Err(Fail::NotFound) => cache.set_miss(&mk, now),
                    Err(e) => now_provider_block(cache, "steamgriddb", e, now),
                }
            }
        }
        if done.is_none() {
            if let Some(url) = g.steam_app.and_then(|a| steam_url(a, kind)) {
                let mk = format!("{game_id}|{}|steam", kind.as_str());
                if !cache.blocked("steam", now) && (o.force || !cache.missed(&mk, now)) {
                    match get(f, &url, None, &o) {
                        Ok(b) => done = store(cache, game_id, kind, &b, "steam", &url, now),
                        Err(Fail::NotFound) => cache.set_miss(&mk, now),
                        Err(e) => now_provider_block(cache, "steam", e, now),
                    }
                }
            }
        }
        out.push((kind, done.unwrap_or(Outcome::Unavailable)));
    }
    out
}

fn store(cache: &Cache, game: &str, kind: Kind, bytes: &[u8], provider: &'static str, url: &str, now: u64) -> Option<Outcome> {
    if bytes.len() > MAX_IMAGE_BYTES {
        return None;
    }
    let ext = sniff(bytes)?;
    cache.put(game, kind.as_str(), bytes, ext, provider, url, now, false).ok()?;
    Some(Outcome::Fetched(provider))
}

/// Other artwork the user can pick for one kind. Needs a SteamGridDB key.
pub fn alternatives(f: &dyn Fetcher, key: &str, game_id: &str, kind: Kind) -> Result<Vec<Alt>, String> {
    let g = lookup(game_id).ok_or("That game is not supported.")?;
    let items = sgdb_list(f, key, g, kind, &Options::default()).map_err(|e| match e {
        Fail::RateLimited(_) => "SteamGridDB is limiting requests. Try again shortly.".to_string(),
        Fail::NotFound => "No alternative artwork was found for this game.".to_string(),
        Fail::Other => "Could not reach SteamGridDB. Check the API key and your connection.".to_string(),
    })?;
    Ok(items.into_iter().take(12).map(|i| Alt { thumb: if allowed_url(&i.thumb) { i.thumb } else { i.url.clone() }, url: i.url, width: i.width, height: i.height, style: i.style }).collect())
}

/// Download one alternative and keep it as the user's choice for that kind.
pub fn choose(cache: &Cache, f: &dyn Fetcher, game_id: &str, kind: Kind, url: &str, now: u64) -> Result<(), String> {
    lookup(game_id).ok_or("That game is not supported.")?;
    if !allowed_url(url) {
        return Err("That address is not an allowed artwork source.".into());
    }
    let b = get(f, url, None, &Options::default()).map_err(|_| "The image could not be downloaded.".to_string())?;
    if b.len() > MAX_IMAGE_BYTES {
        return Err("That image is too large.".into());
    }
    let ext = sniff(&b).ok_or("That is not a PNG, JPEG or WebP image.")?;
    cache.put(game_id, kind.as_str(), &b, ext, "steamgriddb", url, now, true).map_err(|e| e.to_string())?;
    Ok(())
}
