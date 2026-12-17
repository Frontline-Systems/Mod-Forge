# ModForge Desktop — Alpha 0.2 (Phase 2: Game File Studio)

Build. Mod. Play. A Windows-first PC gaming and modding platform.

- **Phase 1** (unchanged): shell, game library, settings, SQLite, logging, tested backup/restore engine.
- **Phase 2**: Game File Studio. Read-only file explorer, RPF header inspection, GTA V Legacy mods folder manager, mod library with install tracking, operation history and recovery.

## Requirements (Windows 10/11 x64)
- Node.js 20+ and npm
- Rust (stable, MSVC toolchain) via https://rustup.rs
- Visual Studio Build Tools 2022 with "Desktop development with C++"
- Microsoft WebView2 runtime (preinstalled on Windows 11)

## Run in development
```
npm install
npm run tauri dev
```

## Build the installer
```
npm install
npm run tauri build
```
The NSIS installer is written to `target/release/bundle/nsis/`.

## Tests
```
cargo test --workspace --exclude modforge   # core, db, log, games, backup, studio (59 tests)
npm run typecheck
```

## Layout
```
crates/mf-core    errors, paths, settings definitions, path safety, time/ids
crates/mf-db      SQLite + migrations + typed queries
crates/mf-log     JSON-lines logging with profile-path redaction
crates/mf-games   GameAdapter trait, 4 adapters, locators
crates/mf-backup  plan, copy, verify, restore, safety backup
crates/mf-studio  explorer, RPF header, mods folder, mod library, journal and rollback
src-tauri         Tauri 2 shell: state + narrow commands
src               React UI (module registry, pages, components)
docs              architecture, formats, limitations, phase plans
```
Data lives in `%APPDATA%\ModForge` (database, logs, default backups folder).

## Install and update
See [docs/RELEASING.md](docs/RELEASING.md) for building the installer and in-app updates.
