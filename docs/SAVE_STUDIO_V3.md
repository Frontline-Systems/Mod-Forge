# Save Studio V3 (PC)

Save Studio is PC only. The PS5 Save Manager is a separate module (`src/modules/ps5`) and still shares the backup engine, `mf-saves` and the saves database. It was not changed apart from its imports.

## What works (real backend, tested)
- **Detection**: default Documents folders per game and edition (GTA V Legacy, GTA V Enhanced, RDR2), folders the user chooses (`ss_dir_<game>` settings), single-game or all-game scan, scan on open (`ss_autoscan`). Scanning is read-only. Missing folders, missing files and exact duplicates are reported.
- **My Saves**: search, sort, filter, grid and list. Only verified fields: game, edition, slot (from the file name), file name, size, modified date, backup count, integrity (header and length check). Character, mission, completion and playtime are not shown because they sit in encrypted data.
- **Actions**: back up (verified), duplicate (a copy in ModForge's folder, never in the game's), compare, export (never into a game folder, never overwrites), locate file, restore previous version (safety backup first), remove or delete copy (a game's own file is never deleted).
- **Save Explorer**: file info, BLAKE3 hash, header fields, structure status and a read-only hex viewer (bounded reads).
- **Save Comparison**: save vs save (any two of the same adapter, so original/modified copies, slots, versions) and save vs backup. File level only.
- **Backup Manager / Restore Centre**: history, storage used, verify now, restore preview, recovery history.
- **Import & Export**: imports are copies, game and edition are checked, duplicates are flagged.

## What is switched off, and why
Editing, writing, Character Studio, Vehicle Studio and World & Progression stay disabled for every game. The save data is encrypted and no format has been validated for writing. Nothing is invented: no offsets, IDs or encryption details. Retention limits and backup-package export are not implemented and are listed as such.

## Adding a game
Add a `SaveAdapter` in `mf-saves/src/adapters.rs`, a `PcGameDef` in `pc.rs` and an entry in `pc_capabilities()` in `lib.rs`. The interface reads the capability declarations, so no screen needs rebuilding.

## Not yet tested
Nothing here has been run against a real game's saves or on Windows. Tests use synthetic fixtures. Format layouts are third-party descriptions.
