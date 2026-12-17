# Supported formats and research notes (Alpha 0.2)

Nothing is listed as supported until it has been implemented and tested. "Tested" below means automated tests on simulated data, not real game installations.

| Format | Status | What works | What does not |
|---|---|---|---|
| Folders and ordinary files | Read-only browsing for all four games | List, search by name and extension, size, dates, checksum on demand, export a copy | Nothing is edited |
| RPF archive header (GTA V, RDR2) | Experimental | Detect an RPF header, report version, entry count, encryption mode, plausibility against file size | Contents are not listed or extracted. Nothing is decrypted. No keys are used |
| Mods folder content (GTA V Legacy) | Experimental | Copy `update`, `x64*.rpf` and `x64` (if present) into `<game>\mods`, verified, recorded | Not checked on a real installation |
| Mods (folders or single files) | Experimental | Import into a library, install into the mods folder, track, uninstall | No zip, OIV or other packages |
| GTA V Enhanced | Read-only | Browsing, header inspection | Writes are disabled. Its file structure has not been checked |
| RDR2 | Read-only | Browsing, header inspection | No writes |
| FiveM | Read-only | Browsing | Resource management is a later phase |

## RPF research notes
- Known RPF versions are identified by a four-character tag such as `RPF7` (GTA V) or `RPF8` (RDR2).
- The header holds the tag, an entry count, a names-table length and an encryption word. GTA V archives use an open table or AES/NG encryption.
- The byte order of the numeric fields has NOT been confirmed against real archives in this project. The inspector tries both orders and picks the one where the numbers fit the file size, and it reports which it chose. Confirm against a real `x64a.rpf` before relying on it.
- Reading entries from encrypted archives needs game-specific keys. ModForge does not bundle or derive keys and does not bypass encryption. Archive contents stay unsupported until there is a lawful, licensed approach.
- No third-party RPF code is included. The only new dependency in Phase 2 is `fs4` (disk free space), licensed MIT or Apache-2.0.

## Mods folder content: assumption to verify
The copy set (`update` recursively, root `x64*.rpf`, an `x64` folder if present) follows the commonly described layout for a GTA V mods folder. It has not been confirmed against a real install, which is why the preview lists every file and the feature is labelled Experimental. If your install needs different content, tell me and the set can be changed in one function (`collect` in `modsfolder.rs`).
