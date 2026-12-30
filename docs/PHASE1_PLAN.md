# Phase 1: plan and report

Version 2.0.0-alpha.1, 30 December 2026. Branch `modforge-2.0`, starting from `main` at 1e8ebe9 (0.4.29).

## Audit of the existing repository

About 36,000 lines including documents, 16 Rust crates plus the desktop app, 9 database migrations. Before any change: 336 Rust tests and 42 interface tests, all passing.

| Verdict | Component | Why |
|---|---|---|
| Keep | Backup, restore, operation journal, path safety | Well tested, and what the 2.0 safety rules need |
| Keep | Game detection, artwork, launching | Works. Phase 2 extends it |
| Keep | Mod packages, dependencies, conflicts, profiles, repair | Covers much of Phase 4 already |
| Keep | Save inspection and comparison, archive reading | Read-only and honest about limits |
| Keep, parked | In-game runtime, loader and menu | Belongs to Phase 8 |
| Extend | Database, settings, logging | New migration, snapshots, new settings |
| Rebuild | App frame, navigation, Overview, base styles | Asked for in the brief |
| Rebuild | Updater | Ran in the interface, no channels, no history, no manifest checks |
| Remove | Old Profiles, Library, Mods tab and Downloads pages | Replaced, or never used |

Problems found:

1. **The update feed has never existed.** GitHub returned no published releases, so no installed copy could have updated.
2. **Tags v0.4.28 and v0.4.29 both point at files versioned 0.4.27.** The installers were named and versioned 0.4.27.
3. **The Overview showed things that were not measured:** fixed "Ready" ticks, "Downloads 0", empty CPU, RAM and GPU dials.
4. **The app icon was a dash,** unrelated to the ModForge mark.
5. **The README** described 0.2, linked an old repository and had a placeholder download link.
6. **The update key has no password,** according to the 0.4 release notes.

## Work done

| # | Brief | Result |
|---|---|---|
| 1, 2 | Audit, reusable and obsolete parts | Above |
| 3 | Modular architecture | `mf-update` and `mf-integration` crates, module stages, pages loaded on demand |
| 4, 5 | App frame and navigation | Exactly the navigation in the brief, plus Ctrl+K and a collapsible sidebar |
| 6 | Overview | Selected game, things that need attention, backups, support table, activity. Recorded facts only |
| 7 | Settings and themes | 12 themes, 8 accents or your own, custom themes, layouts, density, motion |
| 8 | Database and logging | Migration 10, copy before upgrade and before update. Logging kept |
| 9 | Installer and updater | New artwork, signed updates with two channels, release workflows |
| 10 | Tests and documents | 23 new tests, eight documents |

## Test results

| Check | Result |
|---|---|
| Rust tests | 353 passed, 0 failed, 2 ignored (one needs real save files, one only prints data) |
| Interface tests | 48 passed, 0 failed |
| Type check | Passed |
| App launched for real | Linux only: debug and release builds, new and 0.4-era profiles |
| Every page opened | No crashes, no console errors, no sideways scrolling at 1024, 1360 and 1920 pixels wide |
| Signed update | Seven cases on Linux, all as expected ([details](UPDATE_INFRASTRUCTURE.md)) |
| Installer packaging | NSIS produced a signed 2.0.0-alpha.1 installer from a stand-in program, which proves the settings and not the app |
| **Windows build and run** | **Not done** |

## Build status

- Linux debug and release builds succeed.
- The Windows build has not run. This environment cannot get the Windows Rust libraries. The `windows-test-build` workflow does it once the branch is pushed.

## Known limits

- Nothing here has run on Windows, including the title bar, dragging, scaling, artwork download and the installer.
- Real artwork could not be downloaded here, so the screens were checked with ModForge's own backgrounds.
- Pages from 0.4 keep their old layout inside the new frame until their phase.
- The new integration files describe the games but do not yet drive detection.
- The installer has no Windows publisher certificate.

## Blockers

| Blocker | Needed from |
|---|---|
| Push the branch so GitHub can build for Windows | Project owner |
| Run the checks in [BUILD_WINDOWS.md](BUILD_WINDOWS.md) on a real PC | Project owner |
| New update key with a password, before the first public release | Project owner |

## Decisions, 30 December 2026

Phase 1 is provisionally approved until the Windows tests pass. Discover moves to Phase 4, Game File Studio to Phase 3 and Downloads to Phase 2. FiveM stays as a separate multiplayer platform for management and development work.

## Next

1. Push, download the test installer, run the Windows checks.
2. Fix what they show.
3. Publish alpha.1 and alpha.2 as pre-releases to prove one update on Windows.
4. Review Phase 1. Phase 2 starts after that.

## Files

`git diff --stat main..modforge-2.0` lists every file. The main new ones:

- `crates/mf-update`, `crates/mf-integration`, `crates/mf-db/migrations/0010_app_updates.sql`, `crates/mf-db/src/update_queries.rs`
- `src-tauri/src/updates.rs`, `src-tauri/src/platform.rs`
- `src/app/`: `routes.tsx`, `Palette.tsx`, `UpdatesContext.tsx`, and new versions of `Shell`, `Sidebar` and `nav`
- `src/modules/`: `planned`, `updates`, `help`, and a new `overview`
- `src/styles/`
- `scripts/`: `version.mjs`, `check-feed.mjs`, `build-preview.mjs`
- `.github/workflows/channel.yml`
