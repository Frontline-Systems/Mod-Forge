# Save format research (PC)

Status key: **Implemented** (in the app, tested on synthetic data) · **Tested** (verified on an authorised real save copy) · **Experimental** · **Research required** · **Unavailable**.

Rules: no GPL/third-party tool code is ported; no offsets, IDs, outfit, vehicle or garage values are taken from memory or guessed; every claim below names its source or says it is unverified. Nothing here is "Tested" yet because no real-game test has been run by the project owner (see `PC_TESTING.md`).

## 1. What is established (official sources)

| Fact | Source | Status |
|---|---|---|
| RDR2 PC save files are under `C:\Users\<user>\Documents\Rockstar Games\Red Dead Redemption 2` | [Rockstar Support: clean install of RDR2 on PC](https://support.rockstargames.com/en-US/articles/7tvyey2iiQKY7Nkkw16lBn/how-to-perform-clean-install-of-red-dead-redemption-2-on-pc) | Implemented (detection, read-only) |
| GTA V Legacy → Enhanced story-save migration is an *online* process (Upload Save Game in Legacy, Download Save Game in Enhanced), PC-to-PC only; one upload per account; no sync afterwards; uploads kept 90 days | [Rockstar Support: migrating a Story Mode save](https://support.rockstargames.com/articles/mmRgMVfuQC3xNzXK4Cq9b) | Informational |
| The same article gives **no** folder path for Legacy or Enhanced saves | same | — |
| Legacy and Enhanced are separate games | same | Implemented (editions kept separate everywhere) |

Consequences for ModForge: the two GTA V editions are never merged; ModForge does not copy a Legacy save into an Enhanced folder (that is Rockstar's account-based migration, not a file copy); the Enhanced save folder in ModForge is a *candidate* path and is shown as "not found" unless it exists.

## 2. Save locations used by ModForge

| Game | Folder searched (read-only) | Status |
|---|---|---|
| GTA V Legacy | `Documents\Rockstar Games\GTA V\Profiles\<profile folder>\SGTA5xxxx` | Implemented. Community-documented (Steam/Epic support threads and guides); not stated by Rockstar. Treated as *Experimental* until confirmed on a real install. |
| GTA V Enhanced | `Documents\Rockstar Games\GTAV Enhanced\Profiles\…` | **Research required** — path is a candidate; confirm on a real install. |
| RDR2 | `Documents\Rockstar Games\Red Dead Redemption 2\Profiles\<profile folder>\SRDR3xxxx` | Folder: official. `Profiles`/file naming: community-documented, Experimental. |

The profile folder is shown exactly as named on disk; ModForge does not interpret it. The "slot" shown in Save Studio is derived from the trailing digits of the file name and is labelled "from file name".

## 3. File structure and encryption

- Neither game's save payload is documented by Rockstar. Community tools describe a header followed by encrypted data; **ModForge does not decrypt anything**, and does not store or ship keys. Header fields ModForge shows are labelled "reported by third-party tools; not confirmed by Rockstar".
- Because the payload cannot be read, no value (money, health, weapons, skills, progress, clothing, vehicles) can be displayed or edited. All such controls are locked.
- **Research required:** whether a lawful, documented route to read the payload exists. Candidate routes, each needing the owner's decision: (a) an official/permissive-licence specification from Rockstar or a licensor; (b) clean-room analysis of the owner's own saves; (c) a licensing enquiry to the authors of existing GPL tools (the owner decided not to port GPL code).

### 3a. Findings from two real GTA V Legacy PC saves (owner-supplied copies, analysed read-only)
Files: `SGTA50000` (566,968 bytes) and `SGTA50015` (566,328 bytes). The files themselves are not stored in the repository.

| Observation | Result | Status |
|---|---|---|
| Bytes 0–3 | `00 00 00 01` in both (value 1 if big-endian; the earlier little-endian reading, 16,777,216, was wrong) | **Tested** on 2 files |
| Bytes 4–0x103 | UTF-16LE save title, zero-padded (e.g. "The Last One (100.0%) - 07/27/24 17:42:15"; the autosave adds an "(Autosave)" prefix) | **Tested** on 2 files |
| Bytes 0x104–0x107 | Big-endian Jenkins one-at-a-time hash of the 256-byte title field, seed 0x9DBEE6 (algorithm from public research, reproduced independently on both saves; ModForge now verifies it) | **Tested** on 2 files |
| Payload from 0x108 | Length is a multiple of 16 in both (35,419 and 35,379 blocks) | **Tested** on 2 files |
| Payload structure | 20,019 of 35,419 (and 20,725 of 35,379) 16-byte blocks are exact repeats; the single most common block (11,421 / 13,252 times) is **identical in both saves** | **Tested** |
| Payload tail | The final ~30% of the file is uniformly random-looking (entropy 7.99 bits/byte); the earlier part is 4–7 bits/byte | **Tested** |

What this means: repeated identical blocks that also match across two different saves is the signature of a block cipher used without chaining (each 16-byte block encrypted independently with one key shared by both files), so the payload is encrypted, not merely compressed. This agrees with community descriptions. It does **not** reveal any value, and it does not give the key. ModForge will not extract a key from the game executable.

The header check now passes on both real files ("Matches"). Everything beyond the header remains unreadable, so editing remains unavailable.

Decision for the owner: without a lawful key source there is no way to read values. Options: (a) Rockstar or another licensor provides a specification or permissive-licence library; (b) a licensing enquiry to the authors of existing GPL tools; (c) leave ModForge as a verified backup/compare/restore manager for these saves (fully working today) and drop value editing.

## 4. Clothing / wardrobe (GTA V: Michael, Franklin, Trevor)

- Wardrobe state is part of the encrypted save payload. No official documentation exists. **Research required.**
- The Wardrobe Unlocks page shows category checkboxes and a disabled "Unlock all supported clothing". "Supported" means items whose save representation has been validated; today that set is empty. No item list, component IDs or thumbnails are included.
- RDR2 outfits (Arthur Morgan, John Marston): same status.

## 5. Vehicles and garages

- Owned vehicles, garage slots, colours, wheels, upgrades, plates and liveries live in the encrypted payload (single-player) or server-side (online). **Research required.** No vehicle catalogue, model names, spawn codes or renders are bundled.
- Garage capacity differs per property; the Vehicle Studio shows a placeholder grid and says so.

## 6. Planned ModForge-owned preset formats (documented, **not implemented**)

Both are plain JSON, versioned and strictly validated like the theme format (reject unknown keys, wrong version, oversize files).

```
{ "format": "modforge-outfit",  "version": 1, "game": "<game id>", "character": "<label>", "components": [ { "slot": "<id>", "value": "<id>" } ] }
{ "format": "modforge-vehicle", "version": 1, "game": "<game id>", "fields":     [ { "name": "<id>",  "value": "<value>" } ] }
```

`slot`, `value` and `name` identifiers do not exist yet because no validated source exists. Import/Export buttons stay disabled until they do.

## 7. Editing engine (Implemented, synthetic data only)

`mf-saves::edit` is format-agnostic: stage → validate → diff → verified backup → temp file → verify → file-changed-since-load check → atomic replace → re-verify → restore original on failure. It refuses while a game process (`GTA5.exe`, `PlayGTAV.exe`, `GTA5_Enhanced.exe`, `RDR2.exe`, `PlayRDR2.exe`) is running and never overwrites with Save As. **No game registers a format**, so it cannot write any real save. Tests use a made-up format.

## 8. Next research tasks

1. Owner: copy real saves (authorised) and run the read-only scan; report the actual folder names, including the Enhanced path.
2. Decide the payload-access route (section 3).
3. Only then: validate header, then one field at a time, each with a documented test on a copy.
