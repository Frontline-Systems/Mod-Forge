# Security

## Reporting a problem

Use **Report a vulnerability** on the repository's Security tab if it is available. If it is not, open an issue that says only that you have a security report, and leave out the details. Never post passwords, keys or save files.

Only the newest release gets fixes.

## What ModForge will not do

- Change GTA Online or Red Dead Online, including online money.
- Cheat in multiplayer. FiveM support is for managing servers, resources and files, and development.
- Work around anti-cheat.
- Change files in the background or without showing you first.
- Contain proprietary encryption keys, or guess at encrypted save formats.
- Redistribute other people's mods without permission.
- Ask you to turn off antivirus.

## How that is enforced

| Risk | Protection | Where |
|---|---|---|
| The interface is compromised | It can only call named commands. It has no file, network, update or restart permission. A content policy blocks outside scripts | `src-tauri/capabilities`, `tauri.conf.json` |
| A malicious update | Fixed feed, checked manifest, signature tied to the version, refusal on any mismatch | `mf-update`, `updates.rs` |
| A malicious mod archive | Paths checked before extraction, limits on size and content, writes only into allowed folders | `mf-installer`, `mf-core::safety` |
| Path traversal | `..`, drive letters, absolute paths and links are refused | `mf-core::safety`, `mf-integration` |
| Losing files | Copy first, journal each step, verify checksums, roll back after a failure or crash | `mf-backup`, `mf-studio::journal` |
| Too much privilege | ModForge runs as a normal user. A narrow helper asks for administrator rights for one approved operation | `elevate.rs` |
| Private details in logs | The user folder is removed before anything is written | `mf-log` |
| False claims | A feature cannot be marked supported without a confirmed game version | `mf-integration` |

## Network use

ModForge contacts GitHub for updates, and Steam's image servers for artwork. SteamGridDB is used only if you add your own key. There is no telemetry and no account.

## Known gaps

- Installers have no Windows publisher certificate, so SmartScreen warns.
- The update key described in the 0.4 notes has no password. Replace it before the first public release (`docs/UPDATE_INFRASTRUCTURE.md`).
- A SteamGridDB key is stored as plain text in the local database.
- GitHub Actions are pinned to version tags, not commit hashes.
- No outside security review has been done.
