# Release checklist (do not publish the draft until every box is ticked)

The tag build creates a **draft** release. Installed copies cannot see a draft, so nothing ships until you publish it.

## 1. Build
- [ ] Actions run for the tag is green (tests, typecheck, installer build).
- [ ] Draft release lists: `ModForge_<ver>_x64-setup.exe`, its `.sig`, and `latest.json`.
- [ ] `latest.json` shows the right version and a URL under `Frontline-Systems/Mod-Forge`.

## 2. Fresh install (Windows 10/11, ideally a clean user or VM)
- [ ] Download the setup from the draft (you must be signed in to GitHub). Branded installer art shows.
- [ ] Installs without admin rights, launches, no crash on first start.
- [ ] Sidebar shows Overview, Game Library, Downloads, Profiles, Game File Studio, Save Studio, Backups, Settings.
- [ ] Settings → About shows the new version.

## 3. Existing functionality (nothing regressed)
- [ ] Overview detects your installed games as before.
- [ ] Game File Studio: scan a mods folder; preview a change (do not apply to a live game folder).
- [ ] Backups: create, verify and restore a backup of a throwaway folder.
- [ ] Settings → change theme and backup folder; restart; settings persisted.

## 4. Save Studio (use COPIES of saves, never your only copy)
- [ ] PC Save Manager → Scan this PC: finds your GTA V / RDR2 save folders (or says folder not found).
- [ ] Save Explorer on one save: fields shown, payload marked Protected, nothing claims to be editable.
- [ ] Back up a save; the backup shows Verified. Restore it onto a **copy**; confirm the file is identical.
- [ ] Import a file; the original is untouched. Export a copy to a folder; refuses to overwrite.
- [ ] PS5 Save Manager shows the "not available" banner; Save Editor, Character Studio, Vehicle Studio say not supported.
- [ ] Settings → Save Cloud address empty: status says Not configured and Cloud processing says no capability / not configured. Nothing is uploaded.

- [ ] PC Save Manager → Create report… writes a text file with no save contents.

## 4b. PS5 Save Manager
- [ ] Sidebar has "PS5 Save Manager" with 14 section tabs.
- [ ] Connect PS5 shows only "Not connected" as current; there is no fake Connect button.
- [ ] My Consoles: add, edit, remove a label. Removing leaves saves alone.
- [ ] Import any file as a PS5 package (a copy of any harmless file is fine): it appears in My Saves, Game Library groups it, Transfer History records it, original untouched.
- [ ] Character Studio, Vehicle Studio and Save Studio say unavailable. Save Cloud says Not configured and nothing uploads.

## 5. Updating (needs two published releases, so use a pre-release test)
- [ ] Install the previous published version.
- [ ] Publish the new release only after steps 2-4 pass on the new installer.
- [ ] Settings → Updates → Check: offers the new version, installs, restarts into it, data and settings intact.

## 6. Publish
- [ ] Edit the draft, untick "pre-release" if ticked, click **Publish release**.

## 0.4.0 additions
- [ ] `cargo test --workspace --exclude modforge` and `npx tsc --noEmit` pass
- [ ] Controlled real-game test in `PHASE4_TESTING.md` completed on a copy
- [ ] Mod Installer and Repair Centre open in the installed build; the Phase 2 Mods tab still works
- [ ] Update from the previous installed version keeps the library, backups and history

## Games Library V2 additions
- [ ] On a copy: Scan for Games lists the install and adds nothing until selected
- [ ] Locate Folder rejects a wrong-edition folder and keeps the old path
- [ ] Graphics Settings shows the real values from your settings.xml; apply, then Restore previous
- [ ] Pre-Launch Check shows integrity as Not checked; Launch Game starts the game and the history shows "process started"
