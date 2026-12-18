//! Save Studio persistence (migration 0003).
use crate::{dberr, Db, OpenedSave, SaveEvent, SaveRecord, SaveStats};
use mf_core::{time, Error, Result};
use rusqlite::{params, OptionalExtension, Row};

const COLS: &str = "id,platform,game_id,adapter_id,name,path,origin,imported_from,size,blake3,modified,identified,note,missing,first_seen_at,last_seen_at";

fn row(r: &Row) -> rusqlite::Result<SaveRecord> {
    Ok(SaveRecord {
        id: r.get(0)?, platform: r.get(1)?, game_id: r.get(2)?, adapter_id: r.get(3)?, name: r.get(4)?, path: r.get(5)?,
        origin: r.get(6)?, imported_from: r.get(7)?, size: r.get(8)?, blake3: r.get(9)?, modified: r.get(10)?,
        identified: r.get(11)?, note: r.get(12)?, missing: r.get::<_, i64>(13)? != 0, first_seen_at: r.get(14)?, last_seen_at: r.get(15)?,
    })
}

impl Db {
    /// Record that the user opened a save. Opening never changes the save; this only writes ModForge's own history.
    pub fn touch_save(&self, id: &str) -> Result<()> {
        self.get_save(id)?; // must exist
        let c = self.conn()?;
        c.execute("INSERT INTO save_access(save_id, opened_at) VALUES (?1, ?2)", params![id, time::now_iso()]).map_err(dberr)?;
        // Keep the history bounded.
        c.execute("DELETE FROM save_access WHERE id NOT IN (SELECT id FROM save_access ORDER BY id DESC LIMIT 2000)", []).map_err(dberr)?;
        Ok(())
    }

    /// PC saves the user opened, newest first, one row per save.
    pub fn recently_opened(&self, limit: usize) -> Result<Vec<OpenedSave>> {
        let c = self.conn()?;
        let cols = COLS.split(',').map(|x| format!("s.{x}")).collect::<Vec<_>>().join(",");
        let mut st = c
            .prepare(&format!(
                "SELECT {cols}, MAX(a.opened_at) AS last FROM saves s JOIN save_access a ON a.save_id = s.id
                 WHERE s.platform='pc' AND s.missing=0 GROUP BY s.id ORDER BY last DESC LIMIT ?1"
            ))
            .map_err(dberr)?;
        let rows = st.query_map([limit as i64], |r| Ok(OpenedSave { save: row(r)?, opened_at: r.get(16)? })).map_err(dberr)?;
        rows.collect::<std::result::Result<Vec<_>, _>>().map_err(dberr)
    }

    pub fn save_by_path(&self, path: &str) -> Result<Option<SaveRecord>> {
        let c = self.conn()?;
        c.query_row(&format!("SELECT {COLS} FROM saves WHERE path=?1 COLLATE NOCASE"), [path], row).optional().map_err(dberr)
    }

    /// Insert a save, or refresh the existing row for the same path. Returns (record, was_new).
    pub fn upsert_save(&self, s: &SaveRecord) -> Result<(SaveRecord, bool)> {
        if let Some(old) = self.save_by_path(&s.path)? {
            let c = self.conn()?;
            c.execute(
                "UPDATE saves SET size=?2, blake3=?3, modified=?4, identified=?5, note=?6, missing=0, last_seen_at=?7, adapter_id=?8 WHERE id=?1",
                params![old.id, s.size, s.blake3, s.modified, s.identified, s.note, time::now_iso(), s.adapter_id],
            )
            .map_err(dberr)?;
            drop(c);
            return Ok((self.get_save(&old.id)?, false));
        }
        let c = self.conn()?;
        c.execute(
            &format!("INSERT INTO saves({COLS}) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,0,?14,?14)"),
            params![
                s.id, s.platform, s.game_id, s.adapter_id, s.name, s.path, s.origin, s.imported_from, s.size, s.blake3,
                s.modified, s.identified, s.note, time::now_iso()
            ],
        )
        .map_err(dberr)?;
        drop(c);
        Ok((self.get_save(&s.id)?, true))
    }

    pub fn get_save(&self, id: &str) -> Result<SaveRecord> {
        let c = self.conn()?;
        c.query_row(&format!("SELECT {COLS} FROM saves WHERE id=?1"), [id], row)
            .optional()
            .map_err(dberr)?
            .ok_or_else(|| Error::NotFound("That save is not in Save Studio".into()))
    }

