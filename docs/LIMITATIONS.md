# Known limitations, test results, next tasks (Alpha 0.2)

## Test results (Linux sandbox, not Windows)
- `cargo test --workspace --exclude modforge`: **59 passed, 0 failed** (backup 13, core 6, db 10, games 5, log 2, studio 23).
- `cargo clippy`: no warnings in the new code.
- `cargo check --target x86_64-pc-windows-gnu -p modforge`: passes with no warnings (includes all Studio commands and the Windows registry code).
- `npm run build` (tsc and vite): passes.
- UI rendered in a headless browser with a mocked native layer: all four Studio tabs and the install dialog load without console errors at 1360 and 900 pixels wide. Screenshots were reviewed and two layout bugs were fixed.
- Studio scenarios covered by tests: path traversal and link escape, mods folder preview and copy, originals unchanged, verification, conflict handling without overwrite, failure mid-copy with rollback, simulated crash with recovery, mod import, install with safety backup, uninstall restoring originals, user-modified files left alone, conflicting mods blocked, damaged library detected, enhanced/RDR2/FiveM writes refused.
- **NOT done:** launching the app, `tauri dev`, `tauri build`, packaging, and any run against a real GTA V installation. These need Windows and your game. Treat every write feature as untested on real data.

## Limitations
- Mods folder and mod install are labelled Experimental because they have only run on simulated installs. Do a first run on a copy or a spare install.
- The mods folder copy set is an assumption (see FORMATS.md). It can be large (tens of GB) and there is no cancel button. Free space is checked first when the drive reports it.
- If the mods-folder check after copying finds a mismatch, ModForge removes the files from that run rather than keeping a partial result.
- Mods are folders or single files. No zip, OIV or RAR import. Empty folders left after an uninstall are not removed.
- RPF: header only (see FORMATS.md). Byte order unconfirmed.
- Checksums and exports of multi-GB files take minutes and cannot be cancelled.
- Search is by file name and extension only, capped at 500 results.
- Recovering an interrupted operation rolls it back. It does not resume it.
- Enhanced, RDR2 and FiveM are read-only by design.
- No frontend unit tests. Placeholder icon. Text wordmark only.

## Next recommended tasks
1. Run on Windows with a spare GTA V Legacy copy, fix whatever surfaces, and confirm the mods folder content.
2. Confirm the RPF header byte order on a real archive and extend the tests with real header bytes.
3. Add cancel and resume for large copies.
4. Add a lawful, licensed route to RPF entry listing, or document it as out of scope.
5. Test GTA V Enhanced separately before enabling any writes there.
6. Frontend tests and a Windows CI build.
