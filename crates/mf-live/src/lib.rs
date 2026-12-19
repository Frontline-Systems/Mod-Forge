//! ModForge Live (in-game menu): everything that is not drawing or talking to Windows.
//! `model` (menu data + preferences), `nav` (navigation state machine), `input` (binds, edge detection, repeat, open/hold),
//! `view` (layouts A/B/C → a list of draw commands), `svg` (developer/test export of a frame).
//! The same menu data as the Desktop preview: `data/menu.json` is checked against `src/modules/live/model.ts` by `npm run test:ui`.
//! Every game function is disabled: menu items other than the live settings only show a notice.
pub mod health;
pub mod input;
pub mod icons;
pub mod menu;
pub mod model;
pub mod nav;
pub mod raster;
pub mod svg;
pub mod view;
pub mod sync;
