> **Historical note (v0.4.27):** ModForge no longer downloads, bundles or installs Ultimate ASI Loader, and there is no loader switch. ModForge uses only its own first-party ModForge Loader (experimental until its in-game stability tests pass). This document describes the earlier arrangement and is kept for provenance and licence history. See docs/RUNTIME_LOADER_REDESIGN.md.

# ModForge Core Runtime — design and feasibility (Phase 4.1)

## Honest status
| Part | Status |
|---|---|
| Host-side foundation (`crates/mf-runtime`): backend adapter trait, protocol framing, build/compat verdicts, Story-Mode and anti-cheat guards, plugin lifecycle, event bus, safe mode, diagnostics ring | **Implemented. Tested on a synthetic backend only (7 tests).** |
| In-game component (the thing that actually reaches GTA V) | **Not built. No independent integration exists yet.** |
| Named-pipe transport, Tauri commands, Runtime Centre UI | Not built. |
| Anything verified in a real game | **None.** |
Independence is NOT claimed. Until our own in-game component works, any live feature would need a temporary dependency behind `GameBackend`.

## Feasibility (what research found)
- Open-source script-hook replacements exist (OpenVHook and Give-Two ScriptHookV: GPL-2.0; OpenV: MIT, Enhanced; ScriptHookV CE: MIT, Legacy + Enhanced). So an independent runtime is technically achievable. We will not copy them (GPL, and independence); they show the approach works.
- ASI loading: Ultimate ASI Loader is open source (licence text still to be read before any use).
- Anti-cheat: Rockstar documents an official option to disable BattlEye for Story Mode. ModForge never disables, patches or evades it; it detects it and refuses to run if active.
- UK law (not legal advice): CDPA s.50B permits decompilation by a lawful user only where necessary for interoperability and the information is not otherwise readily available (s.50B(3)(a)), with s.296A stopping contracts overriding that; s.50BA covers observing/testing. The existence of public documentation and open-source hooks may weaken the "necessary" condition. Solicitor question before any exe analysis.
- Own build-specific knowledge (how to find the native dispatcher in a given exe build) can only come from analysing the owner's own exe on the owner's machine. Cannot be done in the build sandbox.

## Architecture
```
ModForge Desktop (Tauri)                       GTA V Legacy process (Story Mode)
  Runtime Centre UI ── Tauri cmds ──┐            ┌─ in-game component (ours, to be built)
  mf-runtime::Runtime<B: GameBackend>│  named pipe│    loader entry (ASI)
     compat verdict  plugins  events ├────────────┤    build detection + guards
     safe mode  diagnostics          │ current user    native-call layer (per-build data file)
                                     │  only          script scheduler (tick, lifecycle)
```
- Everything above the pipe is game-agnostic. A new game or edition = a new `GameBackend` + data files.
- Per-build knowledge lives in data files, not code. `BuildRegistry` ships empty; a build is added only after a real in-game test.
- Unknown build: read-only diagnostics, writes refused. Online / Enhanced / anti-cheat active: blocked.
- Writes are compare-and-set: the app sends what the user saw; the runtime refuses if the game differs, writes, reads back, and refuses to report success unless it stuck.
- Faults: 3 strikes isolates a plugin; others continue. Safe mode disables all plugins and refuses writes. Handler panics are contained.

## In-game component plan (needs owner's machine)
1. Loader entry via an open-source ASI loader (licence check first).
2. Detect exe build by fingerprint (`compat::fingerprint_file`); refuse unknown for writes.
3. Locate the native dispatcher from our own analysis of the owner's exe; store as per-build data.
4. Active character + one value via public native names (model/stat names hashed with our own joaat, no remembered constants).
5. Named pipe server speaking `protocol.rs`.
Gate: read value matches on-screen cash before any write is enabled; then change in game, normal save, restart, persists.

## Runtime Centre (UI, later)
Install/update/repair/remove runtime files; installed scripts with enable/disable; compatibility verdict; connection status; frame-time and fault counters; error log and crash reports (from the diagnostics ring); safe mode switch. Reuses existing Mod Installer/Repair backup machinery.

## Developer SDK (plan)
Manifest (`id`, `apiVersion`, `permissions`), lifecycle (`onLoad/onTick/onUnload`), event subscribe, menu registration, versioned runtime services. Permissions are enforced by the host (already modelled: `read.cash`, `write.cash`, `events`, `menu`). API version gate prevents silent breakage. Emergency Response is a separate optional plugin; core and menu do not depend on it.

## Blockers
1. No in-game component, and building it needs exe analysis on the owner's machine plus a solicitor's view on s.50B.
2. Licence texts for the ASI loader still to be read.
3. Each GTA update changes the build; per-build data must be re-verified.
4. Enhanced is out of scope until Legacy works.
