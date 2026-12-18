//! Game File Studio core: read-only exploring, archive header inspection, the
//! GTA V Mods Folder Manager, mod tracking and the operation journal.
//!
//! Safety rules enforced here (and tested):
//! * Browsing never writes.
//! * Nothing is written into a game folder without a preview, an operation
//!   record and (where files are replaced) a verified safety backup.
//! * Only files recorded in `managed_files` are ever removed, and only if they
//!   still match the checksum ModForge recorded.

pub mod archive;
pub mod capabilities;
pub mod compare;
pub mod explorer;
pub mod journal;
pub mod mods;
pub mod modsfolder;
pub mod rpf;
pub mod space;
pub mod workspace;

pub use mf_backup::Progress;

#[cfg(test)]
mod tests;
