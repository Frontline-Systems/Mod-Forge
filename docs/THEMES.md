# Theme & Appearance Centre

Part of Phase 4. Settings > Appearance & Themes.

## How it works
- `src/lib/themes.ts` is the whole engine: semantic tokens (background, card, sidebar, border, text, primary, secondary, glow, gradient) are turned into CSS variables on `<html>` by `AppContext`. Pages and components only read the variables, so there is one set of components for every theme.
- Built-in themes: Forge Red (default), Electric Blue, Emerald Green, Royal Purple, Titanium Silver, Black & Gold (palettes from the brief), plus seasonal Halloween, Christmas and New Year. Add a theme by adding one entry to `STANDARD` or `SEASONAL`.
- Charcoal / True black is a separate Background setting. Glow, gradient, radius, scale, density, sidebar and motion are separate settings too.
- Warning, error and success colours (`--ok --warn --bad`) never change with the theme.
- An unknown or deleted theme falls back to Forge Red.

## Custom themes
Stored in the `custom_themes` setting (a JSON list, max 24, max 96 KB). The file format is versioned and data only:
`{"format":"modforge-theme","version":1,"name":"…","colors":{primary,secondary,background,card,sidebar,border,text},"glow":0-100,"gradient":0-100}`.
Import accepts exactly these keys, `#RRGGBB` colours, a plain name and whole-number ranges. Anything else (extra keys, CSS, scripts, other versions) is rejected. The backend also checks that the stored value is a JSON list of objects.

## Seasonal
- Effects (fog, pumpkins, lights, snow, sparkle) are click-through, sit under dialogs, pause when the window is hidden and are removed by Reduce Motion.
- Automatic switching is off by default: Halloween 20 Oct to 1 Nov, Christmas 15 to 26 Dec, New Year 27 Dec to 3 Jan. The saved theme is never overwritten, so it returns when the window ends. Choosing a theme by hand stops the automatic switch for that season.

## Overview banner
Modes: ModForge Original (original vector artwork drawn for ModForge), installed game artwork, rotating game artwork (every 10 s, not under Reduce Motion), seasonal artwork (original vector scenes), custom local image (PNG/JPEG/WebP checked by content, up to 40 MB, 4K fine) and disabled. Position, brightness, overlay and height are adjustable. Images use cover fit, never stretched. Game artwork comes from the existing artwork service.

## Restore
"Restore Theme Defaults" resets theme, background mode and seasonal switching. "Restore All Appearance" resets every appearance setting. Neither touches saved custom themes, games, mods, saves, backups or other settings.

## Status
Verified in the browser preview and by unit tests. Not yet verified on a real Windows desktop: interface scale (uses CSS zoom), banner image loading from disk, file export download and the native file picker.
