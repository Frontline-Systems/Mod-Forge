# Console features removed (v0.4.7)

ModForge is a PC-only platform. All console functionality was removed from the active application instead of being hidden.

## Archive
Everything removed is kept in Git on the branch `archive/console-features` (the last commit before removal, `27ca114`). Nothing was lost; it is simply no longer part of the active project.

## Removed
- PS5 Save Manager module, PS5 & Save Cloud settings category, consoles list, connection, history and diagnostics screens.
- Save Cloud client, consent-gated upload, status check, the `cloud_*` and `consoles_*` commands, the `cloud_api_url` setting, and the PlayStation adapters and artwork/icons.
- The Save Cloud service (`services/save-cloud`), its CI workflow, the status widget (`website/`), and the documents that only described them.
- The ModForge Store placeholder page and its sidebar entry (it held no functionality).
- Crate dependencies used only by those parts (`ed25519-dalek`, `rand`, `hex`, `reqwest` in `mf-saves`, `tokio` dev-dependency, `blake3` in the app crate).

## Preserved (not deleted, not migrated)
- Database migrations are unchanged, including `0004_consoles`. The `consoles` and `save_consoles` tables and any saves recorded as non-PC stay in the user's database. The app no longer reads them: `list_saves` and the statistics only use PC saves.
- Imported save copies stay on disk in ModForge's imports folder. Backups are untouched. A test (`rows_from_removed_console_features_stay_in_the_database_but_are_not_used`) checks that rows survive.
- A previously stored `cloud_api_url` value is ignored.

## Shared code kept
The backup engine, `mf-saves` (PC adapters), the saves tables and the artwork service are all used by PC games and remain.
