# PS5 save compatibility — technical feasibility report (Stage 3.1)

**Bottom line:** ModForge can build the *surrounding* PS5 features (import records, package identification, metadata display, backups, job infrastructure). It **cannot, within the rules of the Phase 3 brief, implement PS5 save decryption, editing, re-encryption or live console connection independently.** Every working route found in the research needs either a console running unauthorised code or a third-party processing service. Nothing in this document is tested against a real console; no PS5 capability is claimed.

Evidence labels: **[Sony]** documented by Sony; **[Page]** read on the cited page during research; **[Reported]** a third party's claim that has not been independently verified; **[Unknown]** not established.

## 1. What Sony documents

- PS5 data can be backed up to USB (FAT32 or exFAT) and restored. Backups are tied to the PlayStation account, restoring **erases everything on the console**, the console software must be the same version or newer, and trophies are not included. [Sony — [PlayStation support: back up and restore PS5 data](https://www.playstation.com/en-gb/support/hardware/back-up-ps5-data-USB/)]
- That page does not describe any way to read a saved game on a PC. A USB backup is a whole-console restore image, not an editable save.
- **[Unknown]** Whether Sony documents any supported PC-side API for PS5 saves. None was found. Cloud saves (PlayStation Plus) were not covered by the page read and are not accessible to third-party apps as far as this research found.

Consequence: there is no documented, supported way for a Windows app to read or write a PS5 save. "Connect PS5" cannot be a normal feature.

## 2. What the existing community tools do

| Tool | What the cited page says | Licence shown |
|---|---|---|
| **Save Garage** ([SourceForge mirror](https://sourceforge.net/mirror/save-garage/), [release notes](https://newreleases.io/project/github/NotHGM/save-garage/release/v1.62.0)) | A Python editor for **GTA VI** story mode with browser and desktop interfaces. For PS5 it works with saves through the console's native Data Transfer feature and does not require jailbreaking. Release notes say the save is sent to a free online decrypt service (called the backup service and GarlicSaves), queued, edited, then sent back. Jailbroken-console owners can instead use their own console (needs transfer keys), and an optional worker (`savegarage-worker-ps5.elf`) lets jailbroken owners join a community processing pool. | GPLv3 on the SourceForge mirror [Page]. The GitHub release page read did not state a licence. |
| **Garlic Save Manager** ([video page](https://iphonewired.com/jailbreak/1110643/)) | Described as a tool to manage and edit saves on a jailbroken PlayStation 5. The page does not explain the internals. | None stated on the page. |
| **PS5Save** ([wiki](https://github.com/heni0xyz/PS5Save/wiki)) | USB backup utility for **jailbroken** PS5s. Credits a save-mounter tool, Garlic SaveMgr and research on mounting saves via internal system functions. | GPL-3.0 [Page]. |
| **gta5-save-converter** ([repo](https://github.com/rkzofficial/gta5-save-converter)) | Converts a GTA V Enhanced PC save into a PS5 `memory.dat`. Requires a **jailbroken PS5** with Garlic SaveManager. One direction only. | Not stated. |

Findings:

1. The one route that avoids a jailbreak for the user (Save Garage) works by sending the save to **someone else's decrypt service** over the console's Data Transfer feature. The internals of that service were not published on the pages read. **[Unknown]**
2. Every route that processes saves *locally* uses a console running unauthorised code.
3. The community's own processing pool is made of jailbroken consoles.

## 3. Why independent processing is not feasible under the brief

The brief says: *do not bypass console security protections; do not extract secret keys from consoles or forge authentication; do not promise arbitrary PS5 save editing.*

- **Platform layer.** A PS5 save is protected by the console. Reading it off the console needs either the console's own transfer mechanism (whose PC-side counterpart is not documented) or code running on the console. Running our own workers would mean owning jailbroken consoles — which the brief forbids ModForge from relying on and which would expose users and Joe to account and ban risk. **[Reported]** that such consoles are what the community pools use.
- **Game layer.** Inside the platform layer, the GTA V data is separately AES-encrypted with a game-level key that differs between PC and PS (reported by [gta5-save-converter](https://github.com/rkzofficial/gta5-save-converter): both platforms use AES-256-ECB and only the header and the key differ). That layer is the same kind of problem as the PC one (see PC_COMPATIBILITY.md section 4) and is a policy decision, not a technical one.
- **Console transfer.** Impersonating a destination console in Data Transfer would require an undocumented protocol and, probably, console identity material. That conflicts with "do not forge authentication". **[Unknown]**, and not attempted.

## 4. Verdict per capability

| Capability | Verdict | Notes |
|---|---|---|
| Identify an exported package, validate its format, show unencrypted metadata, keep the original, create an import record, report protected data | **Buildable** | Works only on packages the user already holds. Structure is known only from third-party descriptions, so every adapter starts read-only and is tested on fixtures we build and on saves the user is entitled to. |
| Backup, history, search, organise, export copies of imported packages | **Buildable** | Reuses `mf-backup`. |
| Guide the user through a "supported console workflow" | **Documentation only** | Explain Sony's USB backup and its limits. Do not draw a "Connect PS5" button that does nothing. |
| Live PS5 connection and Data Transfer | **Not implementable independently** | No documented API. UI shows "Not yet supported". |
| Decrypt, edit, re-encrypt, resign | **Not implementable independently** | Needs a modified console or a third-party service. UI shows "Capability unavailable". |
| Restore to console | **Not implementable** | Restoring a Windows file does not restore it to the console. The Restore Centre says so, as the brief requires. |

## 5. Licensing

- **Save Garage is shown as GPLv3** on one page and not stated on another. Before any code is considered, the repository's own `LICENSE` file and per-file notices must be read, plus the licences of its dependencies and of any service it calls.
- **If GPL-3.0 code is ported into ModForge, ModForge (or at least the combined work) becomes GPL-3.0.** That affects how ModForge may be distributed and what Joe can later do with it. This is a business decision for Joe, not an engineering default.
- GPL gives rights to the **code**. It does not give rights to a **hosted service**, its **credentials**, **keys** or **infrastructure**. The brief already forbids copying "GarlicSaves code, credentials, keys or proprietary infrastructure without appropriate rights". The terms of the GarlicSaves service were **not** read during this research and must be before any integration.
- PS5Save and similar tools are GPL-3.0 and depend on jailbreak research credited to other authors; those upstream licences would also apply.

## 6. Optional temporary integration (if ever wanted)

The brief allows an optional, documented, replaceable external provider. Design if approved:

- `ProcessingProvider` trait in the Save Cloud, with the ModForge API contract in front of it. The desktop app only ever talks to the ModForge API.
- Provider is **off by default** (state "Not configured"), requires explicit user consent for each upload, and is replaceable without changing the desktop app.
- **Blocked until:** the provider's written terms permit it, its licence is confirmed, and Joe approves. Not part of Stage 3.1.

## 7. What Phase 3 will actually ship for PS5 (proposal)

1. PS5 Save Manager with real import records, identification, metadata and backups for packages the user supplies.
2. A plain-language page on what is and is not possible, including Sony's USB backup limits.
3. Save Cloud infrastructure with the PS5 processing capability reported as **Capability unavailable**.
4. No "Connect PS5" claim until a supported workflow has been demonstrated on a real console.

## 8. What would change the verdict

- Sony publishing a PC-side interface for saves.
- A written permission or licence from a processing-service operator, plus a technical description of its interface.
- Joe deciding to accept GPL-3.0 and a reviewed integration, or to run an approved external provider.

## 9. Not covered by this research

Game-specific PS5 save formats other than what the pages above describe; GTA VI save details; PlayStation Plus cloud saves; GarlicSaves' terms of service and internals.


## 10. Stage 3.2 addendum: GTA VI on PS5

Sources are third-party and unverified by ModForge (community tool documentation and repositories); nothing was run on a console.

### Reported facts
- Story saves are reported as `SARC####` files, the autosave as `memory.dat`, header format version 1. Reported title IDs: PPSA01547, PPSA38500, PPSA29660.
- The Save Garage workflow (as documented by its authors): a PC on the same network, an account on a remote service (GarlicSaves) that performs the decrypt/re-encrypt step, pairing through the PS5 Data Transfer screen, a download that restarts the console into transfer mode, and a send-back that requires deleting the existing save on the console first.
- Their warnings: use a manual slot rather than the autosave, turn off PS Plus auto-sync, never press the power button mid-transfer.
- Licensing: Save Garage is GPLv3 (SourceForge mirror). One MIT repository's crypto code comes from a separate file that licence does not cover. A GTA VI editor (MIT) edits already-decrypted data and has no PS5 handling.

### Classification
| Class | Capability |
|---|---|
| Independent (built) | Keep a verified copy of a package you already have; identify by file name; measure whether contents look encrypted; back up, verify, export, compare by size and hash |
| Needs an authorised external dependency (not built) | Decrypt/re-encrypt a PS5 save (a remote service holds the console-side keys; operator and terms unpublished); pairing and transfer through the console's Data Transfer feature (no PC-side interface documented by Sony) |
| Unavailable | Reading or editing PS5 save values; writing an edited save back to a console; finding a console on the network (depends on the transfer protocol) |

### Rules held
No key extraction, no forged authentication, no bypass of console protections, no copied Save Garage code or GarlicSaves credentials. Using the GarlicSaves service from ModForge would need the operator's permission and published terms; that is a business decision, not an engineering one, and is left open.

### What the cloud architecture does for PS5
The Save Cloud reports `ps5_save_processing: capability_unavailable` and refuses to create such jobs. If an authorised capability is ever obtained, it is added as one more allow-listed worker operation and a desktop adapter. The API, job queue, auth and status do not change.
