use crate::dberr;
use mf_core::{time, Error, Result};
use rusqlite::Connection;

pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    pub sql: &'static str,
}

/// Append new migrations to the end. Never edit one that has shipped.
pub const MIGRATIONS: &[Migration] =
    &[
        Migration { version: 1, name: "initial", sql: include_str!("../migrations/0001_initial.sql") },
        Migration { version: 2, name: "studio", sql: include_str!("../migrations/0002_studio.sql") },
    ];

pub fn run(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
           version INTEGER PRIMARY KEY, name TEXT NOT NULL, applied_at TEXT NOT NULL);",
    )
    .map_err(dberr)?;
    let current: i64 = conn
        .query_row("SELECT COALESCE(MAX(version),0) FROM schema_migrations", [], |r| r.get(0))
        .map_err(dberr)?;
    if let Some(last) = MIGRATIONS.last() {
        if current > last.version {
            return Err(Error::Db(format!(
                "The database was created by a newer version of ModForge (schema {current})."
            )));
        }
    }
    for m in MIGRATIONS.iter().filter(|m| m.version > current) {
        let tx = conn.unchecked_transaction().map_err(dberr)?;
        tx.execute_batch(m.sql)
            .map_err(|e| Error::Db(format!("migration {} ({}) failed: {e}", m.version, m.name)))?;
        tx.execute(
            "INSERT INTO schema_migrations(version,name,applied_at) VALUES (?1,?2,?3)",
            rusqlite::params![m.version, m.name, time::now_iso()],
        )
        .map_err(dberr)?;
        tx.commit().map_err(dberr)?;
    }
    Ok(())
}
