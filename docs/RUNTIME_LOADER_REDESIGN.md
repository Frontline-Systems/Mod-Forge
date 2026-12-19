# v0.4.27: first-party loader, one install action, Live black-screen work

**Status: nothing here is verified on a real GTA V installation yet. Neither issue below may be called resolved until it is.**

## 1. Loader and runtime
- ModForge uses only its own ASI loader (`dinput8.dll`, crate `mf-loader`). It is **experimental** until the outstanding in-game stability tests (docs/LOADER_TEST_PLAN.md) pass.
- Ultimate ASI Loader is no longer downloaded, bundled or installed; `scripts/loader.lock.json` is gone; the loader switch UI and commands are removed. Historical licence notices and provenance remain under `third_party/ultimate-asi-loader/` and docs/PROVENANCE.md.
- Loaders are classified as: missing, ModForge (current), ModForge (older build, recognised by record or by its embedded markers), foreign. An older ModForge loader is updated; a foreign one is **never** replaced silently: migration needs a typed `REPLACE`, a verified backup that is test-restored, and rolls back on any failure. Nothing is deleted.
- One action (`runtime_auto_plan` / `runtime_auto_apply`) installs or updates the loader and the Core Runtime together, with the game closed and after the person approves the plan. Loader first, runtime second; if the runtime step fails the loader and its record are put back.

## 2. Verifying what is really loaded
- The runtime reports `{version, sha256, path, pid, startedAt, overlayBuild}` in its status reply and writes `%LOCALAPPDATA%\ModForge\runtime\loaded.json`.
- The app compares that with the bundled and installed hashes (`mf-runtime::loaded::judge`): loaded-current, loaded-older, loaded-unreported (0.4.26 and earlier send nothing, so they read as outdated), file-changed-since-load, not loaded, last-session.
- "Verified" is shown only when a live runtime reports the bundled hash.

## 3. Black screen: what was investigated (code reading only)
Likely causes, in order, none confirmed on hardware:
1. Saved preferences from v0.4.25 stored `inputMode: "focus"`, and v0.4.26's new poll default never overrode it. Focus mode takes the foreground from a borderless game. **Fix:** saved focus mode is treated as poll unless the person chose it (`focusChosen`).
2. An out-of-date `modforge_runtime.asi` stayed in the game folder because nothing updated it and an older ModForge loader was classed as foreign. **Fix:** the update path above, plus the loaded-version check.
3. Exclusive fullscreen: a topmost window can minimise or blank the game. The menu warns when GTA V's settings.xml indicates it (mapping documented by the community, not verified by us).

Mitigations: `WS_EX_NOACTIVATE`, per-pixel-alpha layered window, no focus steal in poll mode.

**Diagnostics:** `live\status.json` (schema 2: runtime version, overlay build, window rect/styles/monitor/foreground flags, display mode, render timings, last open), runtime.log, and the diagnostics export.

**Automatic recovery** (`mf-live::health`): while the menu is open it watches for the game window being minimised, not responding, changing, the sampled screen area going black for 3 samples (only if it was not black at open), repeated draw failures, or repeated internal errors. On a trip it hides the overlay, restores the game window if minimised, closes the menu and writes `live\overlay-disabled.json`. The overlay stays off until the person re-enables it (Runtime Centre, Recovery tab, or Settings, In-game menu) or deletes that file.

**Alternative rendering (not adopted):** drawing from inside the game's graphics pipeline (hooking Present) would avoid window composition problems but means hooking and patching the game process. That is outside what ModForge will do (no executable patches, nothing near anti-cheat), so the separate-window overlay stays. Further fallbacks under consideration: a reduced non-layered window, or showing the menu only in the Desktop app.

## 4. Real-game checklist (Joe)
1. Pull, tag `v0.4.27`, install the build, close GTA V.
2. Runtime Centre, Overview: press the single button; approve the plan (type `REPLACE` only if offered and you accept it).
3. Start GTA V Legacy (Story Mode, borderless). Overview should say Verified with v0.4.27. If it says outdated or unreported, the old file is still loading.
4. Open the in-game menu. Game must stay visible and running. If it goes black, send: `%LOCALAPPDATA%\ModForge\live\status.json`, `overlay-disabled.json` if present, runtime.log, Export diagnostics, loader `last-run.json`/`loader.log`, and a screenshot.
5. Test the recovery: after a trip, re-enable from the Recovery tab.
