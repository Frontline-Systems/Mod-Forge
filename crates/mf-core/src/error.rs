use serde::{Serialize, Serializer};
use std::fmt;

/// One error type for all shared services. It serialises to its display string
/// so it can be returned straight from a Tauri command.
#[derive(Debug)]
pub enum Error {
    Io { context: String, source: std::io::Error },
    Db(String),
    /// The request itself is malformed (bad value, missing field).
    Invalid(String),
    /// The request is well formed but refused for safety reasons.
    Blocked(String),
    NotFound(String),
    /// A copy or backup did not match its recorded checksum.
    Verification(String),
    Other(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn kind(&self) -> &'static str {
        match self {
            Error::Io { .. } => "io",
            Error::Db(_) => "database",
            Error::Invalid(_) => "invalid",
            Error::Blocked(_) => "blocked",
            Error::NotFound(_) => "not_found",
            Error::Verification(_) => "verification",
            Error::Other(_) => "other",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io { context, source } => write!(f, "{context}: {source}"),
            Error::Db(m) => write!(f, "Database error: {m}"),
            Error::Invalid(m) | Error::Blocked(m) | Error::NotFound(m) | Error::Other(m) => {
                write!(f, "{m}")
            }
            Error::Verification(m) => write!(f, "Verification failed: {m}"),
        }
    }
}

impl std::error::Error for Error {}

impl Serialize for Error {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

/// Attach a human-readable context to an `io::Result`.
pub trait IoContext<T> {
    fn ctx(self, what: impl FnOnce() -> String) -> Result<T>;
}

impl<T> IoContext<T> for std::io::Result<T> {
    fn ctx(self, what: impl FnOnce() -> String) -> Result<T> {
        self.map_err(|source| Error::Io { context: what(), source })
    }
}
