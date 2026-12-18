# Phase 4.1 — Live Game Editor: feasibility and blockers

Status: **research only. No live code written. Nothing tested in a real game.** Offline Save Studio is untouched.

## Chosen shape (proposal, awaiting owner approval)
ModForge Core Runtime = a small ASI plugin (our own Rust cdylib) loaded by Script Hook V inside GTA V Legacy Story Mode.
It exposes a tiny local protocol (named pipe, current-user only, no network) that the ModForge app talks to.
Modules inside the runtime: transport, session (game/edition/online guard), natives wrapper, features (money first).
Later: in-game menu and Live Sync are further modules, not rewrites.

## Dependencies
| Component | Licence | Notes |
|---|---|---|
| Script Hook V (Alexander Blade) | Freeware, closed source; terms text NOT yet read | Closes the game if the player goes online. Pinned to exact game builds. |
| ScriptHookVDotNet (and Enhanced fork) | zlib | Needs SHV and .NET Framework 4.8. Not required if the runtime is native. |
| SHV SDK headers | Not yet read | Needed to call SHV's exports. Redistribution terms unknown. |
| Own runtime / protocol | ModForge | Ours. |

## Blockers (in priority order)
1. **BattlEye.** Community reports: BattlEye stops the ASI loader/SHV loading; users switch BattlEye off in the Rockstar launcher for single player. No Rockstar statement found. ModForge must not disable, patch or hide BattlEye; at most it can tell the user about the launcher's own setting. Owner decision needed.
2. **Script Hook V terms.** Redistribution, linking and SDK terms not read. Until confirmed ModForge bundles nothing and links users to the official page.
3. **Build pinning.** SHV supports specific exe builds; after a GTA update live editing stops until SHV updates.
4. **Money stat name unverified.** Per-character stat prefixes SP0/SP1/SP2 for player_zero/one/two are documented (FiveM forum); the money stat name itself is not confirmed from a source. Plan: read first, compare with the on-screen cash, write only if equal.
5. **Active character** will use our own joaat of the model names, not remembered hash constants.
6. **No real testing possible in the build environment**; every in-game step is owner-run.

## Safety rules for the runtime
Story Mode only (refuse if online, or if any online session flag is seen); read-before-write; every write logged and undoable; no key material; no process memory access from the app; pipe restricted to the current user.
