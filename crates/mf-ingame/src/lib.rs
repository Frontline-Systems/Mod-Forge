//! ModForge Core Runtime — in-game component.
//!
//! Loaded into GTA V by an ASI loader (it exports `InitializeASI`). What it does today, all of it
//! without analysing the game executable and without touching game memory:
//!   * identify the edition from the process image name and fingerprint the executable file on disk;
//!   * look at which modules are loaded (names only) to see whether anti-cheat is present;
//!   * serve the ModForge named pipe (`\\.\pipe\modforge-runtime-v1`, remote clients rejected, token required);
//!   * write a diagnostic log the user can send.
//! It reports `natives_available = false` and `story_verified = false` until a legitimate native provider
//! exists, so the runtime refuses every write. No value can be read or changed through this build.
pub mod detect;
#[cfg(windows)]
mod win;
#[cfg(windows)]
pub mod live;

pub use mf_runtime::protocol::PIPE_NAME;
pub const RUNTIME_VERSION: &str = env!("CARGO_PKG_VERSION");
