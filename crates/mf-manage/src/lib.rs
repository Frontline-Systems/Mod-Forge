//! Per-game management: discovery and locating, graphics configuration, launch settings,
//! pre-launch checks and launching. Everything destructive reuses the established backup and
//! journal engines; nothing here edits game files other than the one configuration file a
//! graphics adapter declares, and only after a verified backup.
pub mod art;
pub mod launch;
pub mod prelaunch;
pub mod scan;
pub mod settings;
