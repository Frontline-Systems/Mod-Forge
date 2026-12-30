# Roadmap

A phase starts only after the one before it has been reviewed.

| Phase | Scope | State |
|---|---|---|
| **1** | Architecture, app frame, database, themes, installer, updater | **Provisionally approved, waiting for Windows testing and a proven update** |
| 2 | Games Library, integrations for GTA V Legacy, GTA V Enhanced and Red Dead Redemption 2, Downloads | Not started |
| 3 | Graphics Studio, Game File Studio | Not started |
| 4 | Mod Centre and mod update checker, Discover | Not started |
| 5 | Save Studio | Not started |
| 6 | Performance Centre and Hardware Centre | Not started |
| 7 | Repair Centre, Backup Centre, advanced recovery | Not started |
| 8 | Gaming overlay and intelligent troubleshooting, using Runtime Centre and ModForge Live from 0.4 | Not started |
| 9 | More games, developer SDK | Not started |

## FiveM

FiveM stays, as a separate multiplayer platform next to the single-player games. It may include server management, resource management and development tools. It must never include cheating, anti-cheat bypassing or unauthorised gameplay changes. Today ModForge only finds FiveM, browses its files read-only and edits its graphics settings. No phase has been set for the management tools.

## What already works from 0.4

These tools stay in the app, labelled with the phase that replaces them.

| Module | Works today | Missing against the 2.0 brief |
|---|---|---|
| Games Library | Steam, Epic, Rockstar and manual folders. Artwork, launch, per-game page | GOG, Ubisoft, EA and Xbox detection. Installed version. Storage use. General games |
| Graphics settings | GTA V Legacy editing, RDR2 view only, inside each game's page | A studio of its own, presets, recommendations, Enhanced |
| Mod Centre | Zip, folder and file import, tracked install and uninstall, dependencies, conflicts, profiles with recovery | Checking online sources for updates, changelogs, enable and disable |
| Game File Studio | Explorer, search, comparison, archive headers | Listing the contents of encrypted archives |
| Save Studio | Find, inspect, compare, back up, restore | All editing. Saves are encrypted and stay read-only until an authorised, verified method exists |
| Repair and backups | Verified backups, journals, interrupted-operation recovery | One shared screen, game repair guidance |
| Runtime Centre, ModForge Live | Experimental loader and runtime for GTA V Legacy story mode | Reached from Settings, In-Game Tools |

## Not in the 2.0 brief

- **Audio Studio and ModForge Store** were "Coming soon" labels with nothing behind them. They are gone from the sidebar, as is the empty FiveM Centre label.
- **Console features** are not part of ModForge. SaveForge covers them.

## Before a public 2.0

- One signed update proven on Windows.
- A new update key with a password ([SIGNING_KEYS.md](SIGNING_KEYS.md)).
- A decision on a Windows code-signing certificate.
- GTA V Legacy features confirmed on a real installation, so "Experimental" can become "Supported".
