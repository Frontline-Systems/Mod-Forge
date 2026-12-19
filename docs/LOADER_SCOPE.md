> **Historical note (v0.4.27):** ModForge no longer downloads, bundles or installs Ultimate ASI Loader, and there is no loader switch. ModForge uses only its own first-party ModForge Loader (experimental until its in-game stability tests pass). This document describes the earlier arrangement and is kept for provenance and licence history. See docs/RUNTIME_LOADER_REDESIGN.md.

# ModForge Loader: development scope

Status: **scope APPROVED by Joe (2026-12-18). Implementation of `crates/mf-loader` and its automated Windows tests was approved to start in v0.4.23 while the manual baseline tests (B2, B3a/b, B4, P1, D1) are still outstanding. Those baseline tests remain required before Ultimate ASI Loader is replaced as the default or the ModForge Loader is approved for public use.** See `crates/mf-loader/CHANGELOG.md` for what exists and `docs/LOADER_TEST_PLAN.md` §E for results, labelled simulated vs real.

## 0. Approved decisions (these override anything later in this document)
1. **v1 supports our own ModForge Runtime reliably, and nothing else.** Third-party ASI loading is deferred until the foundation is proven; it is a later, separately approved phase (sections 4.4, 4.8 and the third-party rows of the test plan describe that later phase).
2. **Frameworks that ship their own loader: detect and report potential conflicts only.** Never replace them automatically, never declare compatibility without a test.
3. **Ultimate ASI Loader stays the default** until our loader passes every required test (section 9).
4. **Signing:** unsigned development builds are fine for private testing. Code signing is investigated before any public distribution. ModForge will never tell users to disable antivirus or ignore security warnings.
5. **No guarantee that loader or plugin failures cannot crash GTA V.** Native code can cause process-level failures that cannot always be contained. Our promise is narrower: the loader tries to stay out of the way, records what happened, and recovers on the next launch.
6. **Recovery, safe mode, backups and rollback are tested thoroughly**, treated as release blockers, not extras.
7. **Modular and independently maintained:** the loader is its own crate, with its own version, tests, manifest entry and changelog, and a small stable interface to the rest of ModForge.
8. **Long-term:** Runtime Centre manages the whole scripting ecosystem (loader, runtime, native API, in-game menu, installed scripts). Not built now; section 4.9 keeps the design compatible with it.
9. **Wait for the baseline test before starting the replacement loader implementation.**

## 1. Objective
An independent ModForge ASI loader (`dinput8.dll` proxy) that becomes part of our own stack: loader, runtime, native game API, scripting platform. GTA V Legacy, Story Mode, Windows x64 first.

Ultimate ASI Loader (v10.1.3, bundled today) stays as a **temporary development dependency**. It is not removed until the exit gates in section 9 pass and Joe approves.

## 2. Hard rules
1. **No anti-cheat or DRM bypass.** No hiding modules (no PEB unlinking, no header erasing), no patching of protection code, no touching BattlEye. If BattlEye is detected the loader loads nothing and says why.
2. **Never replace a user's existing loader without explicit approval and a verified backup** (hash-checked copy, restore tested, rollback on failure). Default behaviour is "leave it alone".
3. **Stay out of the way.** The loader is built so its own faults do not stop GTA V starting, with DirectInput still working, and it must fall back to pass-through when it can. This is a design goal, **not a guarantee**: a faulting native plugin or the loader itself can still crash the process, and some failures cannot be caught or contained. What is guaranteed is detection and recovery on the next launch.
4. Story Mode only; no GTA Online features; no console features.
5. No keys or secrets of any kind in the loader.
6. Ultimate ASI Loader remains the shipped loader until the gates pass.

## 3. Independence and provenance
- Implemented from Microsoft's public documentation (DirectInput8Create, DLL loading, the PE format) and a **behaviour specification** (section 5) written from user-visible loader behaviour.
- **No code is copied from Ultimate ASI Loader**, and no hooking library is needed (see 4.3), so none of its dependency set is inherited.
- Disclosure: during the licence review I read that project's build file, release packaging script and readme. Its source tree has been deleted from the workspace. Implementation work must not open it. Record this in `docs/PROVENANCE.md` when implementation starts.
- Not legal advice; the MIT licence would permit reuse, but independence is the stated goal.

## 4. Design

### 4.1 Form
- Rust `cdylib`, new crate `crates/mf-loader`, target `x86_64-pc-windows-msvc`, static CRT (`+crt-static`) so there is no Visual C++ runtime dependency for users. (Existing `mf-ingame` is built for the gnu target in cross-checks; the loader gets MSVC because it must match the Windows ABI exactly.)
- Installed as `dinput8.dll` beside `GTA5.exe`. Other proxy names are out of scope for v1.

