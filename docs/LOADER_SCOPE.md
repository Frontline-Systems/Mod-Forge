# ModForge Loader: development scope

Status: **scope only. No loader code exists yet.** Nothing here has been built or tested.

## 1. Objective
An independent ModForge ASI loader (`dinput8.dll` proxy) that becomes part of our own stack: loader, runtime, native game API, scripting platform. GTA V Legacy, Story Mode, Windows x64 first.

Ultimate ASI Loader (v10.1.3, bundled today) stays as a **temporary development dependency**. It is not removed until the exit gates in section 9 pass and Joe approves.

## 2. Hard rules
1. **No anti-cheat or DRM bypass.** No hiding modules (no PEB unlinking, no header erasing), no patching of protection code, no touching BattlEye. If BattlEye is detected the loader loads nothing and says why.
2. **Never replace a user's existing loader without explicit approval and a verified backup** (hash-checked copy, restore tested, rollback on failure). Default behaviour is "leave it alone".
3. **Fail open.** Any loader fault must still let GTA V start, with DirectInput working. A broken plugin must never become a game that won't launch.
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

### 4.5 Diagnostics
- Log to `%LOCALAPPDATA%\ModForge\loader\loader.log` (size-capped rotation), plus a machine-readable `last-run.json` for Runtime Centre: loader version, game build fingerprint, edition, safe-mode state, plugin table, duplicate/conflicting-loader findings, BattlEye detection, timings.
- Written with plain Win32 file APIs, no logging crate that spawns threads.
- Runtime Centre shows the table and an "Export diagnostics" bundle (no personal data; paths use `%LOCALAPPDATA%` placeholders).

### 4.6 Safe mode and recovery
Modes: **Normal**, **ModForge only** (our runtime, nothing else), **Pass-through** (nothing loaded; DirectInput still works).
- Triggers: Runtime Centre switch; holding Shift at startup; a `safe.flag` file; and **crash-loop detection**: a `launch-in-progress` marker is written at start and cleared once the game has run 60 s or exits cleanly; two consecutive uncleared markers put the next launch in ModForge-only mode and say so in Runtime Centre. Thresholds are tunable and must be tested for false positives (force-quit, Alt+F4, task kill).
- Quarantine: a plugin that faults is recorded; Runtime Centre offers to disable it (rename to `.asi.disabled`, never delete) and re-enable.
- Recovery without ModForge running: the user can delete or rename `dinput8.dll` and the game starts normally. Documented in the test guide.
- Runtime Centre **Restore previous loader** (from the verified backup) and **Repair** work with the game closed.

### 4.7 Windows compatibility
- Windows 10/11 x64. Test elevated vs non-elevated, paths with spaces and non-ASCII characters, long paths, antivirus-installed folders, OneDrive-redirected documents, Steam / Rockstar Launcher / Epic installs of Legacy.
- Anything x86 is out of scope; the loader refuses 32-bit plugins with a clear diagnostic.
- Wine/Proton: not a target.

### 4.8 Compatibility target
"Existing supported ASI plugins" must be an explicit, finite list. **Joe to supply it** (section 10). Each entry gets a row in the compatibility matrix and a pass/fail in section 8. Not guessed here.
- Known to verify, not assume: some popular frameworks ship their own `dinput8.dll` that doubles as their loader (for instance a framework DLL it loads by name). If a framework relies on its own loader to start, replacing that loader could break it. This is flagged for the baseline and the matrix; whether we load such a framework DLL ourselves is a **decision for Joe** and a separate legal/behaviour check.

### 4.9 Runtime Centre integration
Existing engine (plan, approval, backup, verify, rollback, game-running block) is reused. New:
- Loader choice: *Ultimate ASI Loader (bundled, default)* or *ModForge Loader (experimental, opt-in)*.
- Switching shows a review: what is backed up (hash shown), what is replaced, how to restore. Needs explicit approval. A foreign loader (not ours, not the bundled Ultimate one) is **never** replaced silently; replacing it also requires a typed confirmation and a verified restore test of the backup.
- Update, Repair, Uninstall, Verify cover the new loader. Version of loader and runtime are in the same manifest and move together with the app.
- Switching back is one click and tested.

### 4.10 Distribution
- Built in the same GitHub Actions workflow, hashed into the manifest, bundled as a resource.
- **Authenticode signing:** an unsigned proxy DLL is likely to attract SmartScreen/antivirus warnings. Options (decision for Joe): obtain a code-signing certificate (a developer cost, not a user charge), or ship unsigned and submit to Microsoft's analysis portal for each release. Not decided; not required for scope sign-off.

## 5. Behaviour specification (what "compatible" means)
1. The game starts and DirectInput devices work exactly as without the loader.
2. `.asi` files in the three folders load in deterministic order, once each.
3. `InitializeASI` is called once where exported.
4. A plugin that cannot load never prevents others or the game from starting.
5. Every decision is explained in the log.
6. With the loader removed the game is unchanged.

## 6. Non-goals (v1)
Native game API, scripting host, in-game menu, hooks/patching helpers for plugin authors, plugin hot-reload, update-folder or virtual-file features, window-mode fixes, other proxy DLL names, Enhanced edition, 32-bit, Online.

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

## 10. Decisions needed from Joe
1. The finite list of ASI plugins that must work.
2. Frameworks that ship their own loader: support loading them, or document them as incompatible?
3. Code-signing certificate or unsigned plus analysis submission?
4. Confirm that the experimental loader is opt-in and Ultimate stays default until M8.
5. Who runs M0 (you, with the CI installer) and when.
