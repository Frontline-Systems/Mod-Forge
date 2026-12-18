# Baseline report (M0): ModForge Runtime with Ultimate ASI Loader

Purpose: the working baseline that any replacement loader is compared against (`docs/LOADER_SCOPE.md`, `docs/LOADER_TEST_PLAN.md`). The independent loader does **not** start until this baseline is complete and reviewed.

## Test B0: first real in-game run. PASSED
Run by Joe, 2026-12-18, around 16:02 local. Evidence: Runtime Centre screenshot (the only evidence so far; the diagnostics export did not exist yet).

| Item | Observed |
|---|---|
| App / bundled runtime | ModForge 0.4.14, runtime 0.4.14 ("matches this app") |
| Runtime ASI hash (CI-built) | `80e133e8c184f116a474…` |
| Bundled loader | Ultimate ASI Loader 10.1.3 (MIT), hash `500ef6a6faac49b79ffd…` = the pinned value |
| Game | GTA V Legacy, folder `D:\Grand Theft Auto V Legacy`, `GTA5.exe` running |
| Installed | Runtime "Installed, matches this version (v0.4.14)"; loader "ModForge's bundled loader" |
| Verification | `modforge_runtime.asi`: ok. `dinput8.dll`: ok (both "Matches the bundled copy") |
| Connection | **Connected** |
| Edition (from file name) | legacy |
| Game build fingerprint | `014ae251fc4f7470…` (first real Legacy fingerprint we have) |
| Story Mode confirmed | No (not confirmable in this build; expected) |
| Anti-cheat module seen (heuristic) | No |
| Compatibility verdict | Read-only; "Story Mode has not been confirmed in-game, so writes stay off" (expected, correct) |
| Safe mode | Off |
| Runtime log | `runtime 0.4.14 started; native access unavailable in this build`, then repeated `client connected` / `client disconnected` pairs |

What this proves: the bundled installer path, hash verification, loader bundling, ASI loading through Ultimate ASI Loader v10.1.3, the named-pipe token handshake and read-only status all work on a real machine. What it does **not** prove: anything about reading or writing game values (still unavailable by design), other machines/launchers, or time-to-connect (not recorded).

