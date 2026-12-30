# Release checklist

A tag builds a **draft**. Installed copies see nothing until you publish it. Use a real Windows PC.

## Build
- [ ] The Release run for the tag is green.
- [ ] The draft has `ModForge_<version>_x64-setup.exe`, its `.sig` and `latest.json`.
- [ ] `latest.json` shows the same version as the tag.

## New install
- [ ] Installs without administrator rights and opens. The installer shows the ModForge mark.
- [ ] The version at the bottom left matches the tag.
- [ ] Every page in the sidebar opens. Ctrl+K and Ctrl+B work.
- [ ] Theme, accent and backup folder are still set after a restart.

## Upgrade
- [ ] Install the previous version, add a game, change the theme and make a backup.
- [ ] Install the new version over it. All three are still there.
- [ ] `%APPDATA%\ModForge\db-snapshots` has a new copy if the database changed.

## Existing tools, on a copy of the game
- [ ] Scan finds the installed games.
- [ ] Back up a folder, verify it and restore it.
- [ ] Install and uninstall a small mod. The original files are back.
- [ ] Save Studio finds, inspects and backs up a save.

## Publish
- [ ] Replace the placeholder release text with real notes. ModForge shows them.
- [ ] Pre-release is ticked for versions with a dash, and not for others.
- [ ] Publish. The **Update channel** run is green.
- [ ] In the previous version: Updates, Check, Download and install. It reopens on the new version and the history says Installed.
