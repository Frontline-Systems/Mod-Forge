# ModForge Loader: testing requirements

Companion to `docs/LOADER_SCOPE.md` (approved 2026-12-18; read its section 0 first). A test counts only when it ran on the stated target. Synthetic and compile-only results are labelled as such.

## Scope of the first phase
Phase 1 loads **only our runtime**. Tests marked *(phase 2)* involve third-party plugins and are not release blockers for phase 1; they run when third-party support is approved. Recovery, safe mode, backup and rollback tests (A7, A8, A11, B13 to B18, B20) are **release blockers**, run repeatedly, and any failure blocks. Nothing here claims containment of process-level crashes: those tests check detection and next-launch recovery, not that the game cannot crash.

## A. Automated (GitHub Actions `windows-latest`, real Windows, no game)
| ID | Test | Pass |
|---|---|---|
| A1 | Export-table equality: our `dinput8.dll` vs `System32\dinput8.dll` (names, ordinals) | identical |
| A2 | Host executable loads our DLL and calls `DirectInput8Create` | real DirectInput object returned, same HRESULT as the system DLL |
| A3 | Recursion guard: our DLL sits in the host's folder; real library resolved from System32 | no recursion, no hang |
| A4 | Loader-lock safety: no loads or threads in `DllMain` (instrumented host) | pass |
| A5 *(phase 2 for third-party; phase 1 runs it with fake plugins to test the loader's own robustness)* | Fake plugin suite: good ASI; x86 ASI; not-a-PE; missing dependency; `DllMain` returns FALSE; `DllMain` faults; `InitializeASI` faults; `InitializeASI` hangs past budget; huge/slow load | each outcome correct and logged; others still load; host never crashes |
| A6 | Ordering and discovery: three folders, mixed case, duplicates | deterministic, once each |
| A7 | Safe-mode state machine: Shift, flag file, switch, crash-loop counter, clean-exit clear, force-quit | table of expected states met; thresholds documented |
| A8 | Fail-open: loader init deliberately broken (bad log path, read-only folder, full disk) | DirectInput still forwarded; nothing thrown into host |
| A9 | Panic policy: forced panic in loader code | aborts the loader path, not the host |
| A10 | Paths: spaces, non-ASCII, long paths, UNC | all work |
| A11 | Install engine (extends existing 24+ tests): switch, restore, repair, uninstall, update with injected failure at every step | exact prior state restored; foreign loader never replaced without approval + verified backup |
| A12 | Bundle manifest: loader hash, version sync with app | mismatch refused |
| A14 | Conflict reporting: foreign `dinput8.dll`, other proxy DLLs, known framework files present | reported as potential conflicts; nothing replaced, nothing declared compatible |
| A15 | Modularity: `mf-loader` builds and tests without the desktop crates | pass |
| A13 | Static checks: no imports from anti-cheat or process-hiding APIs; denylist of API names in CI | pass |

## B. In-game (Windows machine, GTA V Legacy, Story Mode; run by Joe from the CI installer)
Pre-conditions every time: BattlEye off through Rockstar's own Story Mode option, one loader only, a restore point (copy of the game folder's non-asset files or Runtime Centre backup).

### Baseline (M0): current runtime with Ultimate ASI Loader. Required before any loader code.
| ID | Run | Record |
|---|---|---|
| B0 | Install via Runtime Centre; Verify; launch; reach the world | Connected within ~5 s? Runtime log; Runtime Centre diagnostics export |
| B1 | Optional, for evidence: set the loader's `DebugLog=1` (its own `global.ini`) for one launch | what started plugin loading and when (answers scope 4.3) |
| B2 | Three consecutive launches | consistency; time from launch to Connected |
| B3 | Close game cleanly, relaunch, then force-kill the game, relaunch | recovery behaviour, stale files |
| B4 | Uninstall; Verify; launch | game launches clean, loader behaviour as designed |
| B5 *(phase 2)* | Your listed ASI plugins one at a time, then together, with their own loader arrangement | baseline compat for each |
Store: Runtime Centre diagnostics, `runtime.log`, game build (Runtime Centre fingerprint), launcher type, Windows version, load order, startup timing (stopwatch is fine).

### Replacement loader (M2+). Each run repeated on the baseline's machine for comparison.
| ID | Run | Pass |
|---|---|---|
| B10 | Pass-through only | game starts; controller and keyboard work; time to world within baseline +/- noise |
| B11 | Our runtime under our loader | connects as in B0 |
| B12 *(phase 2)* | Each plugin on the compat list individually, then together | behaves as in B5 |
| B13 | Deliberate faulty plugin (supplied test ASI that crashes in init) | game starts, plugin quarantined, logged |
| B14 | Crash-loop injection: faulty plugin that crashes the game after load, three launches | third launch in ModForge-only mode, clear message |
| B15 | Shift-at-start safe mode; flag-file safe mode; Runtime Centre switch | each loads nothing but ours or nothing, as specified |
| B16 | Switch Ultimate to ModForge Loader to Ultimate through Runtime Centre | exact restore; hashes match originals |
| B17 | A foreign `dinput8.dll` present | not replaced without the approval and verified backup flow; restore works |
| B18 | Update with the game closed; update attempted with the game open | second refused |
| B19 | Soak: 2 hour sessions, two installs/machines | no loader-attributable fault |
| B20 | Delete our `dinput8.dll` by hand | game launches normally |

## C. Evidence required for each milestone sign-off
Commit hash, CI run link, hashes of tested binaries, machine/launcher/build details, logs, pass/fail per ID, and a list of anything not tested. No result is carried over to a new binary: a changed hash means rerun.

## D. What remains unverifiable from the build environment
Everything in section B, antivirus and SmartScreen behaviour, GTA V's use of DirectInput timing, and interaction with plugins we do not have. Section A runs on real Windows in CI but still never touches the game.
