# Phase 4 testing

## Automated
```
cargo test --workspace --exclude modforge
npx tsc --noEmit
cargo check --target x86_64-pc-windows-gnu -p modforge
```
`crates/mf-installer/tests/installer.rs` (25 tests) uses temporary simulated GTA V Legacy folders. It never touches a real install.

## Controlled real-game test (manual, not yet done)
1. Work on a **copy** of the GTA V Legacy folder, or back up first with ModForge Backups.
2. Add the copy in the Game Library; prepare the mods folder (Game File Studio).
3. Make a harmless test mod: a zip with `modforge.json` and one text file such as `scripts/modforge-test.txt`.
4. Mod Installer: choose the zip, review the inspection, import, preview install, confirm. Check the file exists under `mods`.
5. Repair Centre: delete the file, scan (should be Damaged), repair, scan again (Healthy).
6. Import a second version, run an update, then restore the previous version.
7. Uninstall. The file is gone and any replaced originals are back.
8. Report anything unexpected with the Phase 3 diagnostics report.
Do not use mods with `.asi`, `.dll` or `.exe` files for this test.
