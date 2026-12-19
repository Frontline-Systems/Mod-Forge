//! ModForge Core Runtime — host-side foundation (Phase 4.1).
//!
//! STATUS: foundation only. The only game backend is [`backend::MockBackend`] (synthetic).
//! There is NO in-game component yet, so nothing here reads or changes a real game.
//! The game is reached only through [`backend::GameBackend`], so a first-party in-game
//! component can replace any temporary dependency without touching the rest.
pub mod backend;
pub mod bundle;
pub mod installer;
pub mod loaded;
pub mod loader_switch;
pub mod compat;
pub mod events;
pub mod plugin;
pub mod protocol;
pub mod session;
