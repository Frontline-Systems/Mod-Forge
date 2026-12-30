//! SQLite persistence for ModForge: migrations plus typed accessors.
//! All access goes through `Db`; nothing else opens the database file.

mod migrations;
mod models;
mod queries;
mod save_queries;
mod installer_queries;
mod game_queries;
mod profile_queries;
mod update_queries;

pub use models::*;
pub use update_queries::AppUpdate;

use mf_core::{Error, IoContext, Result};
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

pub struct Db {
    conn: Mutex<Connection>,
    path: Option<PathBuf>,
}

pub(crate) fn dberr(e: rusqlite::Error) -> Error {
    Error::Db(e.to_string())
}

impl Db {
    pub fn open(path: &Path) -> Result<Db> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).ctx(|| "Could not create the database folder".into())?;
        }
        let conn = Connection::open(path).map_err(dberr)?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;").map_err(dberr)?;
        Self::init(conn, Some(path.to_path_buf()))
    }

    pub fn open_in_memory() -> Result<Db> {
        Self::init(Connection::open_in_memory().map_err(dberr)?, None)
    }

    fn init(conn: Connection, path: Option<PathBuf>) -> Result<Db> {
        conn.execute_batch("PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;").map_err(dberr)?;
        migrations::run(&conn, path.as_deref())?;
        Ok(Db { conn: Mutex::new(conn), path })
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub(crate) fn conn(&self) -> Result<MutexGuard<'_, Connection>> {
        self.conn.lock().map_err(|_| Error::Db("database lock poisoned".into()))
    }
}

#[cfg(test)]
mod tests;
