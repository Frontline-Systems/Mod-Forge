# Building on Windows

## You need

- Windows 10 or 11, 64-bit
- [Node.js 22](https://nodejs.org)
- [Rust](https://rustup.rs) with the default MSVC toolchain
- Visual Studio Build Tools with "Desktop development with C++"
- WebView2 (already part of Windows 11 and current Windows 10)

## Run it

```powershell
git clone https://github.com/Frontline-Systems/Mod-Forge
cd Mod-Forge
git checkout modforge-2.0
npm ci
npm run tauri dev
```

The first build takes several minutes. A development copy uses the same data folder as an installed one: `%APPDATA%\ModForge`. Copy that folder first if you want to keep your 0.4 data untouched.

## Test it

```powershell
npm run typecheck
npm run test:ui
npm run test:rust
npm run version:check
```

## Build the installer

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content modforge.key -Raw
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "your key password"
npm run tauri build
```

The installer is `target\release\bundle\nsis\ModForge_<version>_x64-setup.exe`. Without the key the build stops at signing. For a local installer without update signing:

```powershell
npm run tauri build -- --config '{\"bundle\":{\"createUpdaterArtifacts\":false}}'
```

## Build it on GitHub instead

Push to `modforge-2.0`, or run **windows-test-build** from the Actions tab. The installer is attached to the run for 14 days and nothing is published.

## Check an installed copy

1. Install it. SmartScreen will warn, because there is no Windows publisher certificate yet: More info, Run anyway. Leave your antivirus on.
2. ModForge opens on the Overview. The version at the bottom left is the one you built.
3. If you had 0.4, your games, theme and backups are still there, and `%APPDATA%\ModForge\db-snapshots` holds a copy of the old database.
4. Scan for games. GTA V and Red Dead Redemption 2 appear with artwork.
5. Open every page in the sidebar. Press Ctrl+K and Ctrl+B.
6. Settings, Appearance: change the theme and the accent, close ModForge, reopen it.
7. Resize, maximise, minimise, and drag the window by the title bar and by the logo.
8. Updates: Check for updates. With nothing published it says "No releases on this channel yet".
9. Help and Support: Copy report, Open log folder, Open a new issue.

If something fails, send the copied report and the step number.

## Preview without building

`npm run preview:html` writes `dist-preview/ModForge preview.html`, one file that opens in any browser.
