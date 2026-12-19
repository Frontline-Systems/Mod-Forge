> **Historical note (v0.4.27):** ModForge no longer downloads, bundles or installs Ultimate ASI Loader, and there is no loader switch. ModForge uses only its own first-party ModForge Loader (experimental until its in-game stability tests pass). This document describes the earlier arrangement and is kept for provenance and licence history. See docs/RUNTIME_LOADER_REDESIGN.md.

# Runtime dependency research (Phase 4.1) — read 2026-12-18

Method: repository front pages only (README/licence statements). Source files, LICENSE texts, THIRD_PARTY_NOTICES and the
projects' own docs were NOT read, so every licence row below is "as stated on the page", not verified from the licence file.

| | Ultimate ASI Loader | OpenV (rolling7ho) | ScriptHookV CE (L3Hong) |
|---|---|---|---|
| Licence (stated) | MIT (file `license`) | MIT | MIT for project code; third parties in THIRD_PARTY_NOTICES.md |
| Targets | Generic ASI loader; proxy names incl. dinput8.dll; README names GTA V/RDR2 for one setting | **Enhanced only** (`GTA5_Enhanced.exe`, build 1158.16) | Legacy 1.0.3889.0 and Enhanced 1.0.1158.16 |
| Maturity | 354 commits, 2.4k stars, 157 forks, CI | 10 commits, 0 stars, no releases | 3 commits, 0 stars, no releases, no named contributors |
| Provenance | Bundles/uses libvorbis, safetyhook, Hooking.Patterns, injector, d3d8to9 (their licences not stated on the page) | Not stated. Native map produced by dumping a running game. Needs MSVC ABI to match SHV's 24 mangled exports | Says SDK declarations are independently authored and no Alexander Blade/Rockstar files are bundled. **Does not say how native translation tables are produced** |
| Redistribution | MIT, so permitted with the licence notice; bundled third-party notices must travel with it | "redistributes no game assets or proprietary code" (own statement) | No game files; verify downloads against SHA256SUMS |
| Anti-cheat | Not mentioned | Refuses to run when BattlEye active (own statement) | Tells users to use the launcher's Story Mode setting |
| Fit for us | **Usable as the loader** (user-installed or bundled with notices) | No: Enhanced only, immature | **Not adoptable now**: unexplained table provenance, brand-new single-author repo, no releases |

## Conclusions
1. Loader: Ultimate ASI Loader is the only mature option. Before bundling: read its LICENSE and the licences of the libraries it ships.
   Until then ModForge does not bundle it; the user places it (see RUNTIME_TEST_GUIDE.md).
2. Native access: neither MIT hook is a safe dependency today. Running an unreleased DLL from an unknown maintainer inside the user's game is also a supply-chain risk.
   We do not copy their code or tables. The in-game component therefore reports `natives_available = false`.
3. Script Hook V's own dinput8.dll is also an ASI loader; two loaders in one folder conflict. The test guide says to use one.
4. Not verified: whether Ultimate ASI Loader works with the current Legacy build under the Rockstar launcher with BattlEye off. The test will show.

## ASI loader redistribution review (2026-12-18), final result: BUNDLED
Superseded the earlier "not verified" note. The licence text, copyright line, compiled-in libraries and a versioned asset were all read and pinned; see `docs/LOADER_REVIEW.md` for evidence, hashes and what remains unverified (never run in-game, binary not reproduced, signature chain not validated).
Summary: Ultimate ASI Loader v10.1.3 (MIT, Copyright (c) 2023 ThirteenAG), x64 `dinput8.dll`, pinned by ZIP and DLL SHA-256. Notices for MinHook (BSD-2), SafetyHook (BSL-1.0), Zydis (MIT), injector (zlib-style), Hooking.Patterns (MIT) and miniz (MIT) ship with it.
**Never duplicate loaders:** ModForge adds `dinput8.dll` only when none exists; an existing one (Script Hook V's, Ultimate's, any other) is never replaced. Other proxy DLL names are reported as possible conflicts. Uninstalling the runtime leaves the loader in place.
