//! ModForge smart mod installer (Phase 4): package import and validation, compatibility,
//! dependencies, conflicts, transactional installs and updates, and the repair centre.
//! The file-level transaction engine (staging, backups, journal, rollback) is `mf-studio`.
pub mod adapters;
pub mod compat;
pub mod conflicts;
pub mod deps;
pub mod import;
pub mod install;
pub mod update;
pub mod repair;
pub mod lock;
pub mod package;
pub mod profiles;
pub mod suggest;
pub mod switch;
