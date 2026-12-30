# Update infrastructure

## Status

| Part | State |
|---|---|
| Update service, channels, manifest checks, history, database snapshot | Built and tested |
| A complete signed update from one version to the next | **Rehearsed on Linux** with a throwaway key: see below |
| The same on Windows through the NSIS installer | **Passed in automation** on Windows Server 2025. Not yet done on a real PC |
| A published release for installed copies to find | **None exists.** `latest.json` returned 404 on 30 December 2026 |

Automatic updates must not be described as working until part A of the Windows checklist has passed on a real PC.

## How an update happens

1. The app reads its channel's feed from GitHub Releases.
2. `mf-update` checks the feed: valid version, right channel, Windows x64 package present and signed, download address inside `Frontline-Systems/Mod-Forge`.
3. The user reads the release notes and chooses to install. Nothing downloads before that.
4. The package is downloaded and its signature checked against the public key in `tauri.conf.json`. `requireSignedVersion` also ties the signature to the version, so an old signed package cannot be passed off as a new one.
5. The database is copied to `db-snapshots`.
6. The installer runs, closes ModForge and opens the new version.
7. On that start, the update is recorded as installed only if the new version is the one running. Otherwise it is recorded as not installed, with the reason.

## Channels

| Channel | Versions | Feed |
|---|---|---|
| Stable | `2.0.0` | `releases/latest/download/latest.json` |
| Development | `2.0.0-alpha.2` and stable releases | `releases/download/channel-development/latest.json`, then stable |

GitHub never treats a pre-release as "latest", so `channel.yml` copies each published pre-release's feed to the fixed `channel-development` release. Until the user picks a channel, a pre-release build follows development and a finished build follows stable.

## Making a release

1. `node scripts/version.mjs --set 2.0.0-alpha.2`, then update `CHANGELOG.md`.
2. Commit. Tag **that commit**: `git tag v2.0.0-alpha.2 && git push origin v2.0.0-alpha.2`.
3. `release.yml` stops if the tag and the files disagree. Otherwise it tests, builds, signs and makes a **draft**.
4. Work through [RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md) on a real PC.
5. Write the release notes in the draft and publish it. `channel.yml` checks the feed.

The version check exists because tags `v0.4.28` and `v0.4.29` both point at a commit whose files say 0.4.27, so both built an installer named 0.4.27.

## Signing keys

- The private key is stored only as the repository secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, plus an offline copy. It is never committed.
- The 0.4 notes say the current key has no password. Replace it before the first public release: [SIGNING_KEYS.md](SIGNING_KEYS.md). No public release uses the old key, so this is the cheapest moment to change it.
- If the private key is lost, installed copies can never update again.
- This key is not a Windows code-signing certificate. Without one, SmartScreen warns about new installers.

## Rehearsal results, 30 December 2026

Two real builds of the app (2.0.0-alpha.1 and alpha.2), a local feed, a throwaway key, driven through the actual interface on Linux.

| Case | Result |
|---|---|
| No release published | "No releases on this channel yet" |
| Development build offered on the stable channel | Refused |
| Package changed by one byte | Refused, app unchanged |
| Package signed with another key | Refused, app unchanged |
| Alpha.2 package announced as alpha.9 | Refused, app unchanged |
| ModForge closed during the download | Recorded as not installed at next start |
| Genuine update, starting from a 0.4 (schema 9) profile | Installed. Alpha.2 running, theme and sidebar settings kept, two database snapshots made |


## Testing an update on Windows

Nothing has to be published. `node scripts/rehearsal.mjs <folder>` builds two signed test versions and a small feed that runs on the same PC. The **windows-test-build** workflow does this on every push and attaches `ModForge-update-test-kit`. The steps are in part A of [WINDOWS_TEST_CHECKLIST.md](WINDOWS_TEST_CHECKLIST.md).

| Safeguard | How |
|---|---|
| Test builds cannot be mistaken for real ones | They show "Update test build" and use version 1.99.0, below 2.0.0 |
| Ordinary builds contain no test code | It is behind the `rehearsal` build feature. `scripts/check-build.mjs` stops a build that contains it |
| Test keys stay separate | Made for one run, used and deleted. The production key is not used |

**Upgrading from 0.4:** the publisher name changed from "ModForge" to "Frontline Systems", and the installer stores its remembered folder under that name. Copies in the default folder are replaced as normal. Someone who chose a custom folder in 0.4 must choose it again.
