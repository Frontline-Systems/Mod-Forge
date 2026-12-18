# RPF archive research and engine plan

Independent research for Game File Studio. Status: stages 1 to 5 built as read-only and experimental, for unencrypted archives only. Stages 6 to 8 are unavailable.

## 1. What an RPF is
RPF ("Rage Package File") is Rockstar's archive container: a header, a table of contents (TOC) of 16-byte entries, a name table, and file data aligned to 512-byte blocks. Directories are entries that list a contiguous range of other entries, so an archive is a tree inside one file. GTA V Legacy (PC) uses version 7 (`RPF7`).

Fields used by `mf-rpf` (from publicly documented community descriptions; **not checked against real retail archives here**):
- Header, 16 bytes, little-endian: magic (`7FPR` on disk, i.e. `RPF7`), entry count, name-table length, encryption marker.
- Encryption marker: `OPEN` = TOC stored plain; `0x0FFFFFF9` = AES; `0x0FEFFFFF` = NG.
- Entry, 16 bytes. Directory: name offset, marker `0x7FFFFF00`, first child index, child count. Binary file: 16-bit name offset, 24-bit stored size (0 = stored plain), 24-bit offset in 512-byte blocks, uncompressed size, per-file encryption type. Resource file: as binary, but the offset's top bit is set and the last two words are system/graphics flags.
- Entry 0 is the root directory. Names are NUL-terminated strings in the name table.

## 2. Versions and games
| | Layout | Status in ModForge |
|---|---|---|
| GTA V Legacy (PC) | RPF7; retail archives encrypt the TOC | Identified. Contents only readable for `OPEN` archives. |
| GTA V Enhanced | Archive format not verified by us; may differ | Identified by header only; contents not read. |
| RDR2 | `RPF8` | Identified by header only. Layout not implemented. |

Anything other than RPF7 is reported "recognised, layout not implemented". We do not assume the layouts are the same.

## 3. Compression and encryption
- Binary files may be deflate-compressed; resource files are compressed with game-specific flags. Neither decoder is implemented or verified, so those entries are listed, not extracted.
- Retail archives encrypt the TOC with AES or NG. The keys live inside the game executable. **ModForge does not extract, bundle, guess or brute-force keys, and does not analyse the executable for them** (docs/LOADER_SCOPE.md, docs/LEGAL_QUESTIONS.md). Such archives are shown as locked with that reason. This is a deliberate limit, not an unfinished feature.

## 4. Licensing
- No code from any existing archive editor was copied or ported. Existing community tools (some under GPL or similar terms) were not used as a source of code. `mf-rpf` is written from the layout above and depends only on `blake3` (Apache-2.0/CC0) and `serde` (MIT/Apache-2.0).
- If a permissively licensed (MIT/Apache-2.0/BSD) library is later considered for compressed data (for example deflate), it is added only after its licence is recorded in docs/PROVENANCE.md.

## 5. Validation
`open` never trusts the table. It checks: counts and sizes against limits and file length; the root is a directory; directory ranges are inside the table; each entry is reachable once (cycles and shared children are errors); depth limit; names are in the name table and safe as file names (no separators, `..`, drive letters, control characters); file data lies inside the file, after the TOC, and does not overlap other data. Problems are reported with severity; extraction refuses unsafe names and invalid ranges. A test feeds every truncation and every single-byte corruption of a sample archive through open, extract and preview to confirm nothing panics.

## 6. Stages
| # | Stage | Status |
|---|---|---|
| 1 | Research format and licensing | Done (this document) |
| 2 | Read supported archive structures | Experimental: `OPEN` RPF7 only |
| 3 | Browse contents | Experimental: tree, breadcrumbs, search, support status |
| 4 | Extract | Experimental: stored files only, checksum verified; never writes to the archive |
| 5 | Preview formats | Experimental: text and hex of stored files |
| 6 | Replace files in workspace copies | **Unavailable** (needs archive writing) |
| 7 | Rebuild and verify | **Unavailable** |
| 8 | Test in-game | **Unavailable** |

Original game archives are opened read-only and never modified. The tests confirm an archive's bytes and modification time are unchanged after reading and extracting.

## 7. What would unblock more
- A set of unencrypted archives (for example, ones the user created) to test the layout against real data.
- Written guidance from a solicitor on handling encrypted archives (see docs/LEGAL_QUESTIONS.md). Until then stages 2 to 8 stay limited to what is described above.
