# ModForge Live: in-game menu (v0.4.26, compact redesign)

Status: **implemented, compiled and unit-tested; NOT yet seen in a real game.** Goal of this milestone: see ModForge Live open inside GTA V Legacy using our own loader and runtime. Every game function stays disabled; only menu preferences change.

## How it works (and the decisions behind it)
| Topic | Decision | Why / limit |
|---|---|---|
| **Showing the menu** | A separate **layered, topmost, click-through window** is placed over the game's window and drawn from a software canvas with **per-pixel alpha** (`UpdateLayeredWindow` + `AC_SRC_ALPHA`), never activated (`WS_EX_NOACTIVATE`). | No hooking of Direct3D/`Present`, no patching, no access to game memory. Consistent with the loader's rules. **Limit:** works with the game in **borderless windowed** mode only; Windows does not composite other windows over true exclusive fullscreen. |
| **Position & look** | **Top-left by default**, compact like vMenu: A 300 px wide, B and C 440 px (at 1080p). Position (3×3 grid) plus **offset X/Y** (±600/±400 px at 1080p), size 70–130 %, transparency, font size, theme/accent/background all sync with the Desktop. Only the menu's own panel is drawn; everything around it is fully transparent so the game is visible. | Layouts A/B/C switch live (layout key). |
| **Open / close** | Default **F5** (keyboard) or **LB+RB** (controller); toggle or hold-to-open (pref). Back (default **Backspace**; Escape is left to GTA's pause menu) at the top level also closes. | Same binds as the Desktop preview. |
| **Input** | Polled (`GetAsyncKeyState`, XInput loaded at run time) **only while the game or the menu is the foreground window**. | Nothing is intercepted. **Consequence:** in *poll* mode the game still receives the keys. Default mode **focus** gives the menu keyboard focus while open so the game does not (the game pauses like an Alt-Tab). Unverified whether this feels right; first thing to check. |
| **Layouts** | Same state machine for A, B and C; **B default**. Layout key (F7 / Y) cycles, keeps your place. | `crates/mf-live` is a port of the Desktop's `model.ts` and `nav.ts`; `data/menu.json` is checked against `model.ts` by `npm run test:ui`, so the menus cannot drift apart. |
| **Icons** | Real vector icons: the same SVG paths as the Desktop (`data/icons.json`, generated from `iconPaths.ts`, checked by `npm run test:ui`), flattened and stroked with anti-aliasing by `mf-live::raster`. | No letter badges remain. |
| **Preferences sync** | `%LOCALAPPDATA%\ModForge\live\prefs.json` holds the Desktop's JSON plus `_by` / `_at`. Desktop writes on every save; the game re-reads within ~1 s; game changes (layout, section) are written back and the Desktop adopts them within ~3 s. | Last writer wins; each side applies only what the other wrote. |
| **Performance** | Frames are only repainted when something changed; the overlay loop sleeps (33 ms closed, 16 ms open). Render time, count and slow passes are written to `live\status.json` and shown in Desktop → In-Game Menu → Installation & diagnostics. | Numbers come from the real game only once tested. |
| **Safety** | Not started if an anti-cheat module is detected; panics in the overlay thread are caught (five in a row switch the overlay off); the menu can be turned off from the Desktop (`ingameEnabled`); every game item shows "Not available yet". | The runtime itself still refuses all writes. |

## What the automated tests cover (SIMULATED, not a game)
- `mf-live` (Linux + Windows CI): preference validation, navigation for all layouts (ported tests plus fuzzing), open/close toggle and hold, key repeat, controller chords, layout switching, draw-list geometry (everything inside the frame, exactly one selected row, no invented data), preferences file round trip between Desktop and game.
- Windows CI: real GDI paints all three layouts, checks background/selected-row/text pixels and a time budget; an overlay window is created and updated with `UpdateLayeredWindow`.
- `scripts` SVG export (`cargo run -p mf-live --example export_svg`) was used to inspect all three layouts.

## In-game checks for Joe (borderless windowed, Story Mode, ModForge Loader + Runtime installed)
| # | Check | Pass if |
|---|---|---|
| L1 | Start GTA V, wait for the menu to load, press F5 | Menu appears over the game, Layout B |
| L2 | Press the open key again / Backspace at the top level | Menu closes; game resumes |
| L3 | Arrows + Enter + Backspace, then A/B/D-pad on a controller | Cursor moves; sections open/close; no stuck keys |
| L4 | While the menu is open, check the game | In focus mode: the game did **not** move your character. If it did, switch Input mode to Poll in Desktop and tell me what happened either way |
| L5 | F7 / Y | Cycles B→C→A; place kept |
| L6 | Change theme/size/transparency in Desktop while the game runs | Menu follows within a second or two |
| L7 | Change layout in the game, alt-tab to Desktop | Desktop shows the new layout within a few seconds |
| L8 | Play 10 minutes with the menu opened and closed repeatedly | No flicker, no FPS drop you notice, no crash. Check Desktop → In-Game Menu → Installation & diagnostics for render times |
| L9 | Select a vehicle/world item | Only "Not available yet…" appears; nothing happens in the game |
Please send `%LOCALAPPDATA%\ModForge\runtime\runtime.log` (the `live:` lines), `live\status.json`, and `loader\last-run.json` + `loader.log`.

## Known gaps
Exclusive fullscreen unsupported; letter icons; no in-game text input; no sounds; focus/poll behaviour unverified; unknown whether GTA V pauses when the menu takes focus on this build; Enhanced and RDR2 not covered; no native access, so nothing can act on the game.


## v0.4.26 changes and the black-background diagnosis
Symptom reported: a black background in game. Two causes were found by reading the code (the screenshot was not seen), and both are removed:
1. **Focus mode was the default.** Taking foreground focus can pause or blank a borderless GTA V. The default is now **poll**, the menu never activates and the window is created with `WS_EX_NOACTIVATE`; showing it uses `SWP_NOACTIVATE`. Opening/closing does not touch focus, fullscreen state or Direct3D, so the game keeps rendering. *Limit:* in poll mode the game also receives the menu keys until native access exists; Focus mode stays available, with a warning.
2. **The old painter filled an opaque rectangle and clipped it with a window region and a constant alpha.** That could show black rectangles or corners. The menu is now composited in software into a premultiplied RGBA canvas; the area outside its rounded shapes has alpha 0. No window region is used. GDI only produces text coverage masks.
Transparency now acts on the panel (row backgrounds are a little more opaque, the selected row and all text are fully opaque), so text stays readable at low settings.

Not done on purpose: *real-time display of gameplay edits* (needs native access and in-game verification; menu entries stay disabled), FiveM (its own menu in FiveM Centre later). Story Mode only.

Test results (all SIMULATED, not a game): mf-live raster tests prove corners/outside pixels have alpha 0, premultiplied invariant, every icon draws inside its box; Windows CI runs the real GDI text path and `UpdateLayeredWindow` with per-pixel alpha. **Real in-game look is untested until Joe runs L1–L9.**
