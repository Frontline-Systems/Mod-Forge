# Games Library V2 and the game dashboard (Phase 4 addendum)

Status key: **Tested** = automated tests on temporary simulated folders. **Experimental** = enabled but never run against a real game. **Research required** / **Unavailable** = not built or not verified. Nothing here has been run against a real GTA V or RDR2 install.

## Reuse, not duplication
The dashboard embeds the existing screens: Game File Studio (Explorer, Mods folder, History), the Phase 4 Mod Installer, Library, Updates, Compatibility and Conflict screens, the Repair Centre, and the Backups tool. New code is limited to the library, the dashboard frame, graphics settings, launch settings, pre-launch checks and launching (crate `mf-manage`, migration 0006).

## Sidebar
Overview, Games, Save Studio, PS5 Save Manager, Downloads, ModForge Store (future, unavailable), Settings. Game File Studio, Mod Installer, Repair Centre, Backups and Profiles remain routable but are no longer in the sidebar; Games is the hub. (Profiles was a foundation stub.)

## Games library
| Feature | Status |
|---|---|
| Cards with live folder validation and installed-mod counts from install records | Tested |
| Search, filter, sort | Works (UI only) |
| Scan for Games: shows discoveries first, you choose what to add, duplicates flagged, nothing written to game folders | Tested |
| Add Game: folder identified from its own files (never the folder name), edition separated | Tested |
| Locate Folder: validates, refuses wrong edition / invalid / duplicate, changes only the stored path | Tested |
| Locate Folder when mods are installed there | Blocked with an explanation (their records are tied to the old path) |
| Artwork | Placeholder branded gradients. Official artwork is not bundled |
| Game version | Not available (not read from the executable) |

Scanning uses Steam, Epic and Rockstar locations plus common folders, as before (Windows only at runtime).

## Dashboard sections
| Section | Status |
|---|---|
| Overview (folder check, capabilities, launches) | Works. "Folder matches game" is not a file-integrity check and says so |
| Game Files | Existing Game File Studio (read-only browsing; writes only through the backup workflow) |
| Graphics Settings | Experimental, GTA V Legacy only (below) |
| Installed Mods / Mod Installer / Compatibility Checker / Repair Centre | Phase 4 (Tested, Experimental on Legacy) |
| Backups | Lists safety backups for the game plus the existing Backups tool |
| Launch Settings | Tested (validation, saving). Experimental on a real install |
| Pre-Launch Check | Tested |
| Launch Game | Tested with a stand-in executable on Linux only; not run on Windows or a real game |

Enable/disable of a mod means uninstall (kept in the library) and install; there is no per-mod toggle.

## Graphics configuration adapters
Only GTA V Legacy has an adapter (`settings.xml` under Documents\Rockstar Games\GTA V). Each setting shows the value actually stored in the file; settings missing from the file are shown as unavailable, never invented. Editable: resolution width/height, refresh rate, VSync, MSAA, anisotropic filtering, population density, each range-validated. Texture quality, shadow quality and display mode are shown read-only because what their numbers mean is not verified. Apply: preview, confirm, verified backup of the file, write, read back, and automatic restore if anything fails. Restore previous restores from that backup. **Restore Defaults is unavailable** (defaults are not known). The file must be unchanged since the preview. Element names and ranges come from community documentation and have only been tested against fixture files. GTA V Enhanced and RDR2: Research required, nothing applied.

## Launching
Only the game's own executables are started (never a shell or script), directly from the game folder, with arguments from a fixed per-game list (Legacy: `-safemode`, `-verify`, `-ignoreprofile`, marked experimental; other games: none). Launch Game runs the pre-launch check, shows the results, applies pending graphics changes only if you choose, then starts the process. The history records "process started" only when the operating system returns a process id. ModForge does not track the game afterwards. Launching the game's own executable directly may not work for store versions that require their launcher; PlayGTAV.exe is the default.

## Pre-launch check
Items and what they actually inspect: folder and edition (live validation), executable, pending graphics changes, installed mod file hashes, conflicts between mods, missing dependencies, unfinished operations, backups covering the game folder. **Not checked**: game file integrity and known launch problems (no reference data exists). Warnings never block launching; failures block only if you enable that in Launch Settings, or if the folder/executable is unusable.

## Database (migration 0006, append-only)
`launch_settings`, `launch_log`, `settings_changes`. Existing tables and records are untouched.

## Known limitations
No Windows run of any of this yet. Game version unreadable. Only GTA V Legacy has graphics and launch arguments. The Documents path comes from the OS; OneDrive-redirected Documents is handled only as far as the OS reports it.

## Game cover images (0.4.2)

Each game card and dashboard header can show a cover image you choose (PNG, JPEG or WebP, up to 8 MB). ModForge copies the image into its own data folder (`covers/`); your original is never touched or moved. The type is checked from the file's contents, not its name. Without an image, the built-in branded gradient is shown. ModForge does not download or bundle official artwork. Remove image deletes only ModForge's copy.

## Graphics settings per game (17 Dec 2026 research)

| Game | File | Status |
|---|---|---|
| GTA V Legacy | `Documents\Rockstar Games\GTA V\settings.xml` | Experimental: full list (display, DirectX, frame scaling, textures, shaders, shadows, reflections, MSAA, filtering, ambient occlusion, tessellation, particles, water, grass, post FX, population, distance, toggles). Names and ranges from community documentation. |
| FiveM | `%APPDATA%\CitizenFX\gta5_settings.xml` (also checks Local AppData) | Experimental: same schema as GTA V, its own file. |
| RDR2 | `Documents\Rockstar Games\Red Dead Redemption 2\Settings\system.xml` | Read-only: real stored values shown; valid values not verified so nothing is editable. |
| GTA V Enhanced | not verified | Research required. Legacy settings are never applied. |

Only settings present in the file are shown; none are invented. Every apply makes a verified backup first and can be restored. None of this has been tested against a real game install.