### 4.2 Proxy behaviour (must be exact)
- Export the same names as the system `dinput8.dll` (expected: `DirectInput8Create`, `DllCanUnloadNow`, `DllGetClassObject`, `DllRegisterServer`, `DllUnregisterServer`, `GetdfDIJoystick`). **The list is an expectation: a CI test parses the real `System32\dinput8.dll` export table and fails if ours differs** (names, ordinals).
- Load the real library by **absolute path from `GetSystemDirectoryW`**, never by bare name (a bare name would find ourselves in the game folder and recurse). Resolve each export once, forward calls unchanged, preserve return values and `GetLastError`.
- Nothing is done in `DllMain` beyond recording the module handle (loader-lock rules: no `LoadLibrary`, no threads waited on, no allocation-heavy work).

### 4.3 When plugins load
- **First call to `DirectInput8Create`** (outside the loader lock), guarded by a `Once`. No entry-point patching and no inline hooks in v1.
- **Open question, must be measured in the baseline:** that GTA V Legacy calls `DirectInput8Create` early enough, and when plugins need to exist relative to game start. Evidence comes from the baseline run (section 8, B0/B1). If it proves too late, the fallback is a dedicated init thread started on first call; any approach involving patching game or protection code is out.

### 4.4 Plugin discovery and loading
- Folders: game root, `scripts\`, `plugins\` (the behaviour existing plugins expect). Non-recursive in v1.
- Deterministic order: folders in that order, files sorted case-insensitively by name. Our own `modforge_runtime.asi` loads first.
- Per plugin, before loading: read the PE headers ourselves. Check machine is x64, is a DLL, and list its imports against files that can be resolved (missing dependency report). Skip with a diagnostic instead of calling `LoadLibrary` on something that cannot work.
- Load with `LoadLibraryExW` using a full path and a defined search order (plugin folder + game folder + system); no change to process-wide DLL search state that could affect the game.
- After load call the optional `InitializeASI` export once, if present (the convention our runtime already uses). Wrapped in SEH so a faulting plugin is recorded, not fatal.
- Per plugin record: path, SHA-256, size, PE facts, outcome (loaded / skipped / failed), Win32 error, exception code and address, time taken, initialize result.
- Hang guard: initialisation runs on the calling thread but with a watchdog; if a plugin exceeds a time budget the loader logs it and keeps going (a hung call cannot be cancelled, so this is detection and diagnosis, not recovery; documented).

### 4.5 Modularity and ecosystem fit (decisions 7 and 8)
- `crates/mf-loader` depends on nothing from the desktop app. It owns: proxy, host/launch bookkeeping, safe mode state, diagnostics file formats. Its public surface is a small versioned set of files (`loader.log`, `last-run.json`, `safe.flag`) and one exported info function; the desktop app never links against it.
- Own SemVer, own changelog, own manifest entry (name, version, hash, compat), updated and repaired independently of the runtime where the manifest says that is safe.
- Runtime Centre treats every shipped piece as a **component** with the same lifecycle (install, update, repair, uninstall, verify, diagnose). Today: loader (Ultimate, later ours) and runtime. Later: native API, in-game menu, installed scripts. Nothing beyond the first two is built now; this only fixes the shape so the install engine does not need redesigning.

### 4.6 Diagnostics
- Log to `%LOCALAPPDATA%\ModForge\loader\loader.log` (size-capped rotation), plus a machine-readable `last-run.json` for Runtime Centre: loader version, game build fingerprint, edition, safe-mode state, plugin table, duplicate/conflicting-loader findings, BattlEye detection, timings.
- Written with plain Win32 file APIs, no logging crate that spawns threads.
- Runtime Centre shows the table and an "Export diagnostics" bundle (no personal data; paths use `%LOCALAPPDATA%` placeholders).

### 4.7 Safe mode and recovery
Modes: **Normal**, **ModForge only** (our runtime, nothing else), **Pass-through** (nothing loaded; DirectInput still works).
- Triggers: Runtime Centre switch; holding Shift at startup; a `safe.flag` file; and **crash-loop detection**: a `launch-in-progress` marker is written at start and cleared once the game has run 60 s or exits cleanly; two consecutive uncleared markers put the next launch in ModForge-only mode and say so in Runtime Centre. Thresholds are tunable and must be tested for false positives (force-quit, Alt+F4, task kill).
- Quarantine: a plugin that faults is recorded; Runtime Centre offers to disable it (rename to `.asi.disabled`, never delete) and re-enable.
- Recovery without ModForge running: the user can delete or rename `dinput8.dll` and the game starts normally. Documented in the test guide.
- Runtime Centre **Restore previous loader** (from the verified backup) and **Repair** work with the game closed.

### 4.8 Windows compatibility
- Windows 10/11 x64. Test elevated vs non-elevated, paths with spaces and non-ASCII characters, long paths, antivirus-installed folders, OneDrive-redirected documents, Steam / Rockstar Launcher / Epic installs of Legacy.
- Anything x86 is out of scope; the loader refuses 32-bit plugins with a clear diagnostic.
- Wine/Proton: not a target.

### 4.9 Compatibility target
**Deferred (decision 1).** v1 loads only `modforge_runtime.asi`. When third-party compatibility is approved later, "existing supported ASI plugins" must be an explicit, finite list supplied by Joe, each with a compatibility-matrix row and a tested pass/fail. Not guessed here.
- **Frameworks with their own loader (decision 2):** Runtime Centre detects a `dinput8.dll` (or other proxy DLL) that is not ours or the bundled Ultimate one, and known framework files beside it, and **reports a potential conflict**. It does not replace, disable or load them, and it never says "compatible" without a recorded test. Detection extends the existing inspection (other proxies, existing mods) and is the only framework work in v1.

### 4.10 Runtime Centre integration
Existing engine (plan, approval, backup, verify, rollback, game-running block) is reused. New:
- Loader choice: *Ultimate ASI Loader (bundled, default)* or *ModForge Loader (experimental, opt-in)*.
- Switching shows a review: what is backed up (hash shown), what is replaced, how to restore. Needs explicit approval. A foreign loader (not ours, not the bundled Ultimate one) is **never** replaced silently; replacing it also requires a typed confirmation and a verified restore test of the backup.
- Update, Repair, Uninstall, Verify cover the new loader. Version of loader and runtime are in the same manifest and move together with the app.
- Switching back is one click and tested.

### 4.11 Distribution
- Built in the same GitHub Actions workflow, hashed into the manifest, bundled as a resource.
- **Private test builds may be unsigned** (decision 4). Before any public distribution, code signing is investigated (certificate options and cost, Microsoft submission, reputation). Until then ModForge never tells users to disable antivirus or dismiss warnings; if a warning appears, the guidance is to stop and report it to us.

## 5. Behaviour specification (what "compatible" means)
1. The game starts and DirectInput devices work exactly as without the loader.
2. `.asi` files in the three folders load in deterministic order, once each.
3. `InitializeASI` is called once where exported.
4. A plugin that cannot load never prevents others or the game from starting.
5. Every decision is explained in the log.
6. With the loader removed the game is unchanged.

## 6. Non-goals (v1)
Third-party ASI loading (deferred, decision 1), loading or replacing other frameworks' loaders, Native game API, scripting host, in-game menu, hooks/patching helpers for plugin authors, plugin hot-reload, update-folder or virtual-file features, window-mode fixes, other proxy DLL names, Enhanced edition, 32-bit, Online.

## 7. Milestones (each gated; none start without Joe's go-ahead)
| # | Milestone | Exit criteria |
|---|---|---|
| M0 | **Baseline: current runtime in-game with Ultimate ASI Loader** | Test plan B0 to B4 passed or failures understood. Required before any loader code is written |
| M1 | Spec and compat matrix | Joe supplies plugin list; matrix drafted; open questions in section 4.3 answered from baseline data |
| M2 | Pass-through proxy | CI export-table equality; Windows host test; in-game: game starts, input works, nothing loaded |
| M3 | Plugin loading and diagnostics | Fake-plugin suite green in CI; in-game: our runtime connects under our loader |
| M4 | Safe mode and recovery | State machine tests; crash-loop injection test in game; false-positive checks |
| M5 | Runtime Centre integration | Switch, restore, repair, uninstall, update, with failure injection |
| M6 | Compatibility matrix run | Every listed plugin passes or has a documented reason |
| M7 | Soak | Extended play sessions on at least two machines/installs |
| M8 | Decision | Joe approves making it the default; only then is the Ultimate dependency retired |

## 8. Risks
- GTA V may not call `DirectInput8Create` when we need (4.3). Unknown until measured.
- Anti-cheat and antivirus may react to any proxy DLL. Not bypassed; reported.
- Frameworks that rely on their own loader (4.8).
- Crash-loop heuristics causing false safe-mode entries.
- Rust `cdylib` on MSVC with static CRT and SEH: needs careful `extern "system"`, abort-on-panic across FFI, no unwinding into the game.
- Zero in-game evidence for any of our code so far.

## 9. Exit gates for dropping Ultimate ASI Loader
All of: M0 to M7 complete; compat matrix clean; Joe's explicit approval; one full release cycle in which the bundled-Ultimate path remained selectable as a fallback; Runtime Centre switch-back verified.

## 10. Decisions
Answered 2026-12-18: (1) plugin list deferred; v1 is our runtime only. (2) framework loaders are detected and reported, nothing more. (3) unsigned private builds are fine; investigate signing before public release; never advise disabling antivirus. (4) Ultimate stays default until all tests pass. (5) Joe runs the baseline; implementation waits for it.
Still open: the date of the baseline run, and the signing investigation (a separate research task, not started).

Original list, for reference:
1. The finite list of ASI plugins that must work.
2. Frameworks that ship their own loader: support loading them, or document them as incompatible?
3. Code-signing certificate or unsigned plus analysis submission?
4. Confirm that the experimental loader is opt-in and Ultimate stays default until M8.
5. Who runs M0 (you, with the CI installer) and when.
