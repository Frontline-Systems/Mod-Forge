//! Persistence for mod profiles (migration 0008).
use crate::{dberr, Db, ModProfile, ModProfileItem};
use mf_core::{Error, Result};
use rusqlite::params;

impl Db {
    pub fn insert_mod_profile(&self, p: &ModProfile) -> Result<()> {
        let c = self.conn()?;
        c.execute(
            "INSERT INTO mod_profiles(id,game_id,name,note,automatic,created_at,last_applied_at) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![p.id, p.game_id, p.name, p.note, p.automatic as i64, p.created_at, p.last_applied_at],
        )
        .map_err(|e| match e {
            rusqlite::Error::SqliteFailure(f, _) if f.code == rusqlite::ErrorCode::ConstraintViolation => Error::Invalid(format!("A profile named \"{}\" already exists for this game", p.name)),
            e => dberr(e),
        })?;
        for it in &p.items {
            c.execute("INSERT INTO mod_profile_items(profile_id,mod_id,mod_name,mod_version,ord) VALUES (?1,?2,?3,?4,?5)",
                params![p.id, it.mod_id, it.mod_name, it.mod_version, it.ord]).map_err(dberr)?;
        }
        Ok(())
    }

    pub fn list_mod_profiles(&self, game_id: &str) -> Result<Vec<ModProfile>> {
        let c = self.conn()?;
        let mut st = c.prepare("SELECT id,game_id,name,note,automatic,created_at,last_applied_at FROM mod_profiles WHERE game_id=?1 ORDER BY automatic, name COLLATE NOCASE").map_err(dberr)?;
        let mut rows: Vec<ModProfile> = st
            .query_map([game_id], |r| Ok(ModProfile {
                id: r.get(0)?, game_id: r.get(1)?, name: r.get(2)?, note: r.get(3)?, automatic: r.get::<_, i64>(4)? != 0,
                created_at: r.get(5)?, last_applied_at: r.get(6)?, items: vec![],
            }))
            .map_err(dberr)?
            .collect::<std::result::Result<_, _>>()
            .map_err(dberr)?;
        for p in rows.iter_mut() {
            let mut s = c.prepare("SELECT mod_id,mod_name,mod_version,ord FROM mod_profile_items WHERE profile_id=?1 ORDER BY ord").map_err(dberr)?;
            p.items = s
                .query_map([&p.id], |r| Ok(ModProfileItem { mod_id: r.get(0)?, mod_name: r.get(1)?, mod_version: r.get(2)?, ord: r.get(3)? }))
                .map_err(dberr)?
                .collect::<std::result::Result<_, _>>()
                .map_err(dberr)?;
        }
        Ok(rows)
    }

    pub fn get_mod_profile(&self, id: &str) -> Result<ModProfile> {
        let all: Vec<String> = {
            let c = self.conn()?;
            let g: Option<String> = c.query_row("SELECT game_id FROM mod_profiles WHERE id=?1", [id], |r| r.get(0)).ok();
            g.into_iter().collect()
        };
        let game = all.into_iter().next().ok_or_else(|| Error::NotFound("That profile no longer exists".into()))?;
        self.list_mod_profiles(&game)?.into_iter().find(|p| p.id == id).ok_or_else(|| Error::NotFound("That profile no longer exists".into()))
    }

    pub fn delete_mod_profile(&self, id: &str) -> Result<()> {
        let c = self.conn()?;
        c.execute("DELETE FROM mod_profile_items WHERE profile_id=?1", [id]).map_err(dberr)?;
        c.execute("DELETE FROM mod_profiles WHERE id=?1", [id]).map_err(dberr)?;
        Ok(())
    }

    pub fn rename_mod_profile(&self, id: &str, name: &str, note: &str) -> Result<()> {
        let c = self.conn()?;
        let n = c.execute("UPDATE mod_profiles SET name=?2, note=?3 WHERE id=?1", params![id, name, note]).map_err(|e| match e {
            rusqlite::Error::SqliteFailure(f, _) if f.code == rusqlite::ErrorCode::ConstraintViolation => Error::Invalid("A profile with that name already exists for this game".into()),
            e => dberr(e),
        })?;
        if n == 0 { return Err(Error::NotFound("That profile no longer exists".into())); }
        Ok(())
    }

    pub fn replace_mod_profile_items(&self, id: &str, items: &[ModProfileItem]) -> Result<()> {
        let c = self.conn()?;
        c.execute("DELETE FROM mod_profile_items WHERE profile_id=?1", [id]).map_err(dberr)?;
        for it in items {
            c.execute("INSERT INTO mod_profile_items(profile_id,mod_id,mod_name,mod_version,ord) VALUES (?1,?2,?3,?4,?5)",
                params![id, it.mod_id, it.mod_name, it.mod_version, it.ord]).map_err(dberr)?;
        }
        Ok(())
    }

    pub fn mark_mod_profile_applied(&self, id: &str, at: &str) -> Result<()> {
        self.conn()?.execute("UPDATE mod_profiles SET last_applied_at=?2 WHERE id=?1", params![id, at]).map_err(dberr)?;
        Ok(())
    }

    pub fn conn_mark_automatic(&self, id: &str) -> Result<()> {
        self.conn()?.execute("UPDATE mod_profiles SET automatic=1 WHERE id=?1", [id]).map_err(dberr)?;
        Ok(())
    }
}
