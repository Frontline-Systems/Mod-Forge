//! One writer per game install (keyed by its mods folder). Two installs, updates or repairs can never touch the same game's files at once.
use mf_core::{Error, Result};
use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

static LOCKS: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
fn locks() -> &'static Mutex<HashSet<String>> {
    LOCKS.get_or_init(|| Mutex::new(HashSet::new()))
}

pub struct GameLock(String);

pub fn acquire(key: &str) -> Result<GameLock> {
    let mut g = locks().lock().unwrap_or_else(|e| e.into_inner());
    if !g.insert(key.to_string()) {
        return Err(Error::Blocked("Another install, update or repair is already changing this game. Wait for it to finish.".into()));
    }
    Ok(GameLock(key.to_string()))
}

impl Drop for GameLock {
    fn drop(&mut self) {
        locks().lock().unwrap_or_else(|e| e.into_inner()).remove(&self.0);
    }
}
