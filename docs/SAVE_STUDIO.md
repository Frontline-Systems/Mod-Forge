# Save Studio (Alpha 0.3)

One sidebar entry, thirteen sections: Overview, My Saves, PS5 Save Manager, PC Save Manager, Save Explorer, Save Editor, Character Studio, Vehicle Studio, Save Comparison, Backup Manager, Restore Centre, Import & Export, Settings.

## What works (unit-tested with synthetic fixtures; not yet exercised on real saves)
- PC scan of `Documents\Rockstar Games` for GTA V Legacy, GTA V Enhanced, RDR2; manual folder and file import.
- Inspection of file and header fields; payload shown as protected (entropy measure), never decoded.
- Backup, verify, restore through the shared Phase 1 backup engine (a safety backup is taken before any overwrite).
- Export of copies (never overwrites, never writes into a game's save folder).
- File-level comparison of two saves of the same game.
- Read-only Save Cloud status.

## What does not
- No save editing of any kind. Save Editor, Character Studio and Vehicle Studio say so.
- No PS5 decrypt, edit, transfer or console connectivity. See PS5_COMPATIBILITY.md.
- Cloud upload exists but is refused unless the service reports a capability operational; today none is. See CAPABILITY_STATUS.md.

## Rules the code enforces
Originals are never modified. Imports are copies, hash-verified. Removing a record never deletes a game file. Unknown data is labelled, not guessed at. All network access is from Rust; the webview stays locked down.

## Tests
`cargo test -p mf-saves -p mf-db -p mf-core` and the full `cargo test --workspace --exclude modforge`.
