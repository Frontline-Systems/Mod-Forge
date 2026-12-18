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
