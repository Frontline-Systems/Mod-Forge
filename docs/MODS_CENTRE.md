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

## Remaining limitations
- **Profile switching is still not atomic.** Steps run one mod at a time. If one fails, finished steps stay, the failed step is undone, the rest are skipped. The pre-switch snapshot is the way back. Disclosed in the UI.
- **Dependencies**: names and versions only, from package metadata (author claims). No verified source links exist, so none are shown.
- **Updates**: only versions already in your library are offered. Nothing checks the internet, so no remote update is ever reported.
- **Workspace**: no reset/remove (no approved deletion workflow), no dedicated workspace backup or restore (Backups, Repair Centre and per-file restore cover related cases), no "repair" other than re-copying missing files. Creating the folder does not mean the game loads from it.
- **Manifests** list mods by library id; importing only creates a profile from mods that are already in your library.
- **Games**: only GTA V Legacy installs. Enhanced and RDR2 stay unavailable until their adapters are verified. Each installation has its own workspace view.
- **No Settings of its own** to store yet.
- Not run against a real game install. Windows CI is the only Windows check.
- The preview uses in-memory routing, so redirects were verified by route-matching, not by clicking.

## Tests
`npm run test:ui` (18 tests): manifest validation and matching, profile comparison, history categories, plus the Live tests. Rust suite unchanged (211).
