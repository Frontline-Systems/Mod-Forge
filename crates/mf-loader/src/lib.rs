//! ModForge Loader (experimental) — an independent `dinput8.dll` proxy.
//!
//! GTA V loads `dinput8.dll` from its own folder before the system copy. This library is that file: it hands every
//! DirectInput call to the real system library unchanged, and on the first call loads `modforge_runtime.asi`.
//! It never touches game memory, never patches code, never hides itself, and does nothing about anti-cheat: if BattlEye
//! is present it loads nothing. See docs/LOADER_SCOPE.md.
//!
//! Layout: everything that can be tested on any OS lives in `pe`, `plan`, `safe` and `report`; `win` is the Windows glue.
pub mod pe;
pub mod plan;
pub mod report;
pub mod safe;
#[cfg(windows)]
pub mod win;

pub const LOADER_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RUNTIME_ASI: &str = "modforge_runtime.asi";
