//! Persistence for launch settings, launch history and graphics-settings changes (migration 0006).
use crate::{dberr, Db, Installation, LaunchLogRecord, LaunchSettings, SettingsChange};
use mf_core::{time, Error, Result};
use rusqlite::{params, OptionalExtension};

impl Db {
    pub fn get_launch_settings(&self, installation_id: i64) -> Result<Option<LaunchSettings>> {
        let c = self.conn()?;
        c.query_row("SELECT installation_id,exe,args,block_on_failed,updated_at FROM launch_settings WHERE installation_id=?1", [installation_id], |r| {
            let args: String = r.get(2)?;
            Ok(LaunchSettings { installation_id: r.get(0)?, exe: r.get(1)?, args: serde_json::from_str(&args).unwrap_or_default(), block_on_failed: r.get::<_, i64>(3)? != 0, updated_at: r.get(4)? })
        })
        .optional()
        .map_err(dberr)
    }

    pub fn set_launch_settings(&self, installation_id: i64, exe: &str, args: &[String], block_on_failed: bool) -> Result<()> {
        let c = self.conn()?;
        c.execute(
            "INSERT INTO launch_settings(installation_id,exe,args,block_on_failed,updated_at) VALUES (?1,?2,?3,?4,?5)
             ON CONFLICT(installation_id) DO UPDATE SET exe=excluded.exe,args=excluded.args,block_on_failed=excluded.block_on_failed,updated_at=excluded.updated_at",
            params![installation_id, exe, serde_json::to_string(args).unwrap_or_else(|_| "[]".into()), block_on_failed as i64, time::now_iso()],
        )
        .map_err(dberr)?;
        Ok(())
    }

    pub fn add_launch_log(&self, id: &str, installation_id: i64, game_id: &str, exe: &str, args: &[String], outcome: &str, pid: Option<i64>, detail: &str) -> Result<()> {
        let c = self.conn()?;
        c.execute(
            "INSERT INTO launch_log(id,installation_id,game_id,exe,args,outcome,pid,detail,at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![id, installation_id, game_id, exe, serde_json::to_string(args).unwrap_or_else(|_| "[]".into()), outcome, pid, detail, time::now_iso()],
        )
        .map_err(dberr)?;
        Ok(())
    }

    pub fn list_launch_log(&self, installation_id: i64, limit: u32) -> Result<Vec<LaunchLogRecord>> {
        let c = self.conn()?;
        let mut st = c.prepare("SELECT id,installation_id,game_id,exe,args,outcome,pid,detail,at FROM launch_log WHERE installation_id=?1 ORDER BY at DESC, rowid DESC LIMIT ?2").map_err(dberr)?;
        let rows = st.query_map(params![installation_id, limit], |r| {
            let args: String = r.get(4)?;
            Ok(LaunchLogRecord { id: r.get(0)?, installation_id: r.get(1)?, game_id: r.get(2)?, exe: r.get(3)?, args: serde_json::from_str(&args).unwrap_or_default(), outcome: r.get(5)?, pid: r.get(6)?, detail: r.get(7)?, at: r.get(8)? })
        }).map_err(dberr)?;
        rows.collect::<rusqlite::Result<_>>().map_err(dberr)
    }

    pub fn add_settings_change(&self, c: &SettingsChange) -> Result<()> {
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO settings_changes(id,installation_id,game_id,file_path,backup_id,kind,changes,outcome,detail,restored,at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
            params![c.id, c.installation_id, c.game_id, c.file_path, c.backup_id, c.kind, c.changes, c.outcome, c.detail, c.restored as i64, c.at],
        )
        .map_err(dberr)?;
        Ok(())
    }

    pub fn list_settings_changes(&self, installation_id: i64, limit: u32) -> Result<Vec<SettingsChange>> {
        let c = self.conn()?;
        let mut st = c.prepare("SELECT id,installation_id,game_id,file_path,backup_id,kind,changes,outcome,detail,restored,at FROM settings_changes WHERE installation_id=?1 ORDER BY at DESC, rowid DESC LIMIT ?2").map_err(dberr)?;
        let rows = st.query_map(params![installation_id, limit], |r| {
            Ok(SettingsChange { id: r.get(0)?, installation_id: r.get(1)?, game_id: r.get(2)?, file_path: r.get(3)?, backup_id: r.get(4)?, kind: r.get(5)?, changes: r.get(6)?, outcome: r.get(7)?, detail: r.get(8)?, restored: r.get::<_, i64>(9)? != 0, at: r.get(10)? })
        }).map_err(dberr)?;
        rows.collect::<rusqlite::Result<_>>().map_err(dberr)
    }

    pub fn mark_settings_change_restored(&self, id: &str) -> Result<()> {
        let c = self.conn()?;
        c.execute("UPDATE settings_changes SET restored=1 WHERE id=?1", [id]).map_err(dberr)?;
        Ok(())
    }

    /// Point an installation at a different folder. Fails if another entry already uses it.
    pub fn update_installation_path(&self, id: i64, game_id: &str, path: &str) -> Result<Installation> {
        let now = time::now_iso();
        let c = self.conn()?;
        let clash: Option<i64> = c.query_row("SELECT id FROM game_installations WHERE game_id=?1 AND path=?2 AND id<>?3", params![game_id, path, id], |r| r.get(0)).optional().map_err(dberr)?;
        if clash.is_some() {
            return Err(Error::Blocked("That folder is already in your library for this game.".into()));
        }
        c.execute("UPDATE game_installations SET path=?2, source='manual', validated=1, last_seen_at=?3 WHERE id=?1", params![id, path, now]).map_err(dberr)?;
        drop(c);
        self.get_installation(id)
    }
}
