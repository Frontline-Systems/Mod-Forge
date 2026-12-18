# Mods Centre (0.4.20)

A consolidation of existing mod management into one module. No new install engine, no database migration, no change to mod records, profiles, settings or backups.

## Audit (before restructuring)
- **Mod Installer** (`/installer`) already had tabs for Installer, Library, Installed Mods, Profiles, Updates, Compatibility, Conflicts, History, built from exported components.
- **Game File Studio** had a second set of mod screens: a "Mods" tab (older `mod_install_plan` path) and a "Mods folder" tab, plus a combined History.
- **Games dashboard** embedded the same installer components again (Installed Mods, Mod Installer, Compatibility Checker, mods folder, history).

## Where things moved
| Before | Now |
|---|---|
| Sidebar: Mod Installer, Installed Mods | Sidebar: **Mods Centre** (`/mods/<section>`) |
| Installed Mods / Mod Library | Mods Centre > My Mods (same `Library` component) |
| Installer tab | Install Mods (same `ImportPanel`: drag-drop, inspection, suggestions, wizard) |
| Studio > Mods folder | Mod Workspace (same `ModsFolder`, moved) |
| Mod Profiles tab | Mod Profiles (same `ModProfiles`, extended) |
| Update Manager / Compatibility Checker / Conflict Manager | Updates / Dependencies / Conflicts (same components) |
| Installation History + Studio History | Installation History (one timeline) |
| Studio > Mods tab (older install screen) | Removed from the UI. The backend commands remain. |
| Games dashboard mod tabs | One "Mods" tab linking into Mods Centre |
| `/installer` | Redirects to `/mods/my-mods` |
Game File Studio now only explores files (browse, search, archive listing, properties, compare, per-file backup/restore) and links to Mods Centre.

## New functionality
- **Overview**: per-game dashboard. Every figure is read from existing commands (mod list, profiles, updates, conflicts, mod details, operations, mods folder state).
- **Dependencies**: groups the requirements each mod declares, with state, who needs them, how to resolve, and a Runtime Centre link for runtime-like names.
- **Profiles**: rename, duplicate, compare, manifest export/import, name presets, automatic "saved before switching" profiles labelled as the way back.
- **History**: filters for installs, uninstalls, updates, repairs, workspace, profile changes, failed and recovery; update log, repair log and profile switches merged in; read-only per-operation file list (new `operation_files` command over the existing `managed_files` table).
- **Workspace**: location, status, "a folder is not a loader" notice, verify now lists every modified or missing file, Browse opens Game File Studio at the mods folder.
- **Settings**: always-on protections, per-game adapter status, related settings.

## Completion pass (0.4.21)

### Transactional profile switching (`mf-installer::switch`)
Replaces the earlier step-by-step switch. Order of events:
1. **Plan, nothing changed.** Checks, each shown in the dialog: game not running (Windows process list; on other systems the check says it cannot tell), no unfinished operations, no other switch open, mods folder and backup location writable (a real write probe), dependencies and conflicts across the *final* set (including two mods that are both about to be installed), every mod still in the library, free disk space (needed bytes plus a margin) and space for backups.
2. **Record.** The previous installed set and the automatic "before switching" profile are stored in `profile_transactions` (state `running`) *before* any file is touched.
3. **Apply** through the existing install and uninstall engine, step by step.
4. **Verify.** The installed set must equal the target and `repair::health` must report healthy.
5. **Commit.** Only now does the active profile change (`active_profiles`) and the transaction become `committed`.
6. **Any failure** rolls back every completed change by restoring the *recorded previous set* (state-based, so it is also correct after a crash and safe to repeat), then verifies the recovery. The outcome is `rolled_back`, or `rollback_incomplete` with an explicit message and a banner in the UI.
7. **Restart recovery.** At startup, a transaction still `running` is rolled back and verified before the UI is available. If the game folder cannot be found it is left `running` and reported rather than guessed.

