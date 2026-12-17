use super::*;
use std::collections::HashMap;
use std::sync::Mutex;

const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];
const JPG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 9, 9];

/// url -> sequence of responses; the last one repeats. Records every call.
struct Mock {
    routes: Mutex<HashMap<String, Vec<(u16, Vec<u8>, Option<u64>)>>>,
    calls: Mutex<Vec<(String, Option<String>)>>,
}
impl Mock {
    fn new() -> Mock {
        Mock { routes: Mutex::new(HashMap::new()), calls: Mutex::new(Vec::new()) }
    }
    fn on(&self, url: &str, status: u16, body: &[u8]) {
        self.routes.lock().unwrap().entry(url.into()).or_default().push((status, body.to_vec(), None));
    }
    fn count(&self, needle: &str) -> usize {
        self.calls.lock().unwrap().iter().filter(|(u, _)| u.contains(needle)).count()
    }
}
impl Fetcher for Mock {
    fn get(&self, url: &str, bearer: Option<&str>) -> Result<Response, String> {
        self.calls.lock().unwrap().push((url.into(), bearer.map(String::from)));
        let mut r = self.routes.lock().unwrap();
        match r.get_mut(url) {
            Some(v) => {
                let (s, b, ra) = if v.len() > 1 { v.remove(0) } else { v[0].clone() };
                Ok(Response { status: s, body: b, retry_after: ra })
            }
            None => Ok(Response { status: 404, body: vec![], retry_after: None }),
        }
    }
}

fn quick() -> Options {
    Options { force: false, attempts: 3, backoff_ms: 0 }
}
const S: &str = "https://cdn.cloudflare.steamstatic.com/steam/apps";

#[test]
fn host_allowlist_is_strict() {
    assert!(allowed_url("https://cdn.cloudflare.steamstatic.com/steam/apps/1/x.jpg"));
    assert!(allowed_url("https://cdn2.steamgriddb.com/grid/a.png"));
    assert!(!allowed_url("http://cdn.cloudflare.steamstatic.com/x.jpg"));
    assert!(!allowed_url("https://evil.example/steamgriddb.com/x.png"));
    assert!(!allowed_url("https://steamgriddb.com.evil.example/x.png"));
    assert!(!allowed_url("https://user@cdn.steamgriddb.com/x.png"));
    assert!(!allowed_url("https://127.0.0.1/x.png"));
    assert!(!allowed_url("file:///etc/passwd"));
}

#[test]
fn steam_cdn_fills_the_cache_and_is_not_downloaded_twice() {
    let t = tempfile::tempdir().unwrap();
    let c = Cache::open(t.path()).unwrap();
    let m = Mock::new();
    m.on(&format!("{S}/271590/library_600x900.jpg"), 200, JPG);
    m.on(&format!("{S}/271590/library_hero.jpg"), 200, JPG); // same bytes as the cover
    m.on(&format!("{S}/271590/header.jpg"), 200, JPG);
    let r = fetch_game(&c, &m, "gta5-legacy", None, 1000, quick());
    assert!(r.contains(&(Kind::Cover, Outcome::Fetched("steam"))));
    assert!(r.contains(&(Kind::Logo, Outcome::Unavailable)));
    assert!(r.contains(&(Kind::Icon, Outcome::Unavailable)));
    let (p, e) = c.get("gta5-legacy", "cover").unwrap();
    assert!(p.is_file());
    assert_eq!(e.provider, "steam");
    // identical content is stored once
    assert_eq!(std::fs::read_dir(t.path().join("blobs")).unwrap().count(), 1);
    // a second run uses the cache and the "not found" notes: no repeat requests
    let before = m.calls.lock().unwrap().len();
    let r2 = fetch_game(&c, &m, "gta5-legacy", None, 2000, quick());
    assert_eq!(m.calls.lock().unwrap().len(), before);
    assert!(r2.contains(&(Kind::Cover, Outcome::Cached)));
    // and the cache survives reopening (offline availability)
    let c2 = Cache::open(t.path()).unwrap();
    assert!(c2.get("gta5-legacy", "hero").is_some());
}

#[test]
fn retries_server_errors_then_succeeds() {
    let t = tempfile::tempdir().unwrap();
    let c = Cache::open(t.path()).unwrap();
    let m = Mock::new();
    let u = format!("{S}/1174180/library_600x900.jpg");
    m.on(&u, 503, b"");
    m.on(&u, 503, b"");
    m.on(&u, 200, PNG);
    fetch_game(&c, &m, "rdr2", None, 1, quick());
    assert_eq!(m.count("library_600x900"), 3);
    assert_eq!(c.get("rdr2", "cover").unwrap().1.ext, "png");
}

#[test]
fn rate_limit_blocks_the_provider_until_it_expires() {
    let t = tempfile::tempdir().unwrap();
    let c = Cache::open(t.path()).unwrap();
    let m = Mock::new();
    m.routes.lock().unwrap().insert(format!("{S}/1174180/library_600x900.jpg"), vec![(429, vec![], Some(120))]);
    fetch_game(&c, &m, "rdr2", None, 1000, quick());
    // only the first request went out; the rest of the kinds saw the block
    assert_eq!(m.calls.lock().unwrap().len(), 1);
    assert!(c.blocked("steam", 1100));
    assert!(!c.blocked("steam", 1200));
}

