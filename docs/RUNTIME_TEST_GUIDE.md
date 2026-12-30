> **Historical note (v0.4.27):** ModForge no longer downloads, bundles or installs Ultimate ASI Loader, and there is no loader switch. ModForge uses only its own first-party ModForge Loader (experimental until its in-game stability tests pass). This document describes the earlier arrangement and is kept for provenance and licence history. See docs/RUNTIME_LOADER_REDESIGN.md.

# Runtime test guide — your own GTA V Legacy (Story Mode)

What this tests: **genuine in-game** loading, version/edition detection, the named-pipe link and the logs.
What it cannot test yet: reading or changing money. This build has **no native access** by design (see RUNTIME_DESIGN.md).
Synthetic tests (already passing in CI/dev): protocol, token handshake, guards, plugin lifecycle on a mock game. They prove the logic, not the game.

## Before you start
- Single-player only. Never go online with the runtime installed.
- Back up nothing special: the test adds one file and never touches saves. You can remove it from the Runtime Centre.
- Use **one** ASI loader. If Script Hook V's `dinput8.dll` is already in the game folder, that is a loader; do not add a second.

## Steps (one download: the ModForge installer already contains the runtime)
1. Close GTA V. In the Rockstar Games Launcher → Settings → Grand Theft Auto V, untick **BattlEye** (Rockstar's own Story Mode option). ModForge never changes this.
2. Install ModForge (the Windows test build) and open **Runtime Centre**. "Runtime package" should show the bundled version (matching the app) and a hash.
3. The ASI loader is included (Ultimate ASI Loader 10.1.3, MIT; "View licence and notices" shows the licences). You do not download anything. If a `dinput8.dll` is already beside `GTA5.exe` (Script Hook V's, for example), ModForge leaves it alone and uses it. Do not run two ASI loaders.
4. Click **Install Runtime**, read the plan (the files to be added, what is backed up, any warnings), then **Approve and install**. Click **Verify Installation**: both lines should read ok/other.
5. Start GTA V from the Rockstar launcher (not elevated), load Story Mode, wait until you are in the world.
6. Alt-tab to Runtime Centre. Within ~5 seconds it should say **Connected**.

Also worth trying (game closed): **Repair** after you rename or edit the installed `modforge_runtime.asi` (it should offer to restore it, with a backup); **Uninstall Runtime** (the file is moved out, a copy kept; your loader and other mods stay).
When GTA V is running, Install/Update/Repair/Uninstall are greyed out by design.

## What good looks like
- Connection: Connected; Edition: legacy; a build fingerprint is shown.
- Story Mode confirmed: No; Native access: Not available; Compatibility: Read-only. **That is correct for this build.**
- Diagnostics show "client connected".

## If it does not connect
Runtime Centre says: "Runtime not installed" / "No runtime is listening" / "token not written".
Send me the file `%LOCALAPPDATA%\ModForge\runtime\runtime.log` (it lists the process image, every loaded module name, whether an anti-cheat module was seen, and the exe fingerprint). Nothing in it is personal beyond your Windows user folder paths.

## Remove
Runtime Centre → **Uninstall Runtime** (game closed). Backups are kept under `%LOCALAPPDATA%\ModForge\runtime\backups`.

## Honest limits
- The anti-cheat check is a name heuristic. The log lets us check it against your real module list.
- Windows-side code (pipe, log, loader entry) has compiled but has never run in a real game until you do this.

## Why this run matters
This is baseline M0 for the planned ModForge Loader (see `docs/LOADER_SCOPE.md`, `docs/LOADER_TEST_PLAN.md`). Please note your Windows version, launcher (Steam/Rockstar/Epic), roughly how long Connected took, and whether you ran any other mods. Optional: for one launch, `DebugLog=1` in the loader's own `global.ini` makes it log what started plugin loading, which answers an open design question.

The full list of remaining baseline runs, with what to record, is in `docs/archive-0.4/BASELINE_REPORT.md`. If Install says Windows denied permission, use **Restart as administrator** in the review panel (it shows the normal Windows prompt). **Export diagnostics** writes a text report (personal folder/user names replaced) that you can send instead of screenshots.
