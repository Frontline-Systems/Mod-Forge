# Releasing and updating ModForge

ModForge ships as a Windows installer (NSIS, per-user, no admin prompt). Installed copies update themselves
from **Settings → Updates**. Your backups, mod library and database are in the data folder, which updates never touch.

## One-time setup
1. Put the project in a GitHub repository.
2. In `src-tauri/tauri.conf.json`, the updater endpoint already points at `Frontline-Systems/Mod-Forge`; change it only if the repository moves.
3. In the repository: Settings → Secrets and variables → Actions → add
   - `TAURI_SIGNING_PRIVATE_KEY` = the contents of `modforge.key` (kept private, never commit it)
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` = leave empty (the supplied key has no password)
   The matching public key is already in `tauri.conf.json`. Lose the private key and existing installs can never update.
   To use your own key instead: `npx tauri signer generate -w modforge.key`, then replace `pubkey` in the config.
   Changing the key means everyone must reinstall once.
4. If the repo is private, the updater cannot read it. Make it public or host `latest.json` and the installer elsewhere
   and point `endpoints` there.

## Every release
1. Raise the version in `package.json`, `Cargo.toml` (workspace) and `src-tauri/tauri.conf.json`. They must match.
2. Commit, then `git tag v0.2.1` and `git push --tags`.
3. The workflow tests, builds the installer, signs it and publishes the release with `latest.json`.
4. First install: download `ModForge_x.y.z_x64-setup.exe` from the release page. After that, installed copies
   offer the update in Settings → Updates and restart into it.

## Local installer build (no auto-update publishing)
```
$env:TAURI_SIGNING_PRIVATE_KEY = (Get-Content modforge.key -Raw)
npm run tauri build
```
Output: `src-tauri\target\release\bundle\nsis\`.

## Not done
- The installer is not code-signed with a Windows certificate, so SmartScreen will warn on first run. Updates are
  still checked against the ModForge signature.
- Built and run only by the workflow on Windows; I could not build or run an installer from my environment.
