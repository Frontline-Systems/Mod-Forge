# Phase 3 — Stage 3.1: Repository audit and plan

Status: **Stage 3.1 only (audit, research, plan). No Phase 3 code has been written.**
Companion documents: [PS5_COMPATIBILITY.md](PS5_COMPATIBILITY.md), [PC_COMPATIBILITY.md](PC_COMPATIBILITY.md), [SAVE_CLOUD.md](SAVE_CLOUD.md).

## 1. What exists today (audited)

| Area | What is there | Reuse in Phase 3 |
|---|---|---|
| Workspace | Cargo workspace: `mf-core`, `mf-db`, `mf-log`, `mf-games`, `mf-backup`, `mf-studio`, `src-tauri`. ~5,900 lines of Rust. 59 automated tests (backup 13, core 6, db 10, games 5, log 2, studio 23). | Add `mf-saves` as a new crate. Do not touch existing crates except additive changes. |
| Path safety | `mf-core::safety`: `require_clean_absolute`, `canonical`, `protected_write_reason`. | Every save path (import, export, restore target) goes through it. |
| Database | SQLite, migrations 0001 and 0002, refuses a newer schema. | Add migration `0003_saves.sql` (append only; never edit shipped migrations). |
| Backup engine | `mf-backup`: plan, copy while hashing (BLAKE3), manifest, verify, restore with safety backup, `Kind::Backup` / `Kind::Safety`. | Save Studio's Backup Manager and Restore Centre call this engine. No second engine. |
| Operation journal | `mf-studio::journal` and the `operations` table: begin, stage, commit, rollback, interrupted-operation recovery. | Save edits and restores reuse the same journal so History shows them. |
| Game detection | `mf-games` adapters for GTA V Legacy/Enhanced, RDR2, FiveM. Install folders only. | Add save-location discovery beside install detection; do not change install detection. |
| UI shell | Module registry (`src/app/modules.tsx`) drives sidebar and routes. Flat list of 7 entries. | Add one "Save Studio" module with its own inner navigation (see 2.3). |
| Native boundary | `src/lib/api.ts` is the only place the UI calls native code. Narrow Rust commands. | New commands follow the same pattern: plan by id, `confirmed` flag, no raw file access from the UI. |
| Network | Webview CSP is `connect-src ipc: http://ipc.localhost`. The app makes no network calls of its own except the updater (Rust side). | Cloud calls will be made from Rust (`reqwest`), not from the webview, so the CSP stays locked. |
| Installer and updates | NSIS per-user installer, signed updater, GitHub Actions release workflow. Release 0.2.1 build was in progress. | Phase 3 ships as 0.3.0 through the same path. |
| Known limits | Phase 2 features not yet exercised on a real GTA V install. | Phase 3 must not claim more than Phase 2 proved. |

## 2. Decisions for the design

### 2.1 New crate `mf-saves`
Single desktop crate with modules `detect`, `adapters/{pc,ps5}`, `inspect`, `validate`, `edit`, `compare`, `history`. Backup and restore are **not** reimplemented; they call `mf-backup`. A save adapter is a trait:

```
trait SaveAdapter {
    fn id(&self) -> &'static str;              // "gta5-legacy-pc"
    fn identify(&self, file: &Path) -> Identify;   // cheap, header only
    fn inspect(&self, file: &Path) -> Inspection;  // sections with status
    fn capabilities(&self) -> SaveCapabilities;    // what is read-only / editable / unsupported
}
```
Capabilities per adapter use the same `Support` levels as Phase 2 (Experimental, Read-only, Not supported) plus the data-status labels from the brief (Readable, Editable, Read-only, Protected, Unsupported). Nothing is marked Editable until it has a passing round-trip test on a real, legally obtained save.

### 2.2 Database (migration 0003)
Tables: `saves` (one row per managed save: platform, game id, adapter id, original path or import path, BLAKE3, size, imported_at), `save_imports`, `save_exports`, `save_jobs` (cloud jobs, mirrored status). Originals, imports and backups live in three separate folders under the data directory, as the brief requires. The desktop database never stores cloud secrets.

### 2.3 Navigation
The brief lists 13 Save Studio sections. Adding 13 sidebar items would bury the existing app, and the shell must not be replaced. Plan: one sidebar entry "Save Studio" with an inner tab or secondary-sidebar layout for the 13 sections. The module registry already supports this as a single module with sub-routes.

