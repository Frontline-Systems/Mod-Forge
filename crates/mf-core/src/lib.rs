//! Shared types and helpers used by every ModForge crate: errors, paths,
//! settings definitions, path-safety checks, time and id helpers.

pub mod elevate;
pub mod error;
pub mod ids;
pub mod paths;
pub mod safety;
pub mod settings;
pub mod time;

pub use error::{Error, IoContext, Result};

pub const APP_NAME: &str = "ModForge";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
