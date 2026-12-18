# GTA V Legacy PC save editing: feasibility report

Status of this document: research only. No architectural change was made on the strength of it. Editing stays disabled.
Not legal advice: every legal point below is a question for a solicitor, not a conclusion.

## 0. Verdict
Editing is **technically feasible and not permanently blocked**. A permissively licensed (Apache-2.0) editor already implements the whole pipeline (decrypt, parse, edit, checksum, re-encrypt) for money, characters, clothing, garages and vehicles, so the format is known to be tractable. Three things stand between that and a seamless ModForge editor:

1. **The key.** Nobody may bundle it, and ModForge will not. A key-free, one-click route exists in principle (derive it on the user's own machine from their own game) but its legal footing needs a solicitor first.
2. **Provenance.** The Apache-2.0 project says it reuses material from another editor and derived parts of its format knowledge from that editor's code. Until the author confirms permission, take no code or data tables verbatim.
3. **In-game proof.** Nothing here has been run by us against a key, a real decrypted save, or the game.

## 1. Confirmed findings (reproduced by us on two real GTA V Legacy PC saves, read-only copies)
| # | Finding |
|---|---|
| C1 | Bytes 0-3 = `00 00 00 01` (value 1 big-endian). |
| C2 | Bytes 4-0x103 = UTF-16LE title, zero padded. |
| C3 | Bytes 0x104-0x107 = big-endian JOAAT-style hash of the 256 title bytes, seed 0x9DBEE6. Reproduced exactly on both saves; ModForge now verifies it. |
| C4 | Body starts at 0x108; its length is a multiple of 16 in both. |
| C5 | Body has thousands of repeated 16-byte blocks, and the most common one is identical across both saves: block cipher without chaining (ECB-like) under one key shared by both files. |
| C6 | The last ~30% of each file looks random (7.99 bits/byte), the rest does not. |

## 2. Confirmed by reading source (we have NOT run it)
Repository `nikankad/GtaVEditor`, cloned read-only (single commit, dated 2026-10-18, one author).

| Item | What the files say |
|---|---|
| Licence | `LICENSE` is the Apache License 2.0. `NOTICE`: "Original source code is licensed under the Apache License, Version 2.0." |
| Per-file licences | None. No file has an SPDX or copyright header; the licence applies repository-wide. |
| Carve-outs | `NOTICE`: GTA V artwork, branding and map geometry are **not** covered. Map geometry "was adapted from Maps/Main.svg in XB36Hazard's GTA V Save Editor". `.github/RELEASING.md` tells the maintainer to "confirm permission and required credit for retained artwork, branding and map geometry". Permission is therefore not shown to be settled. |
| Dependencies | .NET 10 SDK, WPF app. NuGet lock files show one direct package (`Microsoft.NET.ILLink.Tasks`, Microsoft, build tooling). No third-party crypto or parsing library: AES comes from the .NET runtime. |
| Key handling | **No key in the source.** `KeyStore` reads a 32-byte file the user imports once (`%AppData%\SaveEditor\keys\gtav-pc.key`) and validates it by decrypting a real save and checking the CHKS checksum. Maintainer releases may embed a key from a CI secret; the docs admit this makes it "extractable from the public EXE". We will not use that. |
| Cipher | AES-256, ECB, zero padding (`SaveCrypto.cs`). |
| Body container | After decryption, a series of blocks: 4-byte ASCII id, big-endian size (including the 8-byte header), data; the last block is `CHKS` holding length and checksum (`BlockContainer.cs`). |
| Checksum | JOAAT, seed 0x3FAC7125, bytes sign-extended (`GtaHash.cs`). |
| Inner format | The body is a PSO document: `PSIN` data, `PMAP` region map, `PSCH` schema. Fields are found by JOAAT hash of the game's script variable names (`Pso.cs`, 479 lines). |
| Header unknowns | It treats bytes 0x104-0x107 as "unknown, preserved". We have since shown they are the title hash (C3). So a title edit in that editor would leave a wrong hash; ours must recompute it. |
| Self-reported testing | README: "not every edit has been tested in-game"; Legacy is not mentioned; Enhanced "not verified". |
| Provenance statements | Source comments cite `GTAV_Class::GetBlocks / VerifyHash / Decrypt` and IL tokens: the format knowledge was taken from the **intermediate code of another editor** (the NOTICE names XB36Hazard's). Data-file headers say names and tables come from "publicly available decompiled game scripts". |

## 3. Candidate solutions
| Candidate | Source | Licence | Covers | Dependencies | Limits | Redistribution / use for ModForge |
|---|---|---|---|---|---|---|
| **GtaVEditor** (nikankad) | GitHub | **Apache-2.0** (code only) | Whole pipeline + many features (section 4) | .NET 10, WPF | Windows only; C#; untested in-game by its own admission; Legacy unconfirmed; chain-of-title questions (section 2) | Allowed with conditions: ship the licence, keep notices, mark changed files, carry the NOTICE attributions. A Rust port is a derivative work. **Do not copy until provenance is confirmed.** |
| **gta5-save-converter** (rkzofficial) | GitHub | **No licence stated** = all rights reserved | PC Enhanced to PS5 conversion; research log on header, title hash, ECB, PSO chunks, CHKS | Python 3.8+, `openssl` | Console-oriented (out of scope); Legacy "untested" | **No code reuse.** Facts it reports (hash seeds, chunk names) can be cross-checked independently; we already reproduced the title hash. Author has not published how the key was found; a scanner is "not included". |
| **gta5view** (Syping) | GitHub/GitLab | GPLv3(+) with LGPL files | Snapmatic photos, save import/export | C++/Qt | No evidence it decrypts or edits save contents | Not needed for editing. |
| **Save Garage** (NotHGM) | GitHub | GPLv3 | GTA VI | Python + web UI | Does not cover GTA V Legacy PC; relies on an external decryption service | Not applicable to this game. Earlier decision not to port stands. |
| XB36Hazard GTA V Save Editor | x3t-infinity.com | Freeware, closed source | Full editor | .NET Framework 4.8 | No source; reverse engineering it would not be clean | Ask the author for permission or documentation; do not decompile. |
| saveeditor.app, save-editor.com | Websites | Closed | Browser decode/encode | n/a | Closed | Reference for what is possible only. |
| Independent implementation | Us | Ours | Whatever we validate | `aes` crate (MIT/Apache) | Needs key + sample saves + in-game tests; slowest | Cleanest provenance. Facts (cipher, hash seeds, block layout) are not copyrightable; expression (their code, their curated tables) is. |

### GPL, as asked
GPL is not automatically unusable. Using GPL code means the combined work is distributed under the GPL with source. Running a GPL program as a separate process that ModForge calls over a command line is usually treated as an "aggregate" (the FSF's own FAQ discusses the line, which turns on how intimate the exchange is), and shipping such a component separately with its source and licence is workable. That would need ModForge's installer and updater to carry the GPL notices and offer the component's source. It is not needed today: the only GPL candidates found (gta5view, Save Garage) do not cover GTA V Legacy value editing.

## 4. What the Apache project implements, mapped to ModForge needs
Line counts are source lines; every item is **unverified by us**.

| ModForge area | Upstream files | What they do | Shipped data tables (provenance: "decompiled game scripts") |
|---|---|---|---|
| Integrity | `Format/BlockContainer.cs` (135), `GtaHash.cs` (48), `Saves/SaveComparer.cs`, `Saves/BackupService.cs` | CHKS verify and recompute; diff; backup before write | none |
| Container + crypto | `Format/SgtaFile.cs` (107), `SaveCrypto.cs` (35), `Saves/KeyStore.cs` (64) | Header, AES-256-ECB, key import and validation | none |
| Field access | `Format/Pso.cs` (479), `StatTables.cs` (134) | Reads PSIN/PMAP/PSCH, bounds-checked, size-capped | `PsoNames.txt` (6,479 hashed names) |
| Character values, money | `Features/PlayerStatus.cs` (168), `StatBrowser.cs`, `StatCatalog.cs`, `Properties.cs` | Health, armour, special ability, wanted level, position, game clock; stats incl. cash | `StatNames.txt` (611 stats, ranges) |
| Clothing and wardrobe | `Features/Outfits.cs` (205), `Unlocks.cs` (271) | Worn items per slot; owned and available bitsets per character; "unlock all in kind" and restore | `ClothingItems.txt` (1,756 shop items, names) |
| Vehicles and garages | `Features/Garages.cs` (251), `VehicleLook.cs` (452), `VehicleData.cs`, `Catalogs/VehicleCatalog.cs` | Park a vehicle in a safehouse space, paint, tint, lights, wheels, 50 mod parts, plate | `VehicleData.txt` (6,006 lines), `Paints.txt` |
| Mission progress | `Features/StoryMissions.cs` (304), `Checklist.cs`, `GameFlags.cs`, `Collectibles.cs`, `StrangersAndFreaks.cs`, `HeistCrew.cs` | Mission records and choices, 100% checklist, flags, collectibles | `ChecklistNames.txt`, `FlagLabels.txt`, `CollectibleLocations.txt` |
| Weapons | `Features/WeaponStore.cs` (377) | Ammu-Nation unlock bits, ownership | in code |

Observations: (a) the code is about 4,900 lines, small enough to re-implement in Rust; (b) the real content value is in the data tables, which are also the legally murkiest part, being compiled from decompiled game scripts; (c) several features (Garages, VehicleLook) are marked by their own security review as fixed-offset reads, so they need the bounds checks we would add.

## 5. Direction chosen by the owner: independent Rust implementation
The owner has decided **not** to port or depend on any existing editor. Section 5 below is kept as the record of the option considered; the plan now is the independent path, recorded in `PROVENANCE.md`. Built so far: container, AES with a user-supplied key, block container, CHKS checks and a read-only decode report (all tested on synthetic data only). The "Prototype ... held back" note no longer applies.

### 5a. Option considered and not taken: porting
Follow the existing architecture: `mf-saves` keeps `sgta` (container), `crypto`, `chks`, `pso` modules; each Features area becomes a validated format registered with the existing edit engine, one field at a time.
- **If the author grants written permission or confirms provenance:** port with attribution. Apache-2.0 conditions: include the licence text; keep copyright and NOTICE attributions; mark files we changed; the carve-outs for artwork and the third-party map geometry stay excluded. Add `THIRD_PARTY_NOTICES` to the installer.
- **If not:** implement independently from our own findings (C1-C6 plus section 1 facts), treating upstream as a cross-check on behaviour, never as a source of text. Derive field names ourselves by hashing candidate names against each user's own `PSCH` schema, and build our own catalogues (vehicles, clothes) from the user's installed game files where lawful.
- **Prototype:** a `sgta` module (header parse and write that round-trips byte for byte, title hash recomputation, AES-256-ECB with a user-supplied key, 7 passing synthetic tests) was written, then **held back uncommitted** because you asked for research before architecture. It contains no key and is not wired to anything.

## 6. Obtaining the key without bundling it
| Route | Seamless? | Distribution risk | Notes |
|---|---|---|---|
| A. Bundle in ModForge or a CDN | yes | **High** | Rejected. Redistributes Rockstar-protected material. |
| B. User supplies a 32-byte key file | no | Low | How the upstream source build works. Fine as a fallback and for power users. |
| C. **Local derivation on the user's machine** from their own installed game and their own save, using a known-plaintext search (an Enhanced-key discovery of this kind is described in the rkzofficial log) | **yes, one click** | Low for distribution (nothing leaves the PC and no key ships); **legal question open** | We would write our own search. The key is verified by decrypting the user's save and matching CHKS, then kept in the user's app data. Needs a solicitor on whether reading bytes of a lawfully owned executable to enable save interoperability is permitted. |
| D. Read it from the running game's memory | yes | Higher (anti-cheat and online-ban risk) | Rejected. |
| E. Ask Rockstar/Take-Two for documentation or permission | n/a | None | Highest value, lowest odds. Rockstar's PC single-player mods page says Take-Two "generally will not take legal action" against single-player, non-commercial projects respecting third-party IP, and reserves the right to object or withdraw at any time: tolerance, not authorisation. ModForge being free helps. |

UK law to put to a solicitor (we have only seen its headings): CDPA s.50B (decompilation by a lawful user for interoperability, with conditions) and s.50BA (observing, studying and testing a program), and s.296A (contract terms that purport to forbid those permitted acts are void). Whether route C falls within them, and whether the save cipher counts as a technical protection measure, are the actual questions. Windows users elsewhere may have different rules, so the wizard would need to be region-aware or off by default.

Recommended path: build B now (small, safe, testable), design C behind a clearly worded consent screen, but **do not build C until legal advice is in**; pursue E and the author contact in parallel.

## 7. Gates before any editing is enabled
In this order; each is recorded in a test log, using copies only.
1. Decrypt a real save with a key (B on your machine); blocks parse; CHKS verifies.
2. Re-encrypt the untouched body: output equals the original file byte for byte.
3. Change nothing but the title: hash recomputed; the game lists the save.
4. Edit one trivial value in a copy (e.g. cash); CHKS recomputed; the game loads it and shows the value.
5. Repeat per feature: character values, then wardrobe, then garage and vehicle.
Each feature stays off until its own step passes in-game. Online-mode saves are out of scope.

## 8. Unresolved, by category
**Confirmed:** section 1 (C1-C6); the upstream facts in section 2.
**Hypotheses (unverified by us):** cipher is AES-256 ECB with zero padding on Legacy; the body is `PSIN` plus `CHKS` blocks as described; CHKS parameters; the Legacy key equals the Enhanced one the research log found; upstream's offsets and tables are right for Legacy.
**Blockers:** (1) a key on your machine, by B or by C after legal advice; (2) upstream provenance and the data tables' status; (3) no in-game test yet; (4) Legacy vs Enhanced layout differences unproven.

## 9. Outreach (drafts, nothing sent)
- **To the GtaVEditor author:** introduce ModForge (free, Frontline Systems); ask whether the format knowledge and data tables came from decompiling another editor or scripts, whether the XB36Hazard material is permitted, and whether they'd allow a Rust port with credit or prefer collaboration; offer to share our independently confirmed findings (title hash, ECB evidence).
- **To XB36Hazard:** ask for permission or documentation.
- **To Rockstar/Take-Two:** ask whether documented access to the single-player save format or written permission for single-player, non-commercial save editing is possible.

## Sources
- [nikankad/GtaVEditor](https://github.com/nikankad/GtaVEditor/): licence, NOTICE, source (read from a local clone).
- [rkzofficial/gta5-save-converter, RESEARCH.md](https://github.com/rkzofficial/gta5-save-converter/blob/main/RESEARCH.md) and [README](https://github.com/rkzofficial/gta5-save-converter): hash and chunk research; no licence shown.
- [SyDevTeam/gta5view](https://github.com/SyDevTeam/gta5view): GPL-3.0 with LGPL files.
- [NotHGM/save-garage](https://github.com/NotHGM/save-garage): GPL-3.0, GTA VI.
- [Rockstar Support: PC single-player mods](https://support.rockstargames.com/en-US/articles/5NVOAYjcTomO8v6SX2k76k/pc-single-player-mods) and [GameSpot's report of the statement](https://www.gamespot.com/articles/after-angering-gta-5-fans-rockstar-releases-new-st/1100-6451151).
- [CDPA 1988 s.50B](https://legislation.gov.uk/ukpga/1988/48/section/50B/2014-04-01?view=plain), [s.296A](https://www.legislation.gov.uk/ukpga/1988/48/section/296A/2004-02-01?view=plain), [s.50BA](https://www.legislation.gov.uk/ukpga/1988/48/section/50BA).
- [GTASnP help: GTA V saves](https://gtasnp.com/help/games/gtav) (save names and locations).
- [Rockstar Support: Legacy to Enhanced migration](https://support.rockstargames.com/articles/mmRgMVfuQC3xNzXK4Cq9b).
