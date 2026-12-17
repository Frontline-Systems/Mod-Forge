# Capability status (Alpha 0.3)

The PS5 module uses the five statuses Supported / Tested / Experimental / Research required / Unavailable; see PS5_SAVE_MANAGER.md for its table. This page uses the same ideas in prose.

Legend: **Tested** = automated tests pass on synthetic data. **Not tested on real data** applies to every save feature: no real GTA V, RDR2 or PS5 save has been used. **Experimental** = works in tests, unproven in the field. **Unavailable** = does not exist; the app says so.

| Capability | Status | Evidence / note |
|---|---|---|
| PC save detection (GTA V Legacy, Enhanced, RDR2) | Experimental, tested | Folder layout from third-party reports |
| Header inspection | Experimental, tested | Field offsets are third-party reported |
| Payload reading | **Unavailable** | AES-encrypted with a game-level key ModForge does not have |
| Import / export of copies, hash-verified | Tested | Originals never modified |
| Backup / restore with safety backup | Tested | Shared Phase 1 engine |
| File-level save comparison | Tested | Bytes and header fields, not game data |
| PC save editing | **Unavailable** | Needs validated format and crypto |
| Character Studio, Vehicle Studio, Save Editor | **Unavailable** | See CHARACTER_STUDIO_RESEARCH.md |
| PS5 connect / Data Transfer | **Unavailable** | No documented PC-side interface; not built, never tested |
| PS5 decrypt, edit, re-encrypt | **Unavailable** | Needs authorised service. See AUTHORISED_PROCESSING.md |
| PS5 file import as a plain copy | Tested | Not processing |
| Save Cloud API, auth, queue, workers | Tested (local only) | 20 API tests; test-only `echo` job |
| Save Cloud status (desktop, website widget) | Tested (local only) | Computed from live state; never hardcoded |
| Desktop upload with consent | Tested (local only) | Gated on the service reporting the capability operational; refused for PS5 today |
| PS5 Save Manager module (14 sections, consoles list, history) | Tested (Rust) / screenshots only (UI) | PS5_SAVE_MANAGER.md |
| Detection report (metadata only, user name removed) | Tested | Added so real-save findings can be recorded |
| Cloud deployment | **Not deployed** | See DEPLOYMENT.md |
| Windows 0.3.0 installer | **Not yet built or verified** | Draft release + RELEASE_CHECKLIST.md |

## Outstanding dependencies
| Capability | Waiting on |
|---|---|
| PS5 processing, PS5 transfer | Written permission/licence, terms, costs, data handling, PlayStation-terms review, then a tested worker operation |
| Character Studio, Vehicle Studio, any editing | Legitimate decrypted GTA VI test data (or validated PC formats); verified identifiers |
| PC format confidence | Real-save results from PC_TESTING.md |
| Public Save Cloud and website status | Provider choice, deployment, verification |
| 0.3.0 release | CI build plus RELEASE_CHECKLIST.md |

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
