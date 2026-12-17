//! ModForge Save Cloud API.
//!
//! What this service is: an independent job-queue API with signed-key client auth, a worker protocol,
//! and a real status endpoint. What it is not: a PS5 save processor. No PS5 operation exists, so the
//! capability is reported as `capability_unavailable` and job creation for it is refused.
//! A future processing capability plugs in as one more worker operation without changing the API.
pub mod config;
pub mod db;
pub mod error;
pub mod routes;
pub mod security;

pub use config::Config;
pub use routes::{router, AppState};
