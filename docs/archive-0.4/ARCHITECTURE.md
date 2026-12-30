# Architecture

```
React/TS UI (src/)            typed wrappers in src/lib/api.ts, no filesystem access
      │ invoke()  (+ dialog plugin: picker returns a path only)
Tauri commands (src-tauri/src/commands.rs)   narrow, validated, delegate only
      │
Shared crates   mf-core ← mf-db, mf-log, mf-games, mf-backup ← mf-studio
```

## Module boundaries
- **mf-core**: no I/O policy beyond path safety. Everything else depends on it.
- **mf-db**: the only code that opens the database. Migrations in `crates/mf-db/migrations`, tracked in `schema_migrations`. Never edit a shipped migration; append a new one.
- **mf-games**: `GameAdapter::validate(dir)` reads file markers. `Locator` finds candidate folders (registry, Steam `libraryfolders.vdf`, Epic manifests, common paths on every drive). Adding a game = one adapter in `adapters.rs`.
- **mf-backup**: plan → copy with BLAKE3 → manifest → verify → publish. Restore: plan → confirmation → verify backup → safety-backup anything replaced → temp file + hash check + rename → re-verify.
- **mf-studio** (Phase 2): `explorer` (read-only listing, search, info, export), `rpf` (header only), `capabilities` (what is enabled per game and edition), `journal` (stage/commit, revert, rollback), `modsfolder`, `mods`. Uses mf-backup for safety backups and mf-db for the journal. It never opens a database itself.
- **Tauri layer**: holds prepared plans in memory and executes them by id, so the UI can only run exactly what was previewed.

## Adding a future module
1. Add `src/modules/<name>/` and one entry in `src/app/modules.tsx` (nav and route come from it).
2. Put native logic in a new `crates/mf-<name>` and expose narrow commands.
3. Store config in `module_config(module_id, key, value)`; add tables via a new migration.
Decision to document before building: modules must call shared services (`mf-backup`, `mf-db`, `mf-log`) rather than copying them.

## Safety model
- Detection and backup only read originals. Nothing in Phase 1 deletes or edits game files.
- The only thing removed is ModForge's own unfinished `.partial` backup folder after a failed backup.
- Writes are refused to drive roots and the Windows folder; links are never written through; manifest paths with `..` or drive letters are rejected.
- Restores need explicit confirmation, and replaced files are always saved first.

## Database schema (v1)
`settings`, `games`, `game_installations`, `profiles`, `backups`, `restores`, `activity_log`, `module_config`, `schema_migrations` (migration 0001).
Phase 2 adds `operations` (journal), `mods` (library) and `managed_files` (every file ModForge writes into a game folder) in `0002_studio.sql`.

## Write safety (Phase 2)
Per file: record `pending` row, copy to `<name>.modforge-part` while hashing, store the hash, rename into place, mark `done`. A crash at any point leaves a row that rollback can resolve. Rollback and uninstall only touch rows in `managed_files`, and only while the file still matches the recorded checksum. Replaced files are backed up first with the Phase 1 engine and restored from that backup on uninstall. Operations left `running` at startup are marked `interrupted` and offered for recovery in the History tab.
