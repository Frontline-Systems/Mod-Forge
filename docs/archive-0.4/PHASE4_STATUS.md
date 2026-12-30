> **Historical note (v0.4.27):** ModForge no longer downloads, bundles or installs Ultimate ASI Loader, and there is no loader switch. ModForge uses only its own first-party ModForge Loader (experimental until its in-game stability tests pass). This document describes the earlier arrangement and is kept for provenance and licence history. See docs/RUNTIME_LOADER_REDESIGN.md.

# Phase 4: Independent ASI Loader. Status and traceability

Brief received 2026-12-18 (v0.4.16 connected to GTA V Legacy on a real PC). This file maps every requirement in that brief to its state. **Nothing in the loader implementation has been started.** Reason: the brief and the approved scope (`docs/LOADER_SCOPE.md`, section 0, decision 9) both require the baseline stability tests to be completed first, and only a real Windows PC can run them.

## Gate: baseline (M0), see `docs/BASELINE_REPORT.md`
| Test | State |
|---|---|
| B0 first real run (0.4.14) | Passed, recorded |
| v0.4.16 connects on a real PC | Reported by Joe 2026-12-18; no diagnostics export attached, so not recorded as evidence yet |
| B2 three launches + time to Connected | **Not run** |
| B3a clean close and relaunch | **Not run** |
| B3b force-close and relaunch | **Not run** |
| B4 uninstall, verify, launch | **Not run** |
| P1 install without administrator rights, then restart as administrator | **Not run** |
| D1 Export diagnostics from a connected game | **Not run** |
| B1 loader debug log (optional) | Not run |
**Needed from Joe:** run B2, B3, B4, P1, D1 on v0.4.16 (about 30 minutes) and send the diagnostics text file(s) plus stopwatch times. Then implementation starts.

## Requirement map
| Brief requirement | State |
|---|---|
| Complete and record baseline tests | Waiting on Joe (above) |
| `mf-loader` crate, own `dinput8.dll`, no copied source | Not started (gated). Clean-room rules and provenance plan in scope section 3 |
| Build automatically with ModForge, bundled in installer, independent versioning | Not started. Build script, manifest and installer-contents CI check already exist and will be extended |
| Runtime Centre: component list distinguishing first-party / third-party / planned | **Done** (this commit): ModForge ASI Loader (in development), Core Runtime, Ultimate ASI Loader (third-party, temporary default), Native Game API / In-game Menu / Script Framework (planned) |
| Per-component installed version, latest version, compatibility, controls, diagnostics | Runtime and Ultimate loader: partly (existing Manage runtime and Advanced details). ModForge loader: not started. Planned components: display only, no controls |
| Loader selection | Not started (needs the loader to exist). Design: scope 4.10 |
| Install, update, repair, uninstall, verified backups, rollback, administrator prompt | Exists for runtime and bundled Ultimate loader (tested); extends to the new loader later |
| Safe mode, pass-through, crash-loop recovery, bounded logs, diagnostic export | Runtime-side safe mode, bounded log and export exist. Loader-side pre-launch safe mode and pass-through: not started |
| Existing loader conflict detection | Exists (other proxy DLLs, existing mods reported, never replaced) |
| Never bypass anti-cheat; Story Mode only; no antivirus advice; code signing investigation | Rules hold. Signing investigation not started (open) |
| Test suite: export compatibility, startup, connection, repeated launches, restart, uninstall/reinstall, safe mode, conflicts | Defined in `docs/LOADER_TEST_PLAN.md`; none run for the new loader. Simulated tests will be labelled as such |
| Completion: GTA V Legacy → ModForge ASI Loader → ModForge Core Runtime → ModForge Desktop on a real PC | Not achieved. Ultimate ASI Loader stays default |

## Unresolved / untested (honest list)
- Whether GTA V Legacy calls `DirectInput8Create` early enough for the planned load point (answered by B1 or by the first real loader test).
- Behaviour of every code path added after 0.4.14 (log fixes, administrator flow, diagnostics export, redesign) on real Windows is unverified beyond the user's report that 0.4.16 connects.
- Code signing, SmartScreen and antivirus behaviour for an unsigned proxy DLL.
- Reproducibility of the bundled third-party loader binary and validation of its signature chain.


## Update (0.4.17)
- D1 passed on 0.4.16; evidence in BASELINE_REPORT. Log fix confirmed on a real PC.
- 0.4.17: timestamps, per-launch logs, dinput8 full paths, previous logs in export, static C runtime.
- Loader implementation has **not** started. Gate: B2, B3a/b, B4, P1 recorded.
