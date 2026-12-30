# Windows test checklist

For a real Windows PC. Automated runs on GitHub's machines check most of this too, but only a real PC shows real games, real artwork, your own graphics card, display scaling and what SmartScreen does.

About 45 minutes. Note the step number of anything that looks wrong.

## Before you start

- [ ] Close ModForge.
- [ ] Copy the folder `%APPDATA%\ModForge` somewhere safe. This is your 0.4 data. To go back later, uninstall, put this copy back and install 0.4.29 again.
- [ ] Download both files from the workflow run page (you must be signed in to GitHub):
  - `ModForge-update-test-kit`
  - `ModForge-windows-test-installer`
- [ ] Unzip each one into its own folder.

Do part A first, then part B. The test kit versions are numbered 1.99.0 so that the normal 2.0.0 build installs over them.

Windows will show a blue SmartScreen warning for each installer, because there is no Windows publisher certificate yet. Choose **More info**, then **Run anyway**. Leave your antivirus on. If it blocks something, stop and note its name and message.

---

## Part A: the updater

### Install the first test version
- [ ] A1. Run `1 Install this first - ModForge 1.99.0-alpha.1.exe`. It does not ask for administrator rights.
- [ ] A2. ModForge opens. The bottom left says **1.99.0-alpha.1** and **Update test build**.
- [ ] A3. Your 0.4 games, theme and backups are there.
- [ ] A4. Choose a theme and an accent you will recognise.

### Manual check, and nothing published
- [ ] A5. Run `2 Start the test feed.cmd` and press **2** (Nothing published).
- [ ] A6. In ModForge: Updates, **Check for updates**. It says **No releases on this channel yet**.

### Channels
- [ ] A7. Press **1** in the feed (Genuine update). In ModForge choose **Stable**. Still no releases.
- [ ] A8. Press **7** (Test build on Stable), then Check for updates. It is refused because it is a development build.
- [ ] A9. Press **1**, then choose **Development**. **ModForge 1.99.0-alpha.2 is ready** appears, with release notes.

### Bad updates must be refused
For each: press the number, choose **Check again** (or Check for updates), then **Download and install**. Each must end with **The update was not installed**, and the bottom left must still say alpha.1.
- [ ] A10. **3** Package changed: not signed, or changed on the way.
- [ ] A11. **4** Signed with another key: the same message.
- [ ] A12. **5** Lies about its version: the signature does not match the version.
- [ ] A13. **6** Download breaks halfway: the download was interrupted.
- [ ] A14. Close the feed window, then Check for updates. It could not reach the update server.

### The real update
- [ ] A15. Start the feed again (it starts on 1). Close ModForge and open it. Within about 10 seconds, **Update to 1.99.0-alpha.2** appears in the title bar without you checking.
- [ ] A16. Click it, then **Download and install**. The progress bar moves.
- [ ] A17. ModForge closes, a small installer window appears, and ModForge opens again by itself.
- [ ] A18. The bottom left says **1.99.0-alpha.2**.
- [ ] A19. Updates, Update history says **Installed** for this update and **Not installed** for the bad ones.
- [ ] A20. Your theme, accent, games and backups are still there.
- [ ] A21. Close the feed window.

---

## Part B: the application

### Install
- [ ] B1. Run `ModForge_2.0.0-alpha.1_x64-setup.exe`. The installer shows the red M mark.
- [ ] B2. ModForge opens. The bottom left says **2.0.0-alpha.1**, with no "Update test build".
- [ ] B3. The taskbar, desktop shortcut and Start menu show the red M icon.
- [ ] B4. In Windows Settings, Apps, Installed apps: one ModForge, by Frontline Systems.
- [ ] B5. Theme, accent, games and backups are still there.

### Window
- [ ] B6. Drag the window by the title bar and by the logo. Double-click the title bar. Snap it to the side of the screen.
- [ ] B7. Minimise, maximise, restore, and resize from the edges and corners.
- [ ] B8. Text is sharp at your display scaling. If you have two screens, move it between them.

### The 15 pages
Open each one. It loads, nothing overlaps, and nothing is cut off.
- [ ] B9. Overview, Games Library, Discover
- [ ] B10. Save Studio, Graphics Studio, Mod Centre, Game File Studio
- [ ] B11. Performance Centre, Hardware Centre, Repair Centre, Backup Centre
- [ ] B12. Downloads, Updates, Settings, Help and Support
- [ ] B13. Discover, Graphics Studio, Performance Centre, Hardware Centre and Downloads say they are not built yet.
- [ ] B14. Ctrl+K finds pages and games. Ctrl+B collapses the sidebar.

### The 12 themes
Settings, Appearance. Apply each one and look at the Overview.
- [ ] B15. Forge Red, Graphite, Midnight, Ember
- [ ] B16. Electric Blue, Emerald Green, Royal Purple, Titanium Silver, Black & Gold
- [ ] B17. Halloween, Christmas, New Year
- [ ] B18. Choose an accent. Close and reopen ModForge. Both choices are kept.

### Your real games
- [ ] B19. Overview, **Scan for games**. It finds the ones you have. Note any that are missing, and where they are installed.
- [ ] B20. Real artwork appears after a few seconds.
- [ ] B21. **Manage game** opens the game's own page.
- [ ] B22. FiveM is in the Games Library if you have it.

### Backup and recovery
Use a test folder, not a game.
- [ ] B23. Make a folder with two text files in it. Backup Centre: add the folder and create a backup. It says verified.
- [ ] B24. Change one file and delete the other. Restore the backup. Both files are back as they were.
- [ ] B25. A safety backup of the changed file is in the list.

### Help
- [ ] B26. Help and Support, **Copy report**. Paste it into Notepad. It does not contain your Windows user name.
- [ ] B27. **Open log folder** and **Open a new issue** both open. You do not need to send the issue.
- [ ] B28. Updates, Check for updates: **No releases on this channel yet**. This is right, because nothing is published.

### Uninstall
- [ ] B29. Uninstall from Windows Settings, Apps. ModForge and its shortcuts are gone.
- [ ] B30. `%APPDATA%\ModForge` is still there. Uninstalling keeps your backups on purpose.
- [ ] B31. Install 2.0.0-alpha.1 again. Your settings and games come back.

---

## Send back

- Windows version (press Windows+R, type `winver`)
- The step numbers that failed, with a screenshot
- The text from Help and Support, Copy report

**Phase 1 can close when every step in part A passes and no step in part B shows lost data or a crash.**
