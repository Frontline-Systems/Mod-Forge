# ModForge Live: menu framework (0.4.19)

Scope of this stage: the menu interface framework, navigation, saved preferences and an interactive preview in ModForge Desktop.
**Nothing here touches a game.** No loader, runtime, native or in-game code was changed. Every item that would act on the game is
disabled and labelled as simulated. The in-game menu itself does not exist yet.

## Layout
`src/modules/live/`
- `model.ts` – pure data and rules: sections and items, the three layouts, themes, keybinds and conflict detection, preferences
  (`sanitise` validates and clamps every field; bad stored data falls back to defaults), game adapters list.
- `nav.ts` – pure navigation shared by all layouts (`step`, `fit`). Layouts only draw the state.
- `LiveMenu.tsx` – draws A (Compact), B (Control panel, default) and C (Controller) from the same state; one controller hook handles
  keyboard, gamepad (Gamepad API), repeat speed and sounds.
- `LiveSettings.tsx` – Desktop page "ModForge Live": Interactive preview, Layout & theme, Controls, Game preferences, Installation & diagnostics.
- `usePrefs.ts` – preferences stored as one JSON value in the settings table (`live_prefs`, max 8000 chars, validated in Rust and again on read).

## Behaviour
- Layout and colour theme are independent. Switching layout keeps the current section and needs no restart.
- Layout C has no Teleport tile (as designed); Teleportation is reached from World in C only.
- Emergency Response is optional: the menu works without it and the entry appears when it is (simulated as) installed.
- Controls: customisable keyboard and controller binds, toggle or hold-to-open, navigation speed, conflict detection, high contrast, reduce motion, text size.
- Themes: ModForge Red (default), Midnight Blue, Emerald Green, Royal Purple, Monochrome, Amber, plus seasonal Halloween and Christmas; accent/background overrides, transparency, size, position, font size, animations, sounds, notification position.

## Honest limits
- Simulated data only: the five saved vehicle names come from the design sheet and are labelled "simulated".
- Install / Update / Repair are disabled: there is no in-game menu build to manage. No settings are synchronised with a game yet.
- Only GTA V Legacy has a (simulated) menu. Enhanced, RDR2 and future single-player PC games are listed as planned.
- **FiveM is out of scope for ModForge Live in this phase.** All FiveM functionality (player, staff, server-owner and emergency menus, resource integration, dispatch/MDT, permissions, server branding) will be built separately in FiveM Centre as a dedicated FiveM Edition using authorised server resources with server-side permissions. FiveM Centre stays "Coming Soon". The menu model, navigation, themes and layouts are kept generic so that edition can reuse them.
- Gamepad navigation uses the browser Gamepad API and has not been tried with a physical controller in this build environment.
- The preview runs in the Desktop webview; how the in-game renderer draws these layouts is a later decision and depends on the loader and Native Game API.

## Tests
`npm run test:ui` (node:test, 14 tests, also run in CI): preference validation, conflicts, contrast colour, per-layout navigation,
layout switching, out-of-range cursor fuzzing.
