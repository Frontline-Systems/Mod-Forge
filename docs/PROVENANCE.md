# Provenance of save-format knowledge (GTA V PC)

Decision (owner, 2026-12-18): ModForge builds its **own independent** GTA V save editor in Rust. It does not port, embed, wrap or depend on GtaVEditor, XB36Hazard's editor or any other save editor, and it uses no external processing service. Existing tools are research sources only, for publicly documented facts and feasibility. Standard, appropriately licensed cryptographic libraries are allowed.

## Rules for contributors
1. **No copying** of code, data tables, names lists or text from other editors. Facts (offsets, algorithms, cipher parameters) may be used once their origin is recorded here.
2. Prefer facts we **reproduce ourselves** on owner-supplied saves. Mark each fact: *Confirmed by us* / *Public research, unverified* / *Hypothesis*.
3. Catalogues (vehicle names, clothing items, stat names, field names) are to be built **by us**: from the user's own saves and installed game, or written and checked by us. Another editor's tables are not a source.
4. Every format assumption that is not confirmed is reported as such in the interface and in tests ("length ok" and "checksum ok" are reported separately so a real test shows which assumption failed).
5. No key material in the repository, installer, updater, logs, database or UI.
6. Nothing is enabled for writing until it has passed the gates in `GTAV_SAVE_FEASIBILITY.md` §7.

## Fact register
| Fact | Where used | Source | Status |
|---|---|---|---|
| File name `SGTA5xxxx`, folders under `Documents\\Rockstar Games\\GTA V\\Profiles\\<id>` | Detection | GTASnP help page; owner's own saves | Confirmed by us (names), community-documented (paths) |
| Header: version `00 00 00 01` (BE), UTF-16LE title at 4, 256 bytes | `adapters.rs`, `sgta.rs` | Reproduced on 2 owner saves | **Confirmed by us** |
| Bytes 0x104-0x107: BE hash of the 256 title bytes, one-at-a-time hash, seed 0x9DBEE6 | `adapters.rs`, `sgta.rs` | Seed from public research (rkzofficial/gta5-save-converter RESEARCH.md); reproduced on 2 owner saves | **Confirmed by us** |
| Body at 0x108, length a multiple of 16 | `sgta.rs` | Owner saves | **Confirmed by us** |
| Body is a block cipher without chaining, one key shared across saves | `sgta.rs` | Repeated-block analysis of 2 owner saves | **Confirmed by us** (mode inferred) |
| Cipher is AES-256, zero padding | `sgta.rs` | Public research (rkzofficial; also stated by GtaVEditor) | Public research, **unverified by us** (no key) |
| Decrypted body: blocks of [4-byte id][BE size incl. 8-byte header][data], ending in `CHKS` | `blocks.rs` | Public research (rkzofficial CHKS description; GtaVEditor's code comments) | **Hypothesis**, tested by `decode` on first real key |
| CHKS data holds length then checksum (BE), checksum = one-at-a-time hash, seed 0x3FAC7125, over all blocks with those 8 bytes zeroed | `blocks.rs` | Same two sources | **Hypothesis** |
| Inner data is a PSO document (PSIN / PMAP / PSCH), fields found by hashed names | not implemented | Public research | Hypothesis; not started |
| The key is the same for Legacy and Enhanced | none | none | Unknown |

The hash and cipher algorithms are standard published algorithms (one-at-a-time hash; AES via the RustCrypto `aes` crate, MIT/Apache-2.0). Our implementations are our own.

## Contamination log (honest record)
- During feasibility research, the author of ModForge's code (Claude, working for the owner) **read parts of GtaVEditor's source** (licence files, `KeyStore`, `SgtaFile`, `SaveCrypto`, `GtaHash`, `BlockContainer` and file-level comments, directory listing and data-file headers, and a feature summary). Facts taken from that reading: AES-256/ECB/zero padding, the block container and CHKS description, and that data tables exist. No code or table was copied; `sgta.rs`, `blocks.rs` and `decode.rs` were written independently and tested on synthetic data.
- To reduce exposure, **no further upstream source is to be read** for implementation. Field-level work (PSO schema, characters, wardrobe, garages) is to start from the user's own decrypted saves, with our own analysis tools.
- `rkzofficial/gta5-save-converter` has no licence; it was read for facts only.
- Nothing from XB36Hazard's editor was read or run.

## Sources
GTASnP help (save names/paths) · rkzofficial/gta5-save-converter RESEARCH.md and README (facts only) · nikankad/GtaVEditor (read for feasibility; Apache-2.0; not used as a source for implementation) · owner-supplied saves `SGTA50000`, `SGTA50015` (copies, read-only; not in the repository).

## ModForge Loader (`crates/mf-loader`), v0.4.23
- **Method:** written from Microsoft's public documentation (`LoadLibraryExW`, `GetProcAddress`, `GetSystemDirectoryW`, `DirectInput8Create`, the PE format) and the behaviour spec in `docs/LOADER_SCOPE.md`. No third-party loader code, no hooking library, no code copied.
- **Disclosure:** during the licence review (`docs/LOADER_REVIEW.md`) the author (Claude) read Ultimate ASI Loader's build file, its release packaging script and its readme. The source tree was then deleted from the workspace and was **not opened again** while `mf-loader` was written. What the loader takes from that exposure is limited to the public fact that a proxy `dinput8.dll` forwards DirectInput exports and loads `.asi` files from the game folder, `scripts` and `plugins`.
- The PE reader (`pe.rs`) is our own, written from the published PE/COFF specification.
- `tests/denylist.rs` fails the build if the loader source names memory-patching, hooking, module-hiding or anti-cheat-interference APIs.
