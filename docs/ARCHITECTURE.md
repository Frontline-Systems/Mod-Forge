# ModForge 2.0 architecture

ModForge is one Windows desktop app built from small parts. The interface never touches files, the network or the registry. It asks the native side to do named things, and the native side decides whether they are allowed.

```
React + TypeScript interface (src/)          no file, network or registry access
        |  named commands (src/lib/api.ts)
Desktop layer (src-tauri/src/)               checks input, holds prepared plans, delegates
        |
Service crates (crates/mf-*)                 all real work, no Tauri dependency, tested on their own
        |
SQLite (mf-db)   log files (mf-log)   game folders (only through mf-backup and journalled operations)
```

## Rules that keep it modular

1. **The core never names a game.** What is known about a game lives in its integration file (`crates/mf-integration/integrations/`). See [GAME_INTEGRATION_SDK.md](GAME_INTEGRATION_SDK.md).
2. **Service crates do not depend on Tauri.** They can be tested, reused by a command-line tool, or loaded by the elevated helper.
3. **One owner per concern.** Only `mf-db` opens the database. Only `mf-backup` creates and restores backups. Only `src-tauri/src/updates.rs` updates the app.
4. **Plan, show, run.** Anything that changes files is prepared as a plan, shown, then run by its id. The interface cannot run something it did not show.
5. **State is recorded, not assumed.** Screens show stored facts. If something is unknown, the screen says so.

## Service crates

| Crate | Owns | 2.0 position |
|---|---|---|
| `mf-core` | Errors, path safety, settings definitions, elevation requests | Kept, extended |
| `mf-db` | Database, migrations, snapshots | Kept, extended (migration 10, snapshot before upgrade) |
| `mf-log` | Structured JSON logs with the user folder removed | Kept |
| `mf-update` | Update channels and release manifest checks | **New** |
| `mf-integration` | The game integration contract and built-in integrations | **New** |
| `mf-games` | Finding installations | Kept, moves onto the contract in Phase 2 |
| `mf-artwork` | Game artwork cache | Kept |
| `mf-manage` | Launching, graphics files, pre-launch checks | Kept, split in Phase 3 |
| `mf-installer` | Mod packages, dependencies, conflicts, profiles, repair | Kept, extended in Phase 4 |
| `mf-studio`, `mf-rpf` | File explorer, operation journal, archive reading | Kept |
| `mf-saves` | Save detection, inspection, comparison | Kept, extended in Phase 5 |
| `mf-backup` | Verified backup and restore | Kept, becomes the shared engine for Phase 7 |
| `mf-runtime`, `mf-ingame`, `mf-live`, `mf-loader`, `mf-loader-fixture` | In-game runtime, menu and loader | Kept as is until Phase 8 |

## Interface

| Part | File |
|---|---|
| Navigation, stage and phase of every module | `src/app/nav.ts` |
| Pages, loaded when first opened | `src/app/routes.tsx` |
| Window frame, sidebar, command palette | `src/app/Shell.tsx`, `Sidebar.tsx`, `Palette.tsx` |
| Settings, theme, messages | `src/app/AppContext.tsx` |
| Update state, shared by the title bar, sidebar, Overview and Updates page | `src/app/UpdatesContext.tsx` |
| Theme engine | `src/lib/themes.ts` |
| Styles | `src/styles/base.css`, `shell.css`, `pages.css`, and `legacy.css` for pages carried over from 0.4 |

Each module has a **stage**: `ready` (built for 2.0), `carried` (the working 0.4 tool, kept until its phase) or `planned` (not built). The title bar shows it, and a planned page has no controls.

**Adding a module:** a folder in `src/modules`, one entry in `nav.ts`, one in `routes.tsx`, and its own commands and crate if it does native work.

**Themes and accent.** A theme sets nine values, which become CSS variables. The accent setting replaces only the accent of a standard theme. Tests check text contrast for every theme and accent.

## Database

SQLite in WAL mode at `%APPDATA%\ModForge\modforge.db`. Migrations are numbered, run inside a transaction, and are never edited after release. Before an existing database is upgraded, and before every app update, a consistent copy goes to `db-snapshots` (the newest five are kept). A database from a newer ModForge is refused, not opened and damaged.

## Logging

`mf-log` writes one JSON object per line to a new file each day in `%APPDATA%\ModForge\logs`. The user folder is replaced by `%USERPROFILE%` before anything reaches disk. Panics are logged.

## Decisions made in Phase 1

| Decision | Reason |
|---|---|
| Evolve the repository instead of starting again | The audit found 336 passing Rust tests around backup, journalling, detection and mod handling. Rewriting them would add risk and no value. |
| Replace the interface frame, Overview and base styles | The brief asks for it, and the old Overview showed fixed "Ready" ticks and a permanent "Downloads 0". |
| Keep 0.4 tools reachable, labelled with their phase | Removing them would take working features away from existing users. |
| Move updating from the interface into Rust | The interface lost permission to update or restart the app, and manifest checks, snapshots and history cannot be skipped. |
| Integration contract as data files | Adding a game does not mean editing the core, and false claims fail the tests. |
| Bundle the Archivo typeface (OFL 1.1) | Same look on Windows 10 and 11, no download at run time. |
