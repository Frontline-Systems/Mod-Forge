# Game integration SDK

One integration describes one game in one JSON file: `crates/mf-integration/integrations/<id>.json`. It says how to recognise the game, where its files are, what mods may touch, and how well each ModForge feature works for it.

**Status:** the contract, its validation and three integrations exist and are tested. The Overview reads them. Detection and the feature modules still use their own 0.4 tables; tests check that both agree, and Phase 2 moves them onto this contract. Loading integrations written by other people is Phase 9 and does not exist.

## Fields

| Field | Meaning |
|---|---|
| `schema` | Always `1` |
| `id` | Lowercase letters, digits and dashes. Never changes once released |
| `name` | Name shown to the user |
| `stores` | `steam`, `epic`, `rockstar`, and later `gog`, `ubisoft`, `ea`, `xbox` |
| `detection.requiredFiles` | Files that must all exist in the game folder |
| `detection.forbiddenFiles` | Files that must not exist, to tell editions apart |
| `verifiedBuilds` | Game versions somebody has confirmed on the real game |
| `saveLocations`, `configFiles` | A `base` (`documents`, `localAppData`, `roamingAppData`, `gameFolder`) and a relative `path` |
| `mods.writeRoots` | The only folders mods may be written to |
| `features` | A level and a note for every feature |
| `multiplayerExcluded` | Multiplayer services this integration must never touch |

## Feature levels

| Level | Use it when | The interface |
|---|---|---|
| `supported` | Confirmed on the real game. Needs an entry in `verifiedBuilds` | Offers it |
| `experimental` | Automated tests pass, not confirmed on the real game | Offers it, labelled |
| `read-only` | Shows information and never writes | View only |
| `unavailable` | Does not exist for this game | Does not offer it |

Every feature must be listed: `launch`, `saves.manage`, `saves.edit`, `graphics`, `mods`, `files`, `performance`, `repair`, `backups`.

## What gets refused

An integration fails to load, and the build fails its tests, if it leaves out a feature, claims `supported` without a verified build, contains an unknown field, uses a path that could leave its base folder, or enables mods, saves or graphics without saying where they are.

## Adding a game

1. Install the game and write down the real file names. Do not copy them from memory or a forum.
2. Create the JSON file and add it to `BUILT_IN` in `crates/mf-integration/src/lib.rs`.
3. Until Phase 2, also add an adapter in `crates/mf-games/src/adapters.rs`.
4. Set every feature you have not built to `unavailable`.
5. Run `cargo test -p mf-integration`.
6. Test on a copy of the game. Record the game version in `verifiedBuilds` before using `supported`.

## Limits every integration accepts

- No GTA Online or Red Dead Online changes, no online money, no cheating and no working around anti-cheat. FiveM is a separate multiplayer platform with its own rules (see the roadmap) and gets its own kind of integration.
- No invented offsets, keys or save structures, and no encryption keys in the repository.
- All writes go through the shared backup and journal services.
