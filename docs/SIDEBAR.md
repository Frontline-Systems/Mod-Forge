# Sidebar navigation (0.4.22)

A navigation and appearance change only. No routes, module backends, runtime behaviour, FiveM Centre or Save Studio code were touched.

## Layouts
- **A, Grouped (default for new installs):** Library, Modding, In-Game, Coming Soon, with Settings, Logs & Diagnostics and About at the bottom.
- **B, Expandable:** Library stays ungrouped; Modding, In-Game and Coming Soon are collapsible. Collapsed groups are remembered (`sidebar_groups`) and the group holding the active page is opened automatically. Hidden groups are `inert`, so keyboard focus skips them.
- **C, Compact:** no headings, thin dividers, tighter spacing.

Order and names live in one model (`src/app/nav.ts`); the three layouts only draw it differently, so a new module is added in one place.

## Settings → Appearance → Sidebar
Layout, width (200 to 320 px), spacing (tight/normal/roomy), collapsed icon-only mode, icons, section headings, Coming Soon visibility, animations, and "Restore sidebar defaults". All are validated persisted settings (`sidebar_*`), applied immediately through CSS variables/data attributes, and remembered between sessions. Notes: headings apply to layout A (B's group headings are its controls; C has none); icons are always shown while collapsed because icon-only mode needs them; Reduce motion also stops sidebar animation.

## Themes
Sidebar CSS uses only theme variables (`--ember`, `--ember-hot`, `--text`, `--line`, `--gk`, ...). A new `--on-ember` variable picks white or near-black text for whichever has better contrast on the theme's accent, so light accents (Gold, Silver, New Year) stay readable. Seasonal and custom themes work without changes.

## Behaviour
- Collapsed mode shows icons with tooltips (`title`, plus `aria-label`).
- Up/Down/Home/End move between links; groups are real buttons with `aria-expanded`.
- Active page: `aria-current="page"` and an accent highlight. Settings, Logs & Diagnostics and About each highlight only for their own page.
- Coming Soon entries are not links, are not focusable, are labelled "Soon" and dimmed, and open nothing.
- The list scrolls by itself; Settings, Logs and About stay pinned at the bottom. On very short windows the footer hides before any link does.
- Logo, "By Frontline Systems", version, "Fully Free" and the collapse control are unchanged in content. The old "icon labels under collapsed icons" option was removed because collapsed mode is now icon-only.
- Settings still swaps the sidebar for its own category list while open.

## Tests
UI logic (33 tests, 9 new): every route present once, order and names, Coming Soon never matches, one active item per page, active-group reveal, group toggling, safe defaults, validation of stored values, hiding Coming Soon. Rust: sidebar settings defaults and limits. Visual checks were done in the browser preview at several window sizes and in Forge Red, Gold, Silver and Blue. Not tested on a real Windows window or with a screen reader.
