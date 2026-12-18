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

## ASI loader redistribution review (2026-12-18) — result: NOT VERIFIED, so it stays a separate prerequisite
Confirmed from the project page: licence labelled "MIT" (file `license`); no THIRD_PARTY notices file; the page names libvorbis 1.3.7, safetyhook,
Hooking.Patterns, injector, d3d8to9 and Xidi with **no licence stated for any of them**; latest release v9.7.2 (a patch release; v9.7.1 fixed GTA V Legacy/Enhanced naming conflicts with Script Hook V and OpenRPF);
17 proxy DLL names supported (dinput8, dsound, version, winhttp, winmm, wininet, d3d9/11/12 …); download links shown use rolling tags (`x64-latest`).
Could NOT be confirmed (the licence file and releases pages were not reachable from the build environment):
1. the MIT text and copyright line (needed to ship the notice);
2. which of the named libraries are compiled into the release DLL and under what licences;
3. a versioned release asset whose SHA-256 can be pinned (rolling tags change, so they cannot be pinned).
**Pipeline is ready but switched off:** `scripts/loader.lock.json` has `redistributionVerified: false`. To enable: save the licence text under `third_party/ultimate-asi-loader/LICENSE`, review the bundled libraries, choose a versioned asset, record its SHA-256 and URL in the lock file, set the flag to true. The build then downloads the asset, refuses it if the hash differs, bundles `dinput8.dll` plus its licence, and refuses to build a manifest for a loader without a licence file.
**Never duplicate loaders:** ModForge adds a bundled loader only when no `dinput8.dll` exists; an existing one (Script Hook V's, Ultimate's, or any other) is never replaced. Other proxy DLL names are reported as possible conflicts.
