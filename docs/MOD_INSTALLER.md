# Smart Mod Installer and Repair Centre (Alpha 0.4)

Status key: **Tested** = automated tests on simulated game folders. **Experimental** = enabled, but never run against a real game install. **Unavailable** = not built or not verified.

Nothing in Phase 4 has been run against a real GTA V install. Real-game testing is a manual step (see `PHASE4_TESTING.md`).

## What was built on, and what is new
Phase 2 (`mf-studio`) already provided folder import, install previews, safety backups, transactional installs with rollback, verification, uninstall with original restore, the mods-folder preparer and the operation journal. Phase 4 reuses all of it as the file-level transaction engine. New crate `mf-installer` adds:

| Area | Status |
|---|---|
| ZIP, folder and single-file import with archive validation | Tested |
| Package metadata (`modforge.json`), stored as declared and unverified | Tested |
| Compatibility checker (capability, game, declared editions, executables) | Tested |
| Dependency manager (name and minimum version, optional deps, dependents guard) | Tested |
| Conflict manager (same file, duplicate content, several versions, missing requirements) | Tested |
| Smart install preview (compat, deps, conflicts, files, backups, folders, space) | Tested |
| One change at a time per game install (lock) | Tested |
| Update manager (newer versions already in the library; rollback on failure; restore previous version) | Tested |
| Repair Centre (health scan, repair from stored copy, rollback of interrupted operations, revalidate, safe removal) | Tested |
| UI: Mod Installer (7 tabs) and Repair Centre | Screenshot-checked against mocked data only |
| Game support: GTA V Legacy | Experimental |
| Game support: GTA V Enhanced, RDR2 | Unavailable (install refused with a reason) |
| Downloads and a mod Store | Unavailable. No marketplace exists; nothing is fetched from the internet |
| .rar, .7z, .oiv, installer executables | Unavailable and labelled in the UI |

## Install workflow
Select game, inspect package, validate, preview, back up, confirm, install, verify, record. Importing never touches the game. The install runs only after the user ticks the review box and confirms; the plan is executed by id so only the previewed plan can run. Anything that appeared after the preview aborts the install and is rolled back.

## Package rules (security)
Packages are treated as hostile. Refused: absolute paths, `..`, drive letters, alternate data streams (`:`), reserved device names (CON, NUL, COM1...), trailing dots/spaces, over-long paths, case-insensitive duplicates, symlinks, encrypted entries, too many entries (20 000), files over 2 GiB, totals over 8 GiB, expansion ratio over 1000x. Extraction re-validates every entry into a private staging folder and counts the bytes actually written. Staging is always deleted. Executables, scripts and native plugins (`.exe .dll .bat .cmd .ps1 .vbs .asi ...`) and nested archives produce warnings; ModForge never runs them. A single top-level `mods/` folder is stripped, with a note.

**Not tested:** an archive whose headers lie about sizes (extraction counts real bytes, but there is no fixture for it yet).

## `modforge.json` (optional, declared by the author, unverified)
```json
{ "name": "My Mod", "version": "1.2.0", "author": "...", "description": "...", "instructions": "...", "source": "https://...",
  "editions": ["gta5-legacy"], "requires": [ { "name": "Other Mod", "minVersion": "1.0", "optional": false } ] }
```
Metadata can only add restrictions: a package that lists editions without the selected game is refused. Unknown editions are ignored with a warning. Dependencies are matched by name against the library; ModForge never downloads or runs a dependency.

## Update manager
Offers only newer versions already imported. An update uninstalls the old version (originals restored), then installs the new one with its own backup. If the new one cannot install, the old one is put back and the result is logged. A mod whose files were edited by the user is not updated until it is repaired or uninstalled, so nothing the user changed is lost. Game updates are separate.

## Repair Centre
Scans installed mods against recorded hashes. Repair stages and verifies every replacement first, backs up changed files (Safety backup), and puts originals back if anything fails. If the stored library copy is itself damaged, repair is refused. Unfinished operations (crash, closed mid-install) are flagged at startup and block new installs on that game until rolled back. It does not promise to fix everything.

## Database (migration 0005)
`mod_packages`, `mod_dependencies`, `mod_updates`, `repair_log` (on top of Phase 2 `mods`, `managed_files`, `operations`, and backups). Append-only.

## 0.4.18 additions
See `FILE_MANAGEMENT_AUDIT.md`: mod profiles, placement suggestions and manual wizard, per-game adapters, original-vs-modified comparison, ZIP listing, repair advice.

## Known limits
Enable/disable is "uninstall (keep in library)" and "install". Per-mod enable without uninstall is not built. Update checks look only at the library. No automatic download of anything.
