# ModForge Loader changelog
Versioning follows the app (`workspace.package.version`) for now; the loader has its own crate, tests and manifest entry (`modforgeLoader`).

## 0.4.23 — first implementation (EXPERIMENTAL, not default, not verified in a game)
- Independent `dinput8.dll` proxy: six exports identical in name to the system library, forwards each to `System32\dinput8.dll` by absolute path, return values untouched.
- No `DllMain`. First `DirectInput8Create` call (guarded by `Once`) runs the loader's own work.
- Loads only `modforge_runtime.asi` (game root, `scripts`, `plugins`; non-recursive). Other `.asi` files are reported, never loaded. Plugins are PE-checked (x64 DLL exporting `InitializeASI`) before `LoadLibraryExW`.
- BattlEye present → loads nothing. No hooking, patching or hiding (enforced by `tests/denylist.rs`).
- Diagnostics: `%LOCALAPPDATA%\ModForge\loader\loader.log` (size-capped) and `last-run.json`.
- Safe mode: `safe.flag` (normal / modforge-only / pass-through), Shift at startup, crash-loop detection with launch markers (2 unclean → ModForge-only, 3+ → pass-through).
- Runtime Centre: opt-in switch with verified backup + restore test, typed `REPLACE` for foreign loaders, rollback, undo. Ultimate ASI Loader remains the default.
- Known gaps: no SEH wrapper or hang watchdog; no quarantine of crashing plugins (not needed while only our runtime loads); not tested in GTA V.
