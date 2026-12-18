# Capability status (PC)

ModForge is a PC-only platform. Legend: **Tested** = automated tests pass on synthetic data. **Not tested on real data** applies to every save feature: no real GTA V or RDR2 save has been used. **Experimental** = works in tests, unproven in the field. **Unavailable** = does not exist; the app says so.

| Capability | Status | Evidence / note |
|---|---|---|
| PC save detection (GTA V Legacy, Enhanced, RDR2), custom folders, single-game scan | Experimental, tested | Folder layout from third-party reports |
| Header inspection, hex viewer | Experimental, tested | Field offsets are third-party reported |
| Payload reading | **Unavailable** | Encrypted with a game-level key ModForge does not have |
| Import / export / duplicate of copies, hash-verified | Tested | Originals never modified |
| Backup / restore with safety backup | Tested | Shared backup engine |
| File-level save comparison (save vs save, save vs backup) | Tested | Bytes and header fields, not game data |
| PC save editing, Character, Vehicle and World tools | **Unavailable** | Needs a validated format and cryptography; nothing is invented |
| Detection report (metadata only, user name removed) | Tested | Added so real-save findings can be recorded |
| Windows installer | Built by CI as a draft | See RELEASE_CHECKLIST.md |

## Outstanding dependencies
| Capability | Waiting on |
|---|---|
| Any save editing | Validated PC formats and verified identifiers |
| PC format confidence | Real-save results from PC_TESTING.md |

## Phase 4 additions
| Capability | Status |
|---|---|
| ZIP / folder / file package import with validation | Tested (simulated) |
| Smart install, uninstall, update, rollback to previous version | Tested (simulated), Experimental on GTA V Legacy |
| Dependency, conflict and compatibility checks | Tested (simulated) |
| Repair Centre | Tested (simulated) |
| Enhanced / RDR2 mod install | Unavailable |
| .rar / .7z / .oiv / installers | Unavailable |
| Downloads, mod Store, automatic updates from the internet | Unavailable |

## Games Library V2 / game dashboard
| Capability | Status |
|---|---|
| Scan preview, Add Game, Locate Folder, duplicate and edition separation | Tested (simulated) |
| Graphics settings (GTA V Legacy) | Experimental, fixture-tested |
| Graphics settings (Enhanced, RDR2) | Research required |
| Restore Defaults | Unavailable |
| Launch Game, launch arguments | Experimental (Legacy), tested with a stand-in executable |
| Pre-launch check (integrity, known problems) | Not checked / Unavailable |
| ModForge Store | Unavailable |