### 2.4 Cloud calls
All cloud traffic goes through Rust commands. The webview never holds tokens or talks to the network.

## 3. What can and cannot be built (summary of the research)

| Capability | Verdict | Detail |
|---|---|---|
| PC save detection, metadata, backup, restore, compare (file level) | **Can be built independently now** | Locations and file naming confirmed from sources. Header metadata is unencrypted on PC (see PC_COMPATIBILITY.md). |
| PC save **editing** | **Blocked on a decision** | Payload is AES-encrypted with a game-level key. Needs a licensing and policy decision before any code. |
| PS5 save import (metadata of a package you already hold) | **Partly buildable** | Only for packages produced by a legitimate export; the formats that exist today come from third-party tools on modified consoles. |
| PS5 live connection / Data Transfer | **Not independently implementable** | No documented PC-side API. See PS5_COMPATIBILITY.md. |
| PS5 decrypt / edit / re-encrypt / resign | **Not feasible within the brief's own rules** | Requires either a modified console or a third-party service. |
| Save Cloud API, auth, queue, workers, status | **Buildable, independent** | PS5 processing would be reported as "Capability unavailable". |

## 4. Open decisions (needed from Joe before Stage 3.3 and 3.4)

1. **Which PS5 title is the target?** The reference tools found during research (Save Garage and a related editor) now target GTA VI, while the brief's PC priorities are GTA V and RDR2.
2. **PC encryption policy.** Editing GTA V / RDR2 PC saves needs the game-level key. Decide whether ModForge may use it, and where it may come from, before any editing code is written. Suggested default: ship PC support read-only (detect, inspect header, back up, restore, compare) until this is decided.
3. **Licence path for PS5.** Reusing Save Garage code would likely make ModForge GPL-3.0 (see PS5_COMPATIBILITY.md section 5). Clean-room instead means PS5 processing stays unavailable.
4. **Cloud hosting.** Where Save Cloud runs (the proposed stack is a single Linux host with Docker).

Suggested defaults if you want me to proceed without waiting: PC read-only first, PS5 as "import and inspect only, processing unavailable", cloud scaffolding on a stack described in SAVE_CLOUD.md.

## 5. Stage plan (adjusted)

| Stage | Deliverable | Exit test |
|---|---|---|
| 3.2 | `mf-saves` crate, migration 0003, Save Studio module with the 13-section navigation, real dashboard from database. | Dashboard numbers equal database counts; existing 59 tests still pass. |
| 3.3 | PS5 import: identify package, validate, extract only unencrypted metadata, preserve the original, import record, report protected data. No connection workflow claimed. | Fixtures built by us; unsupported packages are rejected with a clear reason. |
| 3.4 | PC detection plus one adapter (GTA V Legacy first). | Identify, inspect header, back up, restore and compare round-trip on real legally obtained saves. |
| 3.5 | Save Cloud API (health, version, auth, jobs, capabilities). | API tests in SAVE_CLOUD.md pass; deployable by Docker. |
| 3.6 | Queue, worker registration, heartbeats, job lifecycle. PS5 operations report "Capability unavailable". | Worker-disconnect and concurrency tests pass. |
| 3.7 | Save Editor and the two studios, **only for fields proven writable**. | Edit, verify, reopen in the game. |
| 3.8 | Backup Manager, Restore Centre, Comparison wired to `mf-backup`. | Interrupted-operation test. |
| 3.9 | Website status block and the desktop status panel read the same public status JSON. | Both render the same payload; "Coming soon" when not deployed. |
| 3.10 | Full tests, Windows build, docs. | CI green on Windows. |

## 6. How the research was done, and its limits

Web pages were read through a summarising fetch tool, so the wording attributed to each page above is a summary, not a verbatim quote. Several pages were stored copies dated between October and December 2026. No source code from any third-party project was read, copied or run. Before Stage 3.3 and 3.4 each cited repository must be read directly (its `LICENSE`, its README and the relevant source), and nothing in these documents should be treated as confirmed until a real save or console has been used.

## 7. Risks

- Save formats are reverse-engineered by third parties; Rockstar documents only locations and migration. Treat every format claim as unverified until a real save round-trips.
- A game update can change a save format. Adapters must detect a version they do not recognise and refuse to edit.
- Anything touching consoles carries account and ban risk for users. ModForge must say so plainly and never imply safety.