### Install permission failure (observed, cause not yet confirmed)
First install attempt failed with **Windows error 5 (access denied)**; it succeeded when ModForge ran as administrator.
- Consistent with the game folder (a second drive, `D:\`) not being writable by a standard user. Not confirmed: Windows folder protection or other software could also produce error 5. We did not capture which.
- Unknown whether the failed attempt left anything behind. Its design is to roll back (tested with injected failures), and the files verified clean afterwards; new builds now also report and clean leftover temporary install files.
- Fixed in 0.4.15 (below). Real-world behaviour of the fix is untested.

## Investigation: repeated "client connected / disconnected"
**Not a connection fault. Two causes, one of them a real bug.**
1. **Expected:** Runtime Centre refreshes every 5 s and opens a new pipe connection for each refresh (hello, status, close). The runtime logged every one of them. So a pair every 5 s is normal for an open Runtime Centre.
2. **Bug:** after every connection the runtime wrote its **last five in-memory log lines** to `runtime.log`, newest first, whether or not they had been written before. Old lines were re-written repeatedly and out of order, and the file had no size limit (it would grow for as long as the page stayed open).

Fixed in 0.4.15 (unit-tested, not yet run in-game):
- A reconnect within 60 s of the previous client leaving is the same session and is not logged again; it logs once when a client appears and once when it leaves.
- Each log line is written exactly once, in order.
- `runtime.log` rotates at 512 KB (previous file kept as `runtime.log.1`).
- The startup line is written immediately instead of waiting for the first connection.
Not changed (deliberately): the 5 s refresh and one-connection-per-refresh. A persistent connection is possible later but adds complexity without a current need.

## Installation permissions: what changed in 0.4.15
- **Write check before anything changes:** when you plan an action, ModForge creates and deletes a tiny test file in the game folder. If Windows refuses, nothing is touched, no backup folder is created, and the review panel says so in plain words.
- **"Restart as administrator"** appears only in that case. It shows the normal Windows permission prompt; ModForge closes only if you accept. If you decline, nothing has changed. If it is already running as administrator and still blocked, it says something else is blocking the folder and points to Export diagnostics.
- **No always-admin requirement:** ModForge keeps running with standard rights otherwise. The Runtime Centre shows which mode it is in.
- **Plain-language errors** for access denied (5), file in use (32/33), disk full (112) and not found (2/3) in place of "os error N".
- **Leftover temp files** from an interrupted install (only our two exact temp names) are reported and removed on the next install/update/repair.
- **The 5-second refresh no longer touches the game folder** (the write check only runs when planning).
- Deliberately **not** included: any advice to turn off antivirus or other protection.
- Note: if a different administrator account approves the prompt, Windows may use that account's data folder, so backups/records would be in its `%LOCALAPPDATA%`. Same account (the normal case) is unaffected.

## Remaining baseline tests (to be run by Joe on the 0.4.15 build)
Keep **one** change per run. Write down the Windows version, launcher (Steam/Rockstar/Epic) and anything else installed in the game folder.
Before each run, close GTA V and the Rockstar launcher; BattlEye off via Rockstar's own Story Mode option.

| ID | Do | Record |
|---|---|---|
| B0 | Done (above) | |
| B1 *(optional)* | Once only: in the loader's own `global.ini` beside `dinput8.dll`, set `[GlobalSets]` then `DebugLog=1`. Launch, reach the world, close. Then remove the line | the generated `dinput8.log`: what started plugin loading and when. Answers the main open design question (scope 4.3) |
| B2 | Launch Story Mode three times in a row (close the game cleanly between). Each time: stopwatch from pressing Play to "Connected" in Runtime Centre | three times; Export diagnostics after the third |
| B3a | Close the game cleanly, relaunch | connects again? anything stale in Runtime Centre? |
| B3b | Force-close GTA V from Task Manager while connected, relaunch | connects again? log lines |
| B4 | Game closed. Runtime Centre, then Uninstall Runtime, then Verify Installation, then launch | game starts normally; Verify shows runtime missing; loader stays (by design); no stray files |
| P1 | Permission flow: with ModForge running normally (not as admin) and game closed, Install Runtime | expect the "Restart as administrator" screen if the folder needs it; accept the prompt, install again, Verify |
| D1 | Export diagnostics (Runtime Centre) while connected | send me the text file; it replaces screenshots |
| B5 *(phase 2)* | Third-party plugins | not needed now (decision 1) |

How to run P1: B4 first (uninstall), then P1 is a clean reinstall, so the order is B2, B3a, B3b, D1, B1 (optional), B4, P1.

## Status
| ID | Status |
|---|---|
| B0 | **Passed** |
| B1 | Not run (optional) |
| B2 | Not run |
| B3a / B3b | Not run |
| B4 | Not run |
| P1 | **Not tested.** The first export shows ModForge ran as administrator, so the non-admin flow was not exercised |
| D1 | **Passed** (0.4.16, Windows 10 22H2). Evidence below |
| B5 | Deferred (phase 2) |

M0 is complete when B2, B3, B4, P1 and D1 are done and reviewed. Only then does implementation of the ModForge loader begin.


## D1 evidence: first real diagnostics export (app and runtime 0.4.16)
Facts read directly from the export:
- Windows 10.0.19045 (22H2). ModForge ran as administrator (so P1 is untested). GTA5.exe running from `D:\Grand Theft Auto V Legacy`.
- Runtime 0.4.16 `current`, loader `bundled`, both files verify. Build fingerprint unchanged from B0. Anti-cheat module not seen. Writes off.
- Two separate 0.4.16 launches are in the log. Each has exactly one "client connected" and one "client disconnected" line while Runtime Centre was polling, so the log-noise fix (0.4.15) is **confirmed on a real PC**. The ~280 older lines above them are 0.4.14 spam that was never cleared.

Observations (module lists give names only, so these are "consistent with", not proof):
- `DINPUT8.dll` appears twice in the module list: once early (static imports) and once later, after Comctl32. That fits GTA5.exe importing dinput8 so the game-folder proxy is loaded at process start, with the proxy then loading the real System32 copy. `modforge_runtime.asi` appears near the end.
- `VCRUNTIME140.dll` is loaded after our ASI: the runtime links the dynamic C runtime. A PC without the redistributable could fail to load it.

Gaps found and addressed in 0.4.17: log lines had no timestamps (B2 timing not derivable), the old log flooded the export tail, no full paths for dinput8.dll, no previous-launch logs. 0.4.17 adds UTC timestamps, a fresh log per launch (keeping two previous), full paths and load-order positions of dinput8.dll / our ASI, previous-launch logs in the export, and a static C runtime build (hard CI check in the Windows test build).

Still required before the loader starts: B2, B3a, B3b, B4, P1 (as non-admin), and a D1 re-export on 0.4.17.

## First independent-loader integration test (2026-12-18, v0.4.24)
Reported by Joe from his Windows PC with a Runtime Centre screenshot: GTA V Legacy launched successfully using the **ModForge Loader (experimental)**; the Core Runtime initialised in **4 ms** and the connection showed **Connected**; safe mode was **off**; Getting-started checklist all green.
**Recorded as:** the first successful independent loader integration test. **Not** recorded as complete: repeated-launch stability, crash-loop and safe-mode recovery, restoring Ultimate ASI Loader after use, behaviour alongside other mods, long sessions, and the older baseline tests (B2, B3a/b, B4, P1, D1). Ultimate ASI Loader remains the default and the fallback. `last-run.json` and `loader.log` from this run were not available to attach.
