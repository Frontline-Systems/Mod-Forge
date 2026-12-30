# Morning report — v0.4.12 (Save Studio V3 overnight brief)

## 1. Work completed
- **Real "Recently accessed" tracking** — migration `0007_save_access`; opening a save in Save Studio is recorded in ModForge's own history (never touches the save). The overview no longer uses file modification dates.
- **Shared edit engine** (`mf-saves::edit`) — format-agnostic: stage → validate → diff → undo/redo → mandatory verified backup → temp file → verify → file-changed-since-load check → atomic replace → re-verify → restore on failure. Blocks while a game process is running. Save As never overwrites. 7 tests on a made-up format.
- **Shared game/save selector** on Save Editor, Character Studio, Vehicle Studio, World & Progression, Explorer and Comparison. Remembered between sessions; the most recently modified recognised save is *suggested*, never auto-selected.
- **Unsaved-changes prompt** when switching saves (Cancel / Apply [locked] / Discard and switch). Staged changes are kept per save across workspaces.
- **Redesigned** Save Editor, Vehicle Studio (garage layout), World & Progression (with Wardrobe Unlocks for Michael/Franklin/Trevor, category checkboxes, locked "Unlock all supported clothing", Story Progression panel). Character Studio gains the selector.
- **Background refresh** while Save Studio is open (list every minute, quiet read-only scan every 5 minutes; setting `ss_bg_refresh`).
- **Layout fixes** — stat tiles and tables no longer push the page wider at narrow windows (tables scroll inside their panel).
- **Research doc** — `docs/SAVE_FORMAT_RESEARCH.md`, with sources and status labels.

## 2. New functionality you can use now
Recently-opened list; remembered game/save; suggestion button; background refresh; unsaved-changes dialog (only appears once something can be staged).

## 3. Redesigned pages / 4. Screenshots
`SaveStudio-workspaces.jpg` (Save Editor, Character Studio, Vehicle Studio, Wardrobe Unlocks). All carry the badge "Design preview • Editing not yet available". **Deviation:** your images use a top tab bar for the Save Studio sections; I kept the approved left navigation panel and used a top tab bar only for each page's own sections.

## 5. Preview
`ModForge preview.html` rebuilt (sample data; "recently opened" is seeded with two sample saves).

## 6. Save-format findings
See `SAVE_FORMAT_RESEARCH.md`. Official sources confirm only the RDR2 folder and the Legacy→Enhanced online migration process. The payload formats are undocumented by Rockstar; the GTA V Enhanced save path is unconfirmed.

## 7. Verified editing capabilities
**None.** No game registers a format with the engine, so it cannot write any real save. Every game remains "Not supported yet" for editing.

## 8–9. Vehicle / garage and clothing / wardrobe findings
Both live in encrypted payload data; no official documentation; **Research required**. No catalogue, IDs, renders or item lists were added. Preset formats (`modforge-outfit`, `modforge-vehicle`) are specified in the research doc but not implemented.

## 10. Bugs fixed
Recently-accessed used file dates; selector duplicated per page (Explorer/Compare had their own pickers); table/stat overflow at ≤1100 px.

## 11. Database changes
Migration 0007 `save_access(id, save_id, opened_at)` + indexes; history capped at 2,000 rows. New settings: `ss_last_game`, `ss_last_save`, `ss_bg_refresh`.

## 12. Test results
`cargo test --workspace --exclude modforge`: **153 passed, 0 failed** (includes DB migration and recently-opened tests, 7 edit-engine tests). `tsc --noEmit` clean. `vite build` OK. Playwright preview run over all Save Studio pages at 1448 and 1100 px: no page errors.

## 13. Windows build status
`cargo check --target x86_64-pc-windows-gnu -p modforge` clean. **Nothing has run on real Windows.**

## 14. Limitations
Not run natively: remembered selection across a real restart, background scan, the DB-backed recently-opened list in the real app (preview uses mock handlers), the switch dialog (nothing can be staged yet). Not done this pass: Compare/Backups/Import & Export visual redesign beyond overflow fixes; multi-profile duplicate detection beyond the existing exact-duplicate warning; accuracy review of backup/integrity stats beyond existing logic; Character Studio's page layout is unchanged apart from the selector.

## 15. Commits
`d25af84` save-open tracking · edit engine · workspaces + selector · research doc · v0.4.12 (see `git log`).

## 16. Next tasks
1. You: `git pull; git tag v0.4.12; git push origin v0.4.12`, publish the CI draft after `RELEASE_CHECKLIST.md` (tag pushes from here keep failing).
2. You: real-game tests on copies (`PC_TESTING.md`), including the Enhanced save path.
3. Decide the payload-access route (research doc §3) — everything else is blocked on this.
4. Native Windows checks listed above.
