# Runtime test guide — your own GTA V Legacy (Story Mode)

What this tests: **genuine in-game** loading, version/edition detection, the named-pipe link and the logs.
What it cannot test yet: reading or changing money. This build has **no native access** by design (see RUNTIME_DESIGN.md).
Synthetic tests (already passing in CI/dev): protocol, token handshake, guards, plugin lifecycle on a mock game. They prove the logic, not the game.

## Before you start
- Single-player only. Never go online with the runtime installed.
- Back up nothing special: the test adds one file and never touches saves. You can remove it from the Runtime Centre.
- Use **one** ASI loader. If Script Hook V's `dinput8.dll` is already in the game folder, that is a loader; do not add a second.

## Steps
1. Close GTA V. In the Rockstar Games Launcher → Settings → Grand Theft Auto V, untick **BattlEye** (Rockstar's own Story Mode option). ModForge will not change this for you.
2. Get an ASI loader if the game folder has no `dinput8.dll`: download **Ultimate ASI Loader** (dinput8 build, x64) from its GitHub releases page (ThirteenAG/Ultimate-ASI-Loader) and put `dinput8.dll` beside `GTA5.exe`. (MIT licensed; ModForge does not bundle it yet.)
3. Install ModForge (Windows test build), open **Runtime Centre**. Check "GTA V Legacy folder" and "ASI loader" read correctly.
4. Click **Install runtime from file…** and choose `modforge_runtime.asi`.
5. Start GTA V from the Rockstar launcher (not elevated), load Story Mode, wait until you are in the world.
6. Alt-tab to ModForge → Runtime Centre. Within ~5 seconds it should say **Connected**.

## What good looks like
- Connection: Connected; Edition: legacy; a build fingerprint is shown.
- Story Mode confirmed: No; Native access: Not available; Compatibility: Read-only. **That is correct for this build.**
- Diagnostics show "client connected".

## If it does not connect
Runtime Centre says: "Runtime not installed" / "No runtime is listening" / "token not written".
Send me the file `%LOCALAPPDATA%\ModForge\runtime\runtime.log` (it lists the process image, every loaded module name, whether an anti-cheat module was seen, and the exe fingerprint). Nothing in it is personal beyond your Windows user folder paths.

## Remove
Runtime Centre → **Remove runtime** (game closed). The file is moved to `%LOCALAPPDATA%\ModForge\runtime\removed`.

## Honest limits
- The anti-cheat check is a name heuristic. The log lets us check it against your real module list.
- Windows-side code (pipe, log, loader entry) has compiled but has never run in a real game until you do this.
