//! Persistence for the Smart Mod Installer (migration 0005).
use crate::{dberr, Db, ModDependency, ModPackage, ModUpdateRecord, RepairLogRecord};
use mf_core::{time, Result};
use rusqlite::{params, OptionalExtension};

fn js(v: &[String]) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "[]".into())
}
fn unjs(s: String) -> Vec<String> {
    serde_json::from_str(&s).unwrap_or_default()
}

impl Db {
    pub fn insert_mod_package(&self, p: &ModPackage, deps: &[ModDependency]) -> Result<()> {
        let c = self.conn()?;
        c.execute(
            "INSERT OR REPLACE INTO mod_packages(mod_id,source_kind,source_path,package_blake3,author,description,instructions,source_url,editions,manifest_declared,warnings,layout_note,created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
            params![p.mod_id, p.source_kind, p.source_path, p.package_blake3, p.author, p.description, p.instructions, p.source_url,
                js(&p.editions), p.manifest_declared as i64, js(&p.warnings), p.layout_note, p.created_at],
        )
        .map_err(dberr)?;
        c.execute("DELETE FROM mod_dependencies WHERE mod_id=?1", [&p.mod_id]).map_err(dberr)?;
        for d in deps {
            c.execute("INSERT INTO mod_dependencies(mod_id,dep_name,min_version,optional,note) VALUES (?1,?2,?3,?4,?5)",
                params![p.mod_id, d.dep_name, d.min_version, d.optional as i64, d.note]).map_err(dberr)?;
        }
        Ok(())
    }

    pub fn get_mod_package(&self, mod_id: &str) -> Result<Option<ModPackage>> {
        let c = self.conn()?;
        c.query_row(
            "SELECT mod_id,source_kind,source_path,package_blake3,author,description,instructions,source_url,editions,manifest_declared,warnings,layout_note,created_at FROM mod_packages WHERE mod_id=?1",
            [mod_id],
            |r| Ok(ModPackage {
                mod_id: r.get(0)?, source_kind: r.get(1)?, source_path: r.get(2)?, package_blake3: r.get(3)?, author: r.get(4)?, description: r.get(5)?,
                instructions: r.get(6)?, source_url: r.get(7)?, editions: unjs(r.get(8)?), manifest_declared: r.get::<_, i64>(9)? != 0,
                warnings: unjs(r.get(10)?), layout_note: r.get(11)?, created_at: r.get(12)?,
            }),
        )
        .optional()
        .map_err(dberr)
    }

    pub fn mod_dependencies(&self, mod_id: &str) -> Result<Vec<ModDependency>> {
        let c = self.conn()?;
        let mut st = c.prepare("SELECT dep_name,min_version,optional,note FROM mod_dependencies WHERE mod_id=?1 ORDER BY id").map_err(dberr)?;
        let v = st.query_map([mod_id], |r| Ok(ModDependency { dep_name: r.get(0)?, min_version: r.get(1)?, optional: r.get::<_, i64>(2)? != 0, note: r.get(3)? })).map_err(dberr)?;
        v.collect::<rusqlite::Result<_>>().map_err(dberr)
    }

    pub fn add_mod_update(&self, u: &ModUpdateRecord) -> Result<()> {
        let c = self.conn()?;
        c.execute(
            "INSERT INTO mod_updates(id,game_id,name,from_mod_id,to_mod_id,from_version,to_version,kind,state,detail,at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
            params![u.id, u.game_id, u.name, u.from_mod_id, u.to_mod_id, u.from_version, u.to_version, u.kind, u.state, u.detail, u.at],
        )
        .map_err(dberr)?;
        Ok(())
    }

    pub fn list_mod_updates(&self, limit: u32) -> Result<Vec<ModUpdateRecord>> {
        let c = self.conn()?;
        let mut st = c.prepare("SELECT id,game_id,name,from_mod_id,to_mod_id,from_version,to_version,kind,state,detail,at FROM mod_updates ORDER BY at DESC, rowid DESC LIMIT ?1").map_err(dberr)?;
        let v = st.query_map([limit], |r| Ok(ModUpdateRecord {
            id: r.get(0)?, game_id: r.get(1)?, name: r.get(2)?, from_mod_id: r.get(3)?, to_mod_id: r.get(4)?, from_version: r.get(5)?, to_version: r.get(6)?,
            kind: r.get(7)?, state: r.get(8)?, detail: r.get(9)?, at: r.get(10)?,
        })).map_err(dberr)?;
        v.collect::<rusqlite::Result<_>>().map_err(dberr)
    }

    pub fn add_repair_log(&self, id: &str, kind: &str, mod_id: Option<&str>, operation_id: Option<&str>, outcome: &str, detail: &str) -> Result<()> {
        let c = self.conn()?;
        c.execute("INSERT INTO repair_log(id,kind,mod_id,operation_id,outcome,detail,at) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![id, kind, mod_id, operation_id, outcome, detail, time::now_iso()]).map_err(dberr)?;
        Ok(())
    }

    pub fn list_repair_log(&self, limit: u32) -> Result<Vec<RepairLogRecord>> {
        let c = self.conn()?;
        let mut st = c.prepare("SELECT id,kind,mod_id,operation_id,outcome,detail,at FROM repair_log ORDER BY at DESC, rowid DESC LIMIT ?1").map_err(dberr)?;
        let v = st.query_map([limit], |r| Ok(RepairLogRecord { id: r.get(0)?, kind: r.get(1)?, mod_id: r.get(2)?, operation_id: r.get(3)?, outcome: r.get(4)?, detail: r.get(5)?, at: r.get(6)? })).map_err(dberr)?;
        v.collect::<rusqlite::Result<_>>().map_err(dberr)
    }

    /// Every operation, for history and repair views. Filtered by kind prefix in the caller.
    pub fn operations_by_status(&self, statuses: &[&str], limit: u32) -> Result<Vec<crate::Operation>> {
        Ok(self.list_operations(500)?.into_iter().filter(|o| statuses.contains(&o.status.as_str())).take(limit as usize).collect())
    }
}
