//! History of ModForge's own updates (migration 0010) and database snapshots.
use crate::{dberr, Db};
use mf_core::{time, IoContext, Result};
use rusqlite::{params, Connection};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdate {
    pub id: i64,
    pub from_version: String,
    pub to_version: String,
    pub channel: String,
    pub state: String,
    pub detail: String,
    pub started_at: String,
    pub finished_at: Option<String>,
}

/// How many database snapshots are kept.
const KEEP: usize = 5;

/// Write a consistent copy of the open database into `<folder of the database>/db-snapshots`. Works while it is in use.
pub(crate) fn snapshot(conn: &Connection, db_path: &Path, tag: &str) -> Result<PathBuf> {
    let dir = db_path.parent().unwrap_or(Path::new(".")).join("db-snapshots");
    std::fs::create_dir_all(&dir).ctx(|| "Could not create the database snapshot folder".into())?;
    let stamp: String = time::now_iso().chars().filter(|c| c.is_ascii_digit()).collect();
    let safe: String = tag.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect();
    let mut to = dir.join(format!("modforge-{stamp}-{safe}.db"));
    let mut n = 1;
    while to.exists() { to = dir.join(format!("modforge-{stamp}-{safe}-{n}.db")); n += 1; }
    conn.execute("VACUUM INTO ?1", [to.to_string_lossy()]).map_err(dberr)?;
    prune(&dir);
    Ok(to)
}

/// Only files this module named are ever removed.
fn prune(dir: &Path) {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("modforge-") && n.ends_with(".db"))).collect();
    v.sort();
    while v.len() > KEEP { let _ = std::fs::remove_file(v.remove(0)); }
}

impl Db {
    /// Snapshot the database, for example just before an application update. `None` for an in-memory database.
    pub fn snapshot(&self, tag: &str) -> Result<Option<PathBuf>> {
        let Some(p) = self.path() else { return Ok(None) };
        let c = self.conn()?;
        snapshot(&c, p, tag).map(Some)
    }

    pub fn update_begin(&self, from: &str, to: &str, channel: &str) -> Result<i64> {
        let c = self.conn()?;
        c.execute("INSERT INTO app_updates(from_version,to_version,channel,state,started_at) VALUES (?1,?2,?3,'downloading',?4)", params![from, to, channel, time::now_iso()]).map_err(dberr)?;
        Ok(c.last_insert_rowid())
    }

    pub fn update_state(&self, id: i64, state: &str, detail: &str) -> Result<()> {
        let done = matches!(state, "installed" | "failed").then(time::now_iso);
        self.conn()?.execute("UPDATE app_updates SET state=?2, detail=?3, finished_at=?4 WHERE id=?1", params![id, state, detail, done]).map_err(dberr)?;
        Ok(())
    }

    /// Updates that were still in progress when ModForge last stopped.
    pub fn updates_open(&self) -> Result<Vec<AppUpdate>> { self.updates("WHERE state IN ('downloading','installing') ORDER BY id", 50) }
    pub fn updates_history(&self, limit: u32) -> Result<Vec<AppUpdate>> { self.updates("ORDER BY id DESC", limit) }

    fn updates(&self, tail: &str, limit: u32) -> Result<Vec<AppUpdate>> {
        let c = self.conn()?;
        let mut st = c.prepare(&format!("SELECT id,from_version,to_version,channel,state,detail,started_at,finished_at FROM app_updates {tail} LIMIT ?1")).map_err(dberr)?;
        let rows = st.query_map([limit], |r| Ok(AppUpdate { id: r.get(0)?, from_version: r.get(1)?, to_version: r.get(2)?, channel: r.get(3)?, state: r.get(4)?, detail: r.get(5)?, started_at: r.get(6)?, finished_at: r.get(7)? })).map_err(dberr)?;
        rows.collect::<std::result::Result<_, _>>().map_err(dberr)
    }
}
