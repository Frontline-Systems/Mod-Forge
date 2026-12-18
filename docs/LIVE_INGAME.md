# ModForge Live: in-game menu (v0.4.25, Phase 5 start)

Status: **implemented, compiled and unit-tested; NOT yet seen in a real game.** Goal of this milestone: see ModForge Live open inside GTA V Legacy using our own loader and runtime. Every game function stays disabled; only menu preferences change.

## How it works (and the decisions behind it)
| Topic | Decision | Why / limit |
|---|---|---|
| **Showing the menu** | A separate **layered, topmost, click-through window** is placed over the game's window and painted with GDI. | No hooking of Direct3D/`Present`, no patching, no access to game memory. Consistent with the loader's rules. **Limit:** works with the game in **borderless windowed** mode only; Windows does not composite other windows over true exclusive fullscreen. |
| **Open / close** | Default **F5** (keyboard) or **LB+RB** (controller); toggle or hold-to-open (pref). Back at the top level also closes. | Same binds as the Desktop preview. |
| **Input** | Polled (`GetAsyncKeyState`, XInput loaded at run time) **only while the game or the menu is the foreground window**. | Nothing is intercepted. **Consequence:** in *poll* mode the game still receives the keys. Default mode **focus** gives the menu keyboard focus while open so the game does not (the game pauses like an Alt-Tab). Unverified whether this feels right; first thing to check. |
| **Layouts** | Same state machine for A, B and C; **B default**. Layout key (F7 / Y) cycles, keeps your place. | `crates/mf-live` is a port of the Desktop's `model.ts` and `nav.ts`; `data/menu.json` is checked against `model.ts` by `npm run test:ui`, so the menus cannot drift apart. |
| **Icons** | Letter badges. | The Desktop's vector icons are not drawn in-game yet. |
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
| L2 | Press F5 again / Esc at the top level | Menu closes; game resumes |
| L3 | Arrows + Enter + Esc, then A/B/D-pad on a controller | Cursor moves; sections open/close; no stuck keys |
| L4 | While the menu is open, check the game | In focus mode: the game did **not** move your character. If it did, switch Input mode to Poll in Desktop and tell me what happened either way |
| L5 | F7 / Y | Cycles B→C→A; place kept |
| L6 | Change theme/size/transparency in Desktop while the game runs | Menu follows within a second or two |
| L7 | Change layout in the game, alt-tab to Desktop | Desktop shows the new layout within a few seconds |
| L8 | Play 10 minutes with the menu opened and closed repeatedly | No flicker, no FPS drop you notice, no crash. Check Desktop → In-Game Menu → Installation & diagnostics for render times |
| L9 | Select a vehicle/world item | Only "Not available yet…" appears; nothing happens in the game |
Please send `%LOCALAPPDATA%\ModForge\runtime\runtime.log` (the `live:` lines), `live\status.json`, and `loader\last-run.json` + `loader.log`.

## Known gaps
Exclusive fullscreen unsupported; letter icons; no in-game text input; no sounds; focus/poll behaviour unverified; unknown whether GTA V pauses when the menu takes focus on this build; Enhanced and RDR2 not covered; no native access, so nothing can act on the game.
