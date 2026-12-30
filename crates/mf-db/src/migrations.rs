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
        Migration { version: 3, name: "saves", sql: include_str!("../migrations/0003_saves.sql") },
        Migration { version: 4, name: "consoles", sql: include_str!("../migrations/0004_consoles.sql") },
        Migration { version: 5, name: "installer", sql: include_str!("../migrations/0005_installer.sql") },
        Migration { version: 6, name: "game_management", sql: include_str!("../migrations/0006_game_management.sql") },
        Migration { version: 7, name: "save_access", sql: include_str!("../migrations/0007_save_access.sql") },
        Migration { version: 8, name: "mod_profiles", sql: include_str!("../migrations/0008_mod_profiles.sql") },
        Migration { version: 9, name: "profile_transactions", sql: include_str!("../migrations/0009_profile_transactions.sql") },
        Migration { version: 10, name: "app_updates", sql: include_str!("../migrations/0010_app_updates.sql") },
    ];

/// `path` is the database file, or `None` in memory. A database that is about to be upgraded is copied first,
/// so an older ModForge can be reinstalled and given its data back.
pub fn run(conn: &Connection, path: Option<&std::path::Path>) -> Result<()> {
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
    if let (Some(p), true) = (path, current > 0 && MIGRATIONS.last().is_some_and(|l| l.version > current)) {
        crate::update_queries::snapshot(conn, p, &format!("schema{current}"))?;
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
