//! Save Studio persistence (migration 0003).
use crate::{dberr, ConsoleRecord, Db, SaveEvent, SaveRecord, SaveStats};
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

    pub fn list_saves(&self) -> Result<Vec<SaveRecord>> {
        let c = self.conn()?;
        let mut st = c.prepare(&format!("SELECT {COLS} FROM saves ORDER BY game_id, name COLLATE NOCASE")).map_err(dberr)?;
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

    // ----- consoles: local labels only -----

    pub fn list_consoles(&self) -> Result<Vec<ConsoleRecord>> {
        let c = self.conn()?;
        let mut st = c.prepare("SELECT id,label,model,note,created_at FROM consoles ORDER BY created_at, label").map_err(dberr)?;
        let v = st.query_map([], |r| Ok(ConsoleRecord { id: r.get(0)?, label: r.get(1)?, model: r.get(2)?, note: r.get(3)?, created_at: r.get(4)? })).map_err(dberr)?;
        v.collect::<rusqlite::Result<_>>().map_err(dberr)
    }

    pub fn add_console(&self, label: &str, model: &str, note: &str) -> Result<ConsoleRecord> {
        let rec = ConsoleRecord { id: mf_core::ids::new_id(), label: label.into(), model: model.into(), note: note.into(), created_at: time::now_iso() };
        let c = self.conn()?;
        c.execute("INSERT INTO consoles(id,label,model,note,created_at) VALUES (?1,?2,?3,?4,?5)", params![rec.id, rec.label, rec.model, rec.note, rec.created_at]).map_err(dberr)?;
        Ok(rec)
    }

    pub fn update_console(&self, id: &str, label: &str, model: &str, note: &str) -> Result<()> {
        let c = self.conn()?;
        let n = c.execute("UPDATE consoles SET label=?2, model=?3, note=?4 WHERE id=?1", params![id, label, model, note]).map_err(dberr)?;
        if n == 0 { return Err(Error::NotFound("That console is not in your list".into())); }
        Ok(())
    }

    /// Removes the label and its links. Saves themselves are untouched.
    pub fn delete_console(&self, id: &str) -> Result<()> {
        let c = self.conn()?;
        c.execute("DELETE FROM save_consoles WHERE console_id=?1", [id]).map_err(dberr)?;
        c.execute("DELETE FROM consoles WHERE id=?1", [id]).map_err(dberr)?;
        Ok(())
    }

    pub fn set_save_console(&self, save_id: &str, console_id: Option<&str>) -> Result<()> {
        let c = self.conn()?;
        match console_id {
            None => { c.execute("DELETE FROM save_consoles WHERE save_id=?1", [save_id]).map_err(dberr)?; }
            Some(cid) => {
                let ok: i64 = c.query_row("SELECT COUNT(*) FROM consoles WHERE id=?1", [cid], |r| r.get(0)).map_err(dberr)?;
                let have: i64 = c.query_row("SELECT COUNT(*) FROM saves WHERE id=?1", [save_id], |r| r.get(0)).map_err(dberr)?;
                if ok == 0 || have == 0 { return Err(Error::NotFound("Unknown console or save".into())); }
                c.execute("INSERT INTO save_consoles(save_id,console_id) VALUES (?1,?2) ON CONFLICT(save_id) DO UPDATE SET console_id=excluded.console_id", params![save_id, cid]).map_err(dberr)?;
            }
        }
        Ok(())
    }

    pub fn save_console_links(&self) -> Result<Vec<(String, String)>> {
        let c = self.conn()?;
        let mut st = c.prepare("SELECT save_id, console_id FROM save_consoles").map_err(dberr)?;
        let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(dberr)?;
        v.collect::<rusqlite::Result<_>>().map_err(dberr)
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
            total: n("SELECT COUNT(*) FROM saves")?,
            pc: n("SELECT COUNT(*) FROM saves WHERE platform='pc'")?,
            ps5: n("SELECT COUNT(*) FROM saves WHERE platform='ps5'")?,
            missing: n("SELECT COUNT(*) FROM saves WHERE missing=1")?,
            with_backup: n("SELECT COUNT(DISTINCT save_id) FROM save_backups")?,
            backups: n("SELECT COUNT(*) FROM save_backups")?,
            latest_backup_at: c.query_row("SELECT MAX(created_at) FROM save_backups", [], |r| r.get(0)).map_err(dberr)?,
            imports: n("SELECT COUNT(*) FROM save_events WHERE kind='import'")?,
            exports: n("SELECT COUNT(*) FROM save_events WHERE kind='export'")?,
        })
    }
}