### Workspace management (`mf-studio::workspace`)
Inspect and validate (folder, `update.rpf`, x64 archives), storage on disk, other (non-ModForge) files counted separately, every managed file compared with the checksum recorded when it was copied (matches / changed / missing / owned by a mod), disk estimate before copying, per-file repair (only from the game's original while it still matches the recorded checksum; the changed version is kept as `.modforge-replaced`), backup of one file or the whole workspace (verified by reading back), restore (backup verified first; replaced files saved to a safety backup; backups that are not of this workspace are refused), remove and reset.
Removal only touches ModForge-copied files, never your own, never the game's originals. A file is only deleted when it can be recovered: the original still matches, or a verified backup of it was made first. Changed files are kept unless you tick the box, and then they are backed up first. Blocked while mods are installed. ModForge does not claim the game loads the workspace.

### RPF archive engine (`mf-rpf`, see RPF_RESEARCH.md)
Reads and validates unencrypted RPF7 archives; lists, previews and extracts stored files; reports encrypted archives as locked. Game File Studio gets a read-only archive browser (folder tree, breadcrumbs, search, per-file support status, properties, preview, extract, extract into a ModForge folder in the workspace, a stage table saying what is unavailable).

## Remaining limitations
- **Profile switching**: the game-running check needs Windows (`tasklist`); elsewhere it says it cannot tell. Rollback restores installs and uninstalls through the same engine, so it is only as good as that engine; a real Windows run has not been done.
- **Dependencies**: names and versions only, from package metadata (author claims). No verified source links exist, so none are shown.
- **Updates**: only versions already in your library are offered. Nothing checks the internet.
- **Workspace**: files extracted from archives into `mods\modforge-extracted` are recorded separately and are counted as "other files" by Workspace health, so reset and remove do not delete them. Creating the folder does not mean the game loads from it.
- **Archives**: retail PC archives encrypt their table of contents. Those are reported as locked and nothing is read. Compressed files, resource files (models, textures) and files with their own encryption are listed, not extracted. No archive writing, so replace, rebuild/verify and in-game testing (stages 6 to 8) are unavailable. The RPF7 layout was written from public community descriptions and tested **only on synthetic archives**.
- **Manifests** list mods by library id; importing only creates a profile from mods already in your library.
- **Games**: only GTA V Legacy installs. Enhanced and RDR2 stay unavailable until their adapters are verified.
- Not run against a real game install. Windows CI is the only Windows check.
- The preview uses in-memory routing, so redirects were verified by route-matching.

## Tests: simulated versus genuine
Everything below is **simulated**: temporary game folders on disk with small stand-in files, and synthetic archives. No test here ran on a real GTA V install, and none ran in-game.

| Area | Test |
|---|---|
| Profile switching | success + verified commit; failure part-way rolls back everything and verifies; recovery that cannot complete is reported incomplete; cut-short switch recovered on restart (and recovery is repeatable); insufficient disk; permission failure (backup location that cannot be written); game running (also re-checked at apply time); set that conflicts with itself refused at planning; mod needed by a remaining mod cannot be removed |
| Workspace | detect/validate/measure/compare; per-file repair and refusal when the original changed; whole and single-file backup, restore, foreign and damaged backups refused; remove keeps unrelated and changed files; remove blocked while mods installed; reset rebuilds pristine files |
| Archives | tree and support status; extraction with checksum; preview; encrypted/other-version archives locked; non-archives; truncated, huge-count, no-root, cyclic, out-of-range, overlapping and unsafe-name archives; every truncation and single-byte corruption handled without panic; real-file read leaves the archive byte-identical |
| UI logic | archive tree, breadcrumbs (including loops), support labels, counts, search |
| Windows | CI on a real Windows runner compiles and runs the same suites; process-list parsing is unit-tested on sample `tasklist` output |

Counts: Rust suite 237 tests, UI logic suite 24 tests.
