# Automatic game artwork

One shared service (`crates/mf-artwork` plus `src-tauri/src/artwork.rs`) supplies every image in the app. Pages never fetch images themselves; they read from one React context (`src/lib/artwork.tsx`).

## What it does
- When a game is detected, added, or the app starts, missing artwork is fetched in the background and cached on this PC (`<data>/ModForge/artwork`). Images are stored once by content hash; "none found" answers are remembered for 24 hours; rate limits (HTTP 429) pause a provider; network errors and 5xx answers are retried with backoff; requests time out after 12 s. Nothing is downloaded again when the app opens.
- Kinds: cover (portrait), banner (cards), hero (dashboard background), logo, icon. Icons come only from SteamGridDB.
- Order of use for each image: your own custom image, cached provider artwork, artwork Steam already stores on this PC, then the ModForge-branded fallback.
- Providers: SteamGridDB (only with the user's own free API key) then the Steam CDN (games with a Steam app id: GTA V, RDR2). FiveM is not on Steam, so it needs a SteamGridDB key to get artwork.
- GTA V Legacy and Enhanced are different games in ModForge (identified by their files). On Steam they share one app id, so the Steam CDN gives both the same art; SteamGridDB is searched by edition name so each can differ.
- Settings and per-game controls: refresh, choose an alternative (SteamGridDB), restore default, clear cache, optional custom image.

## Limits, stated plainly
- Artwork is owned by its publishers and creators. ModForge never bundles it; it is fetched on the user's PC for display in their own library. Steam's terms and SteamGridDB's terms apply to those requests. SteamGridDB asks that its API be used with an API key; each user supplies their own, so no key is in the source or installer. Review both providers' terms before any wider distribution.
- The Steam CDN file names are the ones Steam's own client uses; Valve could change or remove them. A missing file simply falls back.
- The key is kept in the local ModForge database in plain text, readable by anyone who can read this user's profile. It is never returned to the interface or logged.
- Not verified against the live providers from the build environment (no network). The provider logic is tested with a simulated network (10 tests); real-world behaviour needs a run on a PC with internet.
- Screenshots of the UI use stand-in images.
- Only game ids with a row in `crates/mf-artwork/src/games.rs` are supported; add a row to add a game. Recently Played, Save Studio and PS5 Save Manager do not exist yet or do not show game art; they will use the same service.
