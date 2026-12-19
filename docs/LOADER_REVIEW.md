> **Historical note (v0.4.27):** ModForge no longer downloads, bundles or installs Ultimate ASI Loader, and there is no loader switch. ModForge uses only its own first-party ModForge Loader (experimental until its in-game stability tests pass). This document describes the earlier arrangement and is kept for provenance and licence history. See docs/RUNTIME_LOADER_REDESIGN.md.

# Ultimate ASI Loader: redistribution review (2026-12-18)

**Verdict: redistribution permitted under the MIT licence; bundled, pinned, notices included. Not legal advice** (the solicitor questions in `docs/LEGAL_QUESTIONS.md` are separate and concern game-side matters, not this licence).

## What was read (primary sources, not summaries)
| Item | Result |
|---|---|
| Official repo | github.com/ThirteenAG/Ultimate-ASI-Loader |
| Licence file | `license`: **MIT, "Copyright (c) 2023 ThirteenAG"**; full text saved verbatim at `third_party/ultimate-asi-loader/LICENSE` (SHA-256 `ceca73c504e39084b0b80d2a437aea9988313d1915418d3c629c3e4a8313f5a1`) |
| MIT condition | copyright and permission notice must be included in all copies or substantial portions. ModForge ships it in the installer, in the app (Runtime Centre → View licence and notices) |
| Pinned source revision | tag `v10.1.3`, commit `b0582c58b0464916077704111f091182b3abc99e` |
| Release asset | `Ultimate-ASI-Loader-NoPDB_x64.zip` from the **versioned** release `v10.1.3` (not a rolling `*-latest` tag) |

## What is compiled into the x64 `dinput8.dll`
Read from `premake5.lua` at the tagged commit; submodules checked out at the commits the tag pins, licence files read from each.
| Component | Licence | Notes |
|---|---|---|
| Ultimate ASI Loader (ThirteenAG) | MIT | the loader itself |
| MinHook | BSD-2-Clause | via `injector/minhook` |
| SafetyHook | Boost Software License 1.0 | via `injector/safetyhook` |
| Zydis (amalgamated, includes Zycore) | MIT | via `injector/zydis` |
| injector (ThirteenAG) | zlib-style | |
| Hooking.Patterns | MIT (Bas Timmer / NTAuthority et al.) | |
| miniz | MIT | |

Not in the **x64** DLL (Win32-only in the build file): libogg, libvorbis, d3d8to9 (earlier notes that listed them applied to the 32-bit build). Xidi is **not** included: the loader only loads a user-supplied `Xidi.64.dll`. `bddisasm` and `kananlib` are submodules but not referenced by the build. All licence texts are in `third_party/ultimate-asi-loader/THIRD_PARTY_NOTICES.txt`.

## Pin
- URL: `https://github.com/ThirteenAG/Ultimate-ASI-Loader/releases/download/v10.1.3/Ultimate-ASI-Loader-NoPDB_x64.zip`
- ZIP SHA-256 `97b80af427e39ddcebeafdbc476493ffd64b07217be74d165eb85cb524ba11f1` (downloaded twice, identical)
- `dinput8.dll` SHA-256 `500ef6a6faac49b79ffd116045720452adc8a40e4ee641a25e7cd1b4d1f07269` (2,568,416 bytes, PE32+ x64)
- The build refuses to bundle if either hash differs (tested). The loader is **unmodified**.
- The release's per-name zips (`dinput8-x64.zip`) exist only on the rolling tags, so they are not used.

## Behaviour review (source at the tag)
- No network code in the loader (only user-clicked links in its own dialogs). No telemetry or auto-update.
- Writes nothing to the game folder unless `[GlobalSets] DebugLog=1` is set by the user.
- Loads `*.asi` from the game folder, `scripts`, `plugins`, `update`. It has a crash-report and diagnostics dialog; this is its own feature, not ModForge's.
- The DLL carries an Authenticode signature (DigiCert-chained timestamp present). **The signature chain was not validated here.**

## Not verified (be honest)
1. **Not run against GTA V.** Upstream notes v9.7.1 fixed GTA V Legacy/Enhanced naming conflicts with other tools; this specific build has never been loaded by us in the game.
2. **Binary not reproduced.** We did not rebuild it from source (MSVC); we pin and hash the published asset. Source and binary correspondence is the upstream's word plus its public CI workflow.
3. **Signature chain** not validated; no antivirus scan was run. Windows SmartScreen/AV reaction to a proxy DLL is unknown.
4. **BattlEye**: community reports say it blocks ASI loaders. ModForge does not touch it; the test needs Rockstar's own Story Mode option (see the test guide).
5. Licence compliance is read from the files above, not confirmed by a lawyer.

## Updating the loader later
Change `scripts/loader.lock.json` deliberately: new tag, new zip and DLL hashes, re-read the licences and `premake5.lua` for new components, regenerate `THIRD_PARTY_NOTICES.txt`. Never point it at a rolling tag.
