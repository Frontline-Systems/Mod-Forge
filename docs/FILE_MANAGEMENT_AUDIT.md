# File management and installer audit and improvements (0.4.18)

Status key: **Tested** = automated tests on simulated game folders. **Screenshot-checked** = UI rendered against mocked data only. Nothing here has been run on a real game install. No feature here touches the runtime, loader or in-game menu code.

## Audit: what already existed (not rebuilt)
| Brief item | Before this change |
|---|---|
| Navigation, search, type filter | Breadcrumbs, whole-folder name search, type filter, size/date columns. Existed. |
| File properties, checksum, export | Existed (BLAKE3, export-a-copy, RPF header). |
| Mods folder management | Existed (preview, copy, verify, journal). |
| ZIP / folder / file import, preview, dependency, conflict detection | Existed (`mf-installer`: hostile-archive limits, compat, deps, conflicts, one-writer lock). |
| Install approval, backup, rollback, interrupted recovery | Existed (`mf-studio` transaction engine, operation journal). |
| Installed mod details, update manager, uninstall with original restore | Existed. |
| Repair Centre: modified/missing files vs recorded hashes, repair from stored copy, rollback of unfinished operations | Existed. |
| Per-game support gating | Existed as a capability table; installs refused for Enhanced and RDR2. |

## Gaps found and what was added
| Gap | Added | Status |
|---|---|---|
| Original vs modified comparison | `mf-studio::compare`: current file vs the copy ModForge holds (safety backup before it replaced the file, else newest backup containing it), checksum/size, line diff for small text files with collapsed unchanged runs, integrity vs the checksum ModForge recorded. Says plainly when no original exists. | Tested; screenshot-checked |
| Individual file backup / restore | Explorer buttons use the existing backup engine (preview, copy, verify) and list backups containing the file, restored through the existing restore preview with safety backup. | Backend reused (already tested); UI screenshot-checked |
| Navigation and filtering | Back/forward/up, sortable columns (folders first), size filter, "managed by ModForge" filter. | Screenshot-checked |
| Read-only archive inspection | ZIP entry listing (names, sizes, encrypted count), no extraction. **RPF contents are still not read** (header only). No other archive format is claimed. | Tested |
| Drag and drop | Drop a package or folder on the Installer tab; it is inspected only. Uses Tauri's drag-drop event (desktop app only). | **Untested on a real desktop window** |
| Automatic game detection and suggested locations | `mf-installer::suggest`: uses the author's declared editions and the verified layout rules; per-file target under `mods/`; flags plugins/scripts that belong in the game folder (not written by the installer). Says layout alone cannot tell Legacy from Enhanced. | Tested; screenshot-checked |
| Manual installation wizard | Choose a folder inside the mods folder; files are re-rooted inside ModForge's staging copy (path-validated), then the normal install preview applies. | Tested |
| Per-game adapters | `mf-installer::adapters`: Legacy has verified-by-simulation layout rules; Enhanced and RDR2 adapters exist, claim no layout and keep installs refused, with the reason shown. | Tested |
| Mod profiles | Migration 0008. Named sets per game; switch = ordered uninstall then install passes through the existing engine; automatic "before switching" snapshot (last 5 kept); stops cleanly on failure. **Not one atomic transaction** (stated in the UI). | Tested; screenshot-checked |
| Installed mod files, reinstall | Details dialog lists installed files; Reinstall = uninstall then the normal install preview. Enable/disable stays "install/uninstall, mod stays in library" (stated in the UI). | Screenshot-checked |
| Repair explanations | Per-mod recommendation, ordered game-level next steps, full conflict list with advice. | Tested; screenshot-checked |

## Not done / limits
- Per-mod enable/disable without uninstalling is not built (would need a verified staging design).
- Files outside the mods folder (plugins, scripts, game-root files) are not installed or tracked by the installer.
- Repair Centre checks mod-managed files and the mods folder against recorded hashes; it does not verify stock game files (no verified manifest exists for them).
- Enhanced and RDR2: no layout rules, no installs, until verified on a real install.
- No marketplace or downloads. Nothing is fetched from the internet.
