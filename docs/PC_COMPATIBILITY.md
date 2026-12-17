# PC save compatibility (Stage 3.1)

Evidence labels: **[Page]** read on a cited page; **[Reported]** a third party's claim not verified by us; **[Unknown]** not established. Nothing here has been tested on a real save yet.

## 1. Save locations

| Game | Default folder | Source |
|---|---|---|
| GTA V Legacy | `C:\Users\<user>\Documents\Rockstar Games\GTA V\Profiles\<8-character id>` | [gtasnp.com](https://gtasnp.com/help/games/gtav) [Page] |
| GTA V Enhanced | `C:\Users\<user>\Documents\Rockstar Games\GTAV Enhanced\Profiles\<8-character id>` | [gtasnp.com](https://gtasnp.com/help/games/gtav) [Page] |
| Red Dead Redemption 2 | `C:\Users\<user>\Documents\Rockstar Games\Red Dead Redemption 2\Profiles\<8-character id>` | [gtasnp.com](https://gtasnp.com/help/games/rdr2) [Page] |

The 8-character folder is one per Rockstar Social Club account. Users can move their Documents folder, so locations are *candidates*; the user can always choose a folder manually, and ModForge validates what it finds rather than trusting the path.

File naming [Page]: `SGTA5####` for GTA V and `SRDR3####` for RDR2, where `####` is the slot number minus one (slot 2 = `SGTA50001`; the autosave, slot 16 = `SGTA50015`).

## 2. Legacy and Enhanced are not interchangeable

- They use separate folders (above).
- Rockstar's documented route between them is a **one-time, one-way** server-side migration: upload from Legacy, download in Enhanced, once per account, and progress made afterwards on Legacy does not carry over. [[Rockstar support](https://support.rockstargames.com/articles/mmRgMVfuQC3xNzXK4Cq9b)] [Page]
- A third-party converter says both editions share the same inner data blocks but that the Enhanced schema is newer, and that Legacy saves were untested. [[gta5-save-converter](https://github.com/rkzofficial/gta5-save-converter)] [Reported]

Decision: **separate adapters per edition** (`gta5-legacy-pc`, `gta5-enhanced-pc`, `rdr2-pc`). ModForge will never treat a Legacy save as an Enhanced save, and Save Comparison will refuse to compare across editions.

## 3. File structure (as reported by third parties)

From [gta5-save-converter](https://github.com/rkzofficial/gta5-save-converter) and [HTOS notes](https://deepwiki.com/hzhreal/HTOS/4.1-rockstar-games-(gta-v-rdr2)) — [Reported], to be confirmed on real files:

| Part | GTA V PC | RDR2 PC |
|---|---|---|
| Header | version at `0x000`; 256-byte UTF-16LE title at `0x004`; title hash at `0x104` | header layout not described on the page read |
| Payload start | `0x108` | `0x110` |
| Payload | AES-256, encrypted with a game-level key | AES-256, encrypted with a game-level key |
| Inner magic | `PSIN` (RAGE data) | `RSAV` |
| Checksums | Jenkins one-at-a-time ("JOOAT"/joaat) for the title hash and an inner `CHKS` block | same family |

The header is **not encrypted**. So these can be read with **no decryption**: the save's title, the version, the file size, the modified time and our own BLAKE3 hash. That is enough for detection, listing, organising, backup, restore and file-level comparison.

## 4. Editing: the blocker

Editing a value means decrypting the payload, changing bytes, fixing checksums and re-encrypting. The key is a fixed game-level key. Third-party tools publish or embed it. This research did **not** retrieve it and ModForge contains no such key.

Why this needs Joe's decision, not an engineering default:

- The Phase 2 brief says "do not bypass DRM, encryption or game security protections". Whether a save-file key counts as one is a policy and legal question, and the brief's PC section says "where technically supported" without answering it.
- Rockstar's terms and the online-mode risk (editing a save used in GTA Online, bans) were not researched.
- Sourcing the key from third-party repositories raises the same licence and provenance questions the brief raises for code.

Suggested default until decided: **PC support is read-only plus backup/restore/compare**, and every editing control is hidden or labelled "Not yet supported". This still delivers the PC Save Manager, Explorer (header level), Backup Manager, Restore Centre and file-level Comparison.

## 5. Planned first adapter: GTA V Legacy

Scope of Stage 3.4 (read-only unless the key decision is made):

1. Discover candidate Profile folders and let the user choose one manually.
2. Identify `SGTA5####` by name and header; reject anything else with a reason.
3. Show: slot number (from name), title, header version, size, modified time, BLAKE3.
4. Back up and restore through `mf-backup`, with the safety backup before any replace.
5. Compare two Legacy saves at file level: identical, differing size, differing hash. No field-level claims.
6. Test on saves the user copies from their own machine, plus synthetic fixtures.

## 6. Open questions (to answer on real files)

- Exact header integer sizes and whether Legacy and Enhanced headers differ in version value.
- Whether save files from different game updates change the header.
- Whether Epic, Steam and Rockstar Launcher copies all use the folder layout above. Only the paths in section 1 were read; store-specific differences were not researched.
- Behaviour when Social Club / Cloud Saves overwrites a local save.

## 7. Test fixtures

Only saves from the user's own installs or files built by us. No saves from other people, no distribution of Rockstar data. Fixtures that are synthetic get the same file names and a header we generate, and are labelled as synthetic in the tests.


## Stage 3.3 addendum
Implemented read-only: detection, header inspection, payload entropy check, import/export of copies, backup/restore, file-level comparison. Editing is deliberately absent for GTA V Legacy, GTA V Enhanced and RDR2 until the format and cryptographic requirements are validated against real saves (owner decision 2). No real save has been used in testing; only synthetic fixtures.
