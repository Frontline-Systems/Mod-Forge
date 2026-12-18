//! Persistence for mod profiles (migration 0008).
use crate::{dberr, Db, ModProfile, ModProfileItem, ProfileTxn};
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

    // ----- transactions (migration 0009) -----
    pub fn insert_profile_txn(&self, x: &ProfileTxn) -> Result<()> {
        self.conn()?.execute(
            "INSERT INTO profile_transactions(id,game_id,profile_id,profile_name,previous_profile_id,previous_mods,target_mods,state,steps,detail,started_at,finished_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
            params![x.id, x.game_id, x.profile_id, x.profile_name, x.previous_profile_id, serde_json::to_string(&x.previous_mods).unwrap_or_default(),
                serde_json::to_string(&x.target_mods).unwrap_or_default(), x.state, x.steps, x.detail, x.started_at, x.finished_at],
        ).map_err(dberr)?;
        Ok(())
    }

    pub fn update_profile_txn(&self, id: &str, state: &str, steps: &str, detail: &str, finished_at: Option<&str>) -> Result<()> {
        self.conn()?.execute("UPDATE profile_transactions SET state=?2, steps=?3, detail=?4, finished_at=?5 WHERE id=?1", params![id, state, steps, detail, finished_at]).map_err(dberr)?;
        Ok(())
    }

    fn txn_row(r: &rusqlite::Row) -> rusqlite::Result<ProfileTxn> {
        let list = |s: String| serde_json::from_str::<Vec<String>>(&s).unwrap_or_default();
        Ok(ProfileTxn { id: r.get(0)?, game_id: r.get(1)?, profile_id: r.get(2)?, profile_name: r.get(3)?, previous_profile_id: r.get(4)?,
            previous_mods: list(r.get(5)?), target_mods: list(r.get(6)?), state: r.get(7)?, steps: r.get(8)?, detail: r.get(9)?, started_at: r.get(10)?, finished_at: r.get(11)? })
    }
    const TXN_COLS: &'static str = "id,game_id,profile_id,profile_name,previous_profile_id,previous_mods,target_mods,state,steps,detail,started_at,finished_at";

    pub fn list_profile_txns(&self, game_id: Option<&str>, only_running: bool, limit: u32) -> Result<Vec<ProfileTxn>> {
        let c = self.conn()?;
        let sql = format!("SELECT {} FROM profile_transactions WHERE (?1 IS NULL OR game_id=?1) AND (?2=0 OR state='running') ORDER BY started_at DESC, rowid DESC LIMIT ?3", Self::TXN_COLS);
        let mut st = c.prepare(&sql).map_err(dberr)?;
        let rows = st.query_map(params![game_id, only_running as i64, limit], Self::txn_row).map_err(dberr)?;
        rows.collect::<rusqlite::Result<_>>().map_err(dberr)
    }

    pub fn set_active_profile(&self, game_id: &str, profile_id: &str, at: &str) -> Result<()> {
        self.conn()?.execute("INSERT INTO active_profiles(game_id,profile_id,set_at) VALUES (?1,?2,?3) ON CONFLICT(game_id) DO UPDATE SET profile_id=?2, set_at=?3", params![game_id, profile_id, at]).map_err(dberr)?;
        Ok(())
    }

    pub fn get_active_profile(&self, game_id: &str) -> Result<Option<String>> {
        use rusqlite::OptionalExtension;
        self.conn()?.query_row("SELECT profile_id FROM active_profiles WHERE game_id=?1", [game_id], |r| r.get(0)).optional().map_err(dberr)
    }
}
