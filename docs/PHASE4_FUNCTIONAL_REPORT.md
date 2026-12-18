# Phase 4 functional report (v0.4.13)

## Headline
The shared edit engine exists and is tested, but **no real GTA V Legacy save value can be read or edited yet**. This is a hard blocker, not a scheduling one: no authorised real save has been available to this build environment, and the save payload is undocumented by Rockstar. Nothing was invented to get around it.

## Save editing (GTA V Legacy)
| Item | Status |
|---|---|
| Automatic detection of save folders / files (read-only) | Implemented; unit-tested on simulated folders; **not yet run on a real Windows install** |
| Header/length check against the third-party-reported layout | Implemented; labelled "not confirmed by Rockstar" |
| Reading actual values (money, health, skills, weapons, progress) | **Blocked** — needs a real sample and a lawful way to read the payload |
| Shared edit engine (stage, validate, diff, undo/redo, verified backup, temp write, atomic replace, re-verify, recover, game-running block, changed-on-disk block, Save As) | Implemented; 7 tests on a made-up format |
| Character Studio / Vehicle Studio / World & Progression writing | Locked, awaiting the above |
| Clothing, wardrobe, vehicle customisation, Send to Garage | Research required; not started because they depend on reading the payload |

### Real-save analysis (2 owner-supplied GTA V Legacy PC saves)
Header version/title offsets and 16-byte payload alignment confirmed; header check now returns "Matches" on both. Payload is block-encrypted (repeated identical blocks, identical across both saves). No values readable. Details: `SAVE_FORMAT_RESEARCH.md` §3a. Fixed a bug found by this: the header version was read little-endian (showed 16,777,216); it is now read big-endian (1).

### What unblocks it
1. ~~Real sample~~ Done. Result: encrypted payload.
2. Decide the payload route if it is encrypted (see `SAVE_FORMAT_RESEARCH.md` §3). ModForge will not extract keys from the game executable or port GPL code.
3. Then, one field at a time: confirm on a copy → register a format → enable that single field.

## Mod Installer and Repair Centre (already built; re-checked)
Installation tracking (`mods`, `managed_files`, `operations`), conflict detection (same file, duplicate content, several versions, missing requirements), automatic safety backups before install, transactional install with rollback, mod removal with original-file restoration, health scan, repair from stored copy, interrupted-operation recovery, update/rollback. All covered by automated tests on simulated game folders. **Never run against a real GTA V install** (see `PHASE4_TESTING.md`). Known limit: enable/disable is uninstall/install, not a per-mod toggle.

## Audit
- Every frontend API call has a registered backend command (111 calls checked); no orphaned handlers.
- No console/PS5 remnants in `src`; no TODO/FIXME markers.
- Clippy: auto-fixed what it could; 6 style-only warnings remain (argument counts, type complexity). No errors.
- Fixed earlier this phase: recently-opened used file dates; overflow at narrow widths; class clash breaking tables.

## Windows build for hands-on testing
Tag pushes from this environment keep failing, so a new workflow `windows-test-build.yml` builds an installer on every push to `main` and attaches it to the Actions run as a downloadable artifact (14 days). It creates **no release** and publishes nothing. Find it under GitHub → Actions → windows-test-build → Artifacts → `ModForge-windows-test-build`. The workflow itself has not been run yet; the first run is its test.

## Tests
`cargo test --workspace --exclude modforge`: 153 passed, 0 failed. `tsc --noEmit` clean. Windows cross-check clean.

## Remaining
Real-save analysis (blocked on a sample); native Windows testing of everything; per-mod enable toggle; style warnings.