## 8. Decisions recorded after Stage 3.1 (project owner)

1. **PS5 priority game: GTA VI.** The architecture stays game-independent (adapters).
2. **PC editing:** read-only by default. Implemented: detection, inspection, metadata, backup, restore, comparison. Editing for GTA V Legacy, GTA V Enhanced and RDR2 is investigated separately and is only introduced when the format and cryptographic requirements are validated.
3. **Licensing:** no Save Garage code and no GPL-licensed components are ported. The implementation is independent; documented workflows and techniques only; licences are checked before any third-party dependency is added.
4. **Save Cloud hosting:** provider-independent. Developed and tested locally first; deployment requirements and a provider comparison are documented (DEPLOYMENT.md) before a production provider is chosen.
5. **PS5 is not abandoned:** research continues, the three-way classification (independent / authorised external dependency / unavailable) is maintained in PS5_COMPATIBILITY.md, and the Save Cloud is built so a future processing capability can be added as a worker operation without rebuilding the API, desktop app or worker architecture. Unsupported capabilities stay labelled; PS5 processing is never simulated.

## 9. Delivery status

| Stage | State |
|---|---|
| 3.1 Research and plan | Done |
| 3.2 Save Studio shell, database, services | Done (Rust 29 tests; UI typechecks, screenshots of mocked shell only) |
| 3.3 PC Save Manager | Detection, inspect, import, export, backup, restore, compare. No editing |
| 3.4 PS5 Save Manager | Honest capability matrix and file-copy import only. No processing |
| 3.5 Save Cloud foundation | Done (20 tests, tested locally only) |
| 3.6 Workers and queue | Done with a test-only `echo` operation |
| 3.7 Console connectivity | **Not built.** Nothing tested; no transfer protocol is documented or implemented |
| 3.8 Edit workflow | UI placeholders only; no game has a validated edit path |
| 3.9 Status and website | Done (desktop check, website widget). Not deployed |
| 3.10 Docs and release | Done; Windows installer build not yet run for 0.3.0 |

## 10. Follow-up decisions (project owner, 17 Dec)
1. Investigate contacting the GarlicSaves operator (AUTHORISED_PROCESSING.md); integrate nothing without permission and understood terms, costs, limits and data handling.
2. PS5 processing stays labelled unavailable until a legitimate working solution exists.
3. GTA VI Character Studio continues as research (CHARACTER_STUDIO_RESEARCH.md); no invented outfit ids.
4. PC Save Studio continues independently.
5. Desktop cloud-upload workflow with explicit consent is built and gated on capability availability.
6. 0.3.0 installer is built by CI as a draft; not released until RELEASE_CHECKLIST.md passes.
7. CAPABILITY_STATUS.md distinguishes implemented, tested, experimental and unavailable.

## 11. Decisions of 17 Dec (second round) and outstanding dependencies
| # | Decision | Outstanding dependency |
|---|---|---|
| 1 | Pursue authorised integration via the Save Garage project's official contact route; questions prepared in AUTHORISED_PROCESSING.md; integrate nothing until licensing, permissions, costs, data handling and PlayStation terms are reviewed | Owner sends the enquiry; written reply; legal review |
| 2 | Character Studio and PS5 processing stay unavailable until legitimate test data and a technically supported workflow exist; no invented structures or identifiers | Legitimately obtained GTA VI test data; a supported decrypt path |
| 3 | Single-VPS Alpha, provider-independent and scalable; widget stays "Coming Soon" until the real service is deployed and verified | Provider choice; domain; deployment and verification (DEPLOYMENT.md) |
| 4 | Real PC save testing on copies with originals preserved; record detection results and unsupported formats | Owner runs PC_TESTING.md and returns the detection report and table |

PC development continues independently of PS5. New this round: the in-app detection report (metadata only, user name removed, tested), PC_TESTING.md, and single-VPS deployment files (untested).

## 12. PS5 Save Manager brief (17 Dec)
Built as an integrated module (PS5_SAVE_MANAGER.md) on the existing Save Studio engine, backup system and Save Cloud. Added: consoles list (migration 0004), Game Library, Transfer History, Save Cloud section, Connect PS5 guide. Not built because it cannot be done legitimately or lacks data: console discovery/connection/transfer, PS5 processing, Character/Vehicle Studio, editing. Hardware testing not done.
