# Phase 2 plan: Game File Studio (Alpha 0.2)

## Audit of Phase 1 (what exists and is reused)
- Workspace of five crates plus the Tauri shell. 33 Rust tests pass, the frontend type-checks and builds.
- Reused as is: `mf-backup` (hashed copy, verify, safety backups), `mf-games` adapters and detection, `mf-db` migrations, `mf-log`, the module registry in `src/app/modules.tsx`, the command/plan-by-id pattern.
- Gaps Phase 2 fills: no file browsing, no operation journal, no tracking of files ModForge writes into a game folder, no archive inspection, no mod library.
- Not verified in Phase 1: the app has never been launched on Windows. Phase 2 inherits that risk.

## New pieces
| Piece | Where |
|---|---|
| Schema 0002: `mods`, `managed_files`, `operations` | `crates/mf-db` |
| Explorer (list, search, filter, info, hash, export) | `crates/mf-studio/src/explorer.rs` |
| RPF header inspection (read-only) | `crates/mf-studio/src/rpf.rs` |
| Capability table per game and edition | `crates/mf-studio/src/capabilities.rs` |
| GTA V Mods Folder Manager | `crates/mf-studio/src/modsfolder.rs` |
| Mod library, install, uninstall | `crates/mf-studio/src/mods.rs` |
| Journal, rollback, interruption recovery | `crates/mf-studio/src/journal.rs` |
| Commands | `src-tauri/src/studio.rs` |
| UI | `src/modules/studio/` |

## Decisions that affect later modules (documented before building)
1. **Everything ModForge writes into a game folder is recorded in `managed_files` before the write and confirmed after.** Removal and rollback only ever touch rows in that table, and only if the file still matches its recorded checksum.
2. **No overwrite of unmanaged files in the Mods Folder Manager.** Existing files that differ are reported as conflicts and skipped. Mod installs may replace files only after a verified safety backup.
3. **Operations are enabled per game and edition by a capability table**, not by code scattered through the UI. Enhanced stays read-only until tested.
4. **Archives:** header inspection only. No decryption, no key handling, no third-party RPF code.
5. **Mods are folders or single files laid out relative to the mods folder.** No `.oiv` or zip handling in this phase (needs a reviewed dependency and a licence check).

## Mods folder contents (assumption to confirm on a real install)
The copy set is `update/` (recursive), root `x64*.rpf` files and an `x64/` folder if present. Only items that exist are offered, the preview lists every file, and the user confirms. Whether this exact set is what a given tool expects has not been checked against a real installation.

## Stages
1. Audit and plan (this file). 2. Core crate and schema. 3. Explorer and RPF header. 4. Mods folder manager. 5. Mod tracking and rollback. 6. Commands and UI. 7. Tests, docs, packaging.