#[test]
fn rejects_non_images_and_unsupported_games() {
    let t = tempfile::tempdir().unwrap();
    let c = Cache::open(t.path()).unwrap();
    let m = Mock::new();
    m.on(&format!("{S}/1174180/library_600x900.jpg"), 200, b"<html>not an image</html>");
    let r = fetch_game(&c, &m, "rdr2", None, 1, quick());
    assert!(r.contains(&(Kind::Cover, Outcome::Unavailable)));
    assert!(c.get("rdr2", "cover").is_none());
    assert!(fetch_game(&c, &m, "unknown-game", None, 1, quick()).is_empty());
}

#[test]
fn steamgriddb_is_used_first_with_a_key_and_the_key_goes_only_to_its_api() {
    let t = tempfile::tempdir().unwrap();
    let c = Cache::open(t.path()).unwrap();
    let m = Mock::new();
    m.on("https://www.steamgriddb.com/api/v2/grids/steam/1174180?dimensions=600x900&mimes=image/png,image/jpeg,image/webp", 200,
        br#"{"success":true,"data":[{"id":1,"url":"https://cdn2.steamgriddb.com/grid/a.png","thumb":"https://cdn2.steamgriddb.com/thumb/a.png","width":600,"height":900,"style":"alternate"}]}"#);
    m.on("https://cdn2.steamgriddb.com/grid/a.png", 200, PNG);
    m.on(&format!("{S}/1174180/library_hero.jpg"), 200, JPG);
    let r = fetch_game(&c, &m, "rdr2", Some("secret-key"), 5, quick());
    assert!(r.contains(&(Kind::Cover, Outcome::Fetched("steamgriddb"))));
    assert!(r.contains(&(Kind::Hero, Outcome::Fetched("steam")))); // SGDB had nothing for hero, Steam did
    for (url, bearer) in m.calls.lock().unwrap().iter() {
        assert_eq!(bearer.is_some(), url.starts_with("https://www.steamgriddb.com/api/"), "{url}");
    }
}

#[test]
fn editions_of_one_steam_app_are_searched_by_their_own_name() {
    let t = tempfile::tempdir().unwrap();
    let c = Cache::open(t.path()).unwrap();
    let m = Mock::new();
    m.on("https://www.steamgriddb.com/api/v2/search/autocomplete/Grand%20Theft%20Auto%20V%20Enhanced", 200, br#"{"success":true,"data":[{"id":777}]}"#);
    m.on("https://www.steamgriddb.com/api/v2/heroes/game/777?mimes=image/png,image/jpeg,image/webp", 200,
        br#"{"data":[{"url":"https://cdn2.steamgriddb.com/hero/e.png","thumb":"","width":1920,"height":620,"style":"alternate"}]}"#);
    m.on("https://cdn2.steamgriddb.com/hero/e.png", 200, PNG);
    fetch_game(&c, &m, "gta5-enhanced", Some("k"), 5, quick());
    assert_eq!(c.get("gta5-enhanced", "hero").unwrap().1.provider, "steamgriddb");
    assert_eq!(m.count("steam/271590"), 0); // never asked SteamGridDB for the shared Steam app
    assert!(lookup("gta5-legacy").unwrap().steam_app == lookup("gta5-enhanced").unwrap().steam_app);
}

#[test]
fn chosen_artwork_survives_refresh_until_restored() {
    let t = tempfile::tempdir().unwrap();
    let c = Cache::open(t.path()).unwrap();
    let m = Mock::new();
    m.on("https://cdn2.steamgriddb.com/grid/pick.png", 200, PNG);
    m.on(&format!("{S}/1174180/library_600x900.jpg"), 200, JPG);
    choose(&c, &m, "rdr2", Kind::Cover, "https://cdn2.steamgriddb.com/grid/pick.png", 1).unwrap();
    fetch_game(&c, &m, "rdr2", None, 2, Options { force: true, ..quick() });
    let (_, e) = c.get("rdr2", "cover").unwrap();
    assert!(e.chosen && e.ext == "png");
    c.reset_game("rdr2");
    assert!(c.get("rdr2", "cover").is_none());
    fetch_game(&c, &m, "rdr2", None, 3, quick());
    assert_eq!(c.get("rdr2", "cover").unwrap().1.provider, "steam");
    assert!(choose(&c, &m, "rdr2", Kind::Cover, "https://evil.example/x.png", 4).is_err());
}

#[test]
fn clearing_the_cache_removes_files_and_reports_size() {
    let t = tempfile::tempdir().unwrap();
    let c = Cache::open(t.path()).unwrap();
    c.put("rdr2", "cover", PNG, "png", "steam", "u", 1, false).unwrap();
    assert!(c.size_bytes() > 0 && c.entry_count() == 1);
    c.clear_all();
    assert_eq!((c.size_bytes(), c.entry_count()), (0, 0));
}

#[test]
fn alternatives_are_listed_and_filtered_to_allowed_hosts() {
    let m = Mock::new();
    m.on("https://www.steamgriddb.com/api/v2/logos/steam/1174180?mimes=image/png,image/webp", 200,
        br#"{"data":[{"url":"https://cdn2.steamgriddb.com/logo/1.png","thumb":"https://cdn2.steamgriddb.com/t/1.png","width":100,"height":50,"style":"official"},{"url":"https://evil.example/2.png","thumb":"","width":1,"height":1,"style":"x"}]}"#);
    let a = alternatives(&m, "k", "rdr2", Kind::Logo).unwrap();
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].style, "official");
}