    /// PC saves only. Rows recorded by earlier versions for other platforms stay in the database untouched
    /// (and so do their imported files), but ModForge no longer lists or counts them.
    pub fn list_saves(&self) -> Result<Vec<SaveRecord>> {
        let c = self.conn()?;
        let mut st = c.prepare(&format!("SELECT {COLS} FROM saves WHERE platform='pc' ORDER BY game_id, name COLLATE NOCASE")).map_err(dberr)?;
        let rows = st.query_map([], row).map_err(dberr)?;
        rows.collect::<rusqlite::Result<_>>().map_err(dberr)
    }

    pub fn set_save_missing(&self, id: &str, missing: bool) -> Result<()> {
        let c = self.conn()?;
        c.execute("UPDATE saves SET missing=?2 WHERE id=?1", params![id, missing as i64]).map_err(dberr)?;
        Ok(())
    }

    pub fn delete_save(&self, id: &str) -> Result<()> {
        let c = self.conn()?;
        c.execute("DELETE FROM saves WHERE id=?1", [id]).map_err(dberr)?;
        c.execute("DELETE FROM save_backups WHERE save_id=?1", [id]).map_err(dberr)?;
        c.execute("DELETE FROM save_consoles WHERE save_id=?1", [id]).map_err(dberr)?;
        Ok(())
    }

    pub fn link_save_backup(&self, save_id: &str, backup_id: &str) -> Result<()> {
        let c = self.conn()?;
        c.execute(
            "INSERT OR IGNORE INTO save_backups(save_id,backup_id,created_at) VALUES (?1,?2,?3)",
            params![save_id, backup_id, time::now_iso()],
        )
        .map_err(dberr)?;
        Ok(())
    }

    pub fn backup_ids_for_save(&self, save_id: &str) -> Result<Vec<String>> {
        let c = self.conn()?;
        let mut st = c.prepare("SELECT backup_id FROM save_backups WHERE save_id=?1 ORDER BY created_at DESC").map_err(dberr)?;
        let rows = st.query_map([save_id], |r| r.get(0)).map_err(dberr)?;
        rows.collect::<rusqlite::Result<_>>().map_err(dberr)
    }

    pub fn add_save_event(&self, save_id: Option<&str>, kind: &str, detail: &str) -> Result<()> {
        let c = self.conn()?;
        c.execute(
            "INSERT INTO save_events(save_id,kind,detail,at) VALUES (?1,?2,?3,?4)",
            params![save_id, kind, detail, time::now_iso()],
        )
        .map_err(dberr)?;
        Ok(())
    }

    pub fn recent_save_events(&self, kinds: &[&str], limit: u32) -> Result<Vec<SaveEvent>> {
        let c = self.conn()?;
        let mut st = c
            .prepare("SELECT id,save_id,kind,detail,at FROM save_events ORDER BY id DESC LIMIT 500")
            .map_err(dberr)?;
        let rows = st
            .query_map([], |r| Ok(SaveEvent { id: r.get(0)?, save_id: r.get(1)?, kind: r.get(2)?, detail: r.get(3)?, at: r.get(4)? }))
            .map_err(dberr)?;
        let all: Vec<SaveEvent> = rows.collect::<rusqlite::Result<_>>().map_err(dberr)?;
        Ok(all.into_iter().filter(|e| kinds.is_empty() || kinds.contains(&e.kind.as_str())).take(limit as usize).collect())
    }

    /// Every number comes from rows in the database.
    pub fn save_stats(&self) -> Result<SaveStats> {
        let c = self.conn()?;
        let n = |sql: &str| -> Result<i64> { c.query_row(sql, [], |r| r.get(0)).map_err(dberr) };
        Ok(SaveStats {
            total: n("SELECT COUNT(*) FROM saves WHERE platform='pc'")?,
            pc: n("SELECT COUNT(*) FROM saves WHERE platform='pc'")?,
            missing: n("SELECT COUNT(*) FROM saves WHERE platform='pc' AND missing=1")?,
            with_backup: n("SELECT COUNT(DISTINCT save_id) FROM save_backups")?,
            backups: n("SELECT COUNT(*) FROM save_backups")?,
            latest_backup_at: c.query_row("SELECT MAX(created_at) FROM save_backups", [], |r| r.get(0)).map_err(dberr)?,
            imports: n("SELECT COUNT(*) FROM save_events WHERE kind='import'")?,
            exports: n("SELECT COUNT(*) FROM save_events WHERE kind='export'")?,
        })
    }
}
