# Changelog

## 2.0.0-alpha.1 (unreleased)

The start of ModForge 2.0. Phase 1: foundations.

### New
- Redesigned app: new frame, navigation, Overview and typography, built around your games.
- Go to any page, game or setting with Ctrl+K. Collapse the sidebar with Ctrl+B.
- Updates page with stable and development channels, release notes, progress and a history of what happened.
- Accent colours for every standard theme, and three new themes: Graphite, Midnight and Ember.
- Check again for updates while one is on offer.
- Help and Support page with answers and a report you can copy.
- The Overview shows what works for each game, and what needs your attention.
- Planned pages for Discover, Graphics Studio, Performance Centre, Hardware Centre and Downloads. They say what is coming and have no controls.
- New app icon and installer artwork.

### Changed
- Updates are checked, downloaded and installed by the native side. The feed is validated, the signature is tied to the version, and the database is copied first.
- The database is also copied before it is upgraded.
- Test builds follow the development channel until you choose one.
- Pages load when first opened. The main script is half its previous size.
- Runtime Centre and ModForge Live moved to Settings, In-Game Tools.
- Glow and gradient effects are off unless you turn them on.
- Publisher name is now Frontline Systems.

### Removed
- Fixed "Ready" statuses, the permanent "Downloads 0" and the empty performance dials on the old Overview.
- The old Profiles page. Mod profiles are in Mod Centre.
- "Coming soon" labels for FiveM Centre, Audio Studio and ModForge Store.
- Empty Downloads and Notifications settings.

### Fixed
- A release whose tag does not match its version now stops the build. Tags v0.4.28 and v0.4.29 both built installers named 0.4.27.
- A page that crashes no longer takes the whole app with it.

## 0.4.29 and earlier

See the commit history and `docs/archive-0.4`.
