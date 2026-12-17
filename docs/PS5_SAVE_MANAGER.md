# PS5 Save Manager (module inside ModForge Desktop)

Sidebar entry "PS5 Save Manager" with 14 sections: Overview, Connect PS5, My Consoles, Game Library, My Saves, Save Explorer, Save Studio, Character Studio, Vehicle Studio, Save Cloud, Backup Manager, Restore Centre, Transfer History, Settings. It reuses the Save Studio engine, backup system and Save Cloud client; it does not replace them. It shows only PS5 saves.

## Status vocabulary
Supported, Tested, Experimental, Research required, Unavailable. The in-app table (`src/modules/ps5/features.ts`) is the single source; this table mirrors it.

| Capability | Status | Note |
|---|---|---|
| Import a PS5 save package you already have | Tested | Synthetic files only. Original untouched |
| Export a copy | Tested | Never overwrites; never into a game folder |
| Backup, verify, restore on this PC | Tested | Restoring does not write to a console |
| Identify GTA VI package by file name | Experimental | Name pattern is third-party reported |
| Compare by size and hash | Tested | File level |
| My Consoles (local labels) | Supported | Label, model, note only. No connection data |
| Transfer history | Tested | Records ModForge's own operations |
| Cloud status and consent-gated upload | Experimental | Tested locally with a test operation; no PS5 capability offered |
| Connect to / discover a PS5 | Research required | No documented PC-side Data Transfer interface; not built |
| Transfer to or from a console | Research required | Same; never tested on hardware |
| PS5 decrypt, resign, re-encrypt | Unavailable | Needs an authorised service or legitimate method. See AUTHORISED_PROCESSING.md |
| Character Studio, Vehicle Studio | Unavailable | No legitimate test data or verified structures |
| Save editing | Unavailable | No verified editable fields |
| GTA V PS5 | Research required | Later target |

## Connect PS5
The status ladder lists all eight states from the brief but only "Not connected" is real. The screen explains the blocker and offers the supported alternative: import a package you already have. Third-party precautions are listed and labelled unverified.

## Own processing technology
The architecture is in place (API, auth, queue, worker protocol, consent-gated desktop upload). The processing capability itself is not: an independent PS5 decrypt/resign engine cannot be built within the rules (no key extraction, no bypass, no forged authentication), and no authorised alternative exists yet. GarlicSaves is not a dependency and will not become one without permission (AUTHORISED_PROCESSING.md). Nothing is simulated.

## Hardware testing
The brief requires real authorised PS5 hardware testing before console functionality is marked complete. None has been done, so no console functionality is marked complete.

## Tests
Rust: `cargo test --workspace --exclude modforge` (consoles table, imports, backups, comparisons, report, upload gating). Service: `cargo test` in `services/save-cloud`. The UI was checked only as screenshots against a mocked native layer.
