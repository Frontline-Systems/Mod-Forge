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

## Provider research (17 Dec 2026)
- **SteamGridDB:** free API, each user creates their own key in their SteamGridDB profile preferences (this is why ModForge asks users to paste their own and ships none). Third-party launcher tools use it the same way. Rate limits exist but are not published as numbers, so ModForge backs off on HTTP 429 and caches. I could not read SteamGridDB's own terms page from the build environment; read them before wider distribution. Artwork on SteamGridDB is uploaded by community creators and belongs to them or the game's owners.
- **Steam CDN image files:** these are the files Steam's own client uses (Steamworks "library assets" documentation describes `library_600x900`, `library_hero`, logo and header images). The Steam Web API Terms of Use (steamcommunity.com/dev/apiterms) cover the Web API, not these image URLs, and say nothing specific about store images. They do require not implying Valve endorsement and keep all other rights reserved. ModForge uses the images only for display in the user's own library, caches them locally, and states that artwork belongs to its owners. This is common launcher practice but is not an explicit licence; treat it as a risk to review, not a settled right.
- **Publisher key art / press kits:** not used. Press-kit images are typically licensed for editorial use only, which does not cover bundling in an app.
- **Not integrated:** official publisher sources (Rockstar, Cfx.re) offer no public artwork API. Epic and other stores were not integrated; the provider list in `crates/mf-artwork` is built to add them.

Sources: https://steamcommunity.com/dev/apiterms, https://partner.steamgames.com/doc/store/assets/libraryassets, https://www.github.com/sonic2kk/steamtinkerlaunch/wiki/SteamGridDB
