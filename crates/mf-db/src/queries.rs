use crate::{dberr, models::*, Db};
use mf_core::{time, Error, Result};
use rusqlite::{params, OptionalExtension, Row};

fn installation(r: &Row) -> rusqlite::Result<Installation> {
    Ok(Installation {
        id: r.get(0)?,
        game_id: r.get(1)?,
        path: r.get(2)?,
        source: r.get(3)?,
        origin: r.get(4)?,
        validated: r.get::<_, i64>(5)? != 0,
        detected_at: r.get(6)?,
        last_seen_at: r.get(7)?,
    })
}
const INST_COLS: &str = "id, game_id, path, source, origin, validated, detected_at, last_seen_at";

fn backup(r: &Row) -> rusqlite::Result<BackupRecord> {
    let sources: String = r.get(4)?;
    Ok(BackupRecord {
        id: r.get(0)?,
        label: r.get(1)?,
        kind: r.get(2)?,
        dest_path: r.get(3)?,
        sources: serde_json::from_str(&sources).unwrap_or_default(),
        file_count: r.get(5)?,
        total_bytes: r.get(6)?,
        verified: r.get::<_, i64>(7)? != 0,
        created_at: r.get(8)?,
        last_verified_at: r.get(9)?,
    })
}
const BACKUP_COLS: &str =
    "id, label, kind, dest_path, sources_json, file_count, total_bytes, verified, created_at, last_verified_at";

impl Db {
    // ----- settings -----
    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        let c = self.conn()?;
        c.query_row("SELECT value FROM settings WHERE key=?1", [key], |r| r.get(0)).optional().map_err(dberr)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        let c = self.conn()?;
        c.execute(
            "INSERT INTO settings(key,value,updated_at) VALUES (?1,?2,?3)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
            params![key, value, time::now_iso()],
        )
        .map_err(dberr)?;
        Ok(())
    }

    pub fn all_settings(&self) -> Result<Vec<(String, String)>> {
        let c = self.conn()?;
        let mut st = c.prepare("SELECT key, value FROM settings ORDER BY key").map_err(dberr)?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(dberr)?;
        rows.collect::<rusqlite::Result<_>>().map_err(dberr)
    }

    // ----- games & installations -----
    pub fn upsert_game(&self, id: &str, name: &str) -> Result<()> {
        let c = self.conn()?;
        c.execute(
            "INSERT INTO games(id,name) VALUES (?1,?2) ON CONFLICT(id) DO UPDATE SET name=excluded.name",
            params![id, name],
        )
        .map_err(dberr)?;
        Ok(())
    }

    /// Insert a new installation or refresh an existing (game, path) row.
    /// A manual record is never downgraded to auto.
    pub fn upsert_installation(&self, n: &NewInstallation) -> Result<Installation> {
        let now = time::now_iso();
        let c = self.conn()?;
        c.execute(
            "INSERT INTO game_installations(game_id,path,source,origin,validated,detected_at,last_seen_at)
             VALUES (?1,?2,?3,?4,?5,?6,?6)
             ON CONFLICT(game_id,path) DO UPDATE SET
               validated=excluded.validated,
               last_seen_at=excluded.last_seen_at,
               source=CASE WHEN game_installations.source='manual' THEN 'manual' ELSE excluded.source END",
            params![n.game_id, n.path, n.source, n.origin, n.validated as i64, now],
        )
        .map_err(dberr)?;
        c.query_row(
            &format!("SELECT {INST_COLS} FROM game_installations WHERE game_id=?1 AND path=?2"),
            params![n.game_id, n.path],
            installation,
        )
        .map_err(dberr)
    }

    pub fn list_installations(&self) -> Result<Vec<Installation>> {
        let c = self.conn()?;
        let mut st = c
            .prepare(&format!("SELECT {INST_COLS} FROM game_installations ORDER BY game_id, path"))
            .map_err(dberr)?;
        let rows = st.query_map([], installation).map_err(dberr)?;
        rows.collect::<rusqlite::Result<_>>().map_err(dberr)
    }

    /// Update the validity flag only (used when a re-check fails); `last_seen_at` is left alone.
    pub fn set_installation_validated(&self, id: i64, validated: bool) -> Result<()> {
        let c = self.conn()?;
        c.execute("UPDATE game_installations SET validated=?2 WHERE id=?1", params![id, validated as i64]).map_err(dberr)?;
        Ok(())
    }

    /// Removes the database record only. Game files are never touched.
    pub fn remove_installation(&self, id: i64) -> Result<Installation> {
        let c = self.conn()?;
        let inst = c
            .query_row(&format!("SELECT {INST_COLS} FROM game_installations WHERE id=?1"), [id], installation)
            .optional()
            .map_err(dberr)?
            .ok_or_else(|| Error::NotFound("That installation is not recorded".into()))?;
        c.execute("DELETE FROM game_installations WHERE id=?1", [id]).map_err(dberr)?;
        Ok(inst)
    }

    // ----- profiles -----
    pub fn create_profile(&self, name: &str, game_id: Option<&str>) -> Result<Profile> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 60 {
            return Err(Error::Invalid("A profile name must be 1 to 60 characters".into()));
        }
        let c = self.conn()?;
        let r = c.execute(
            "INSERT INTO profiles(name,game_id,created_at) VALUES (?1,?2,?3)",
            params![name, game_id, time::now_iso()],
        );
        match r {
            Ok(_) => {}
            Err(rusqlite::Error::SqliteFailure(e, _)) if e.code == rusqlite::ErrorCode::ConstraintViolation => {
                return Err(Error::Invalid("A profile with that name already exists, or the game is unknown".into()))
            }
            Err(e) => return Err(dberr(e)),
        }
        let id = c.last_insert_rowid();
        c.query_row("SELECT id,name,game_id,created_at FROM profiles WHERE id=?1", [id], |r| {
            Ok(Profile { id: r.get(0)?, name: r.get(1)?, game_id: r.get(2)?, created_at: r.get(3)? })
        })
        .map_err(dberr)
    }

    pub fn list_profiles(&self) -> Result<Vec<Profile>> {
        let c = self.conn()?;
        let mut st = c.prepare("SELECT id,name,game_id,created_at FROM profiles ORDER BY name").map_err(dberr)?;
        let rows = st
            .query_map([], |r| Ok(Profile { id: r.get(0)?, name: r.get(1)?, game_id: r.get(2)?, created_at: r.get(3)? }))
            .map_err(dberr)?;
        rows.collect::<rusqlite::Result<_>>().map_err(dberr)
    }

    pub fn delete_profile(&self, id: i64) -> Result<()> {
        let c = self.conn()?;
        let n = c.execute("DELETE FROM profiles WHERE id=?1", [id]).map_err(dberr)?;
        if n == 0 {
            return Err(Error::NotFound("That profile does not exist".into()));
        }
        Ok(())
    }

    // ----- backups & restores -----
    pub fn insert_backup(&self, b: &BackupRecord) -> Result<()> {
        let c = self.conn()?;
        c.execute(
            &format!("INSERT INTO backups({BACKUP_COLS}) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)"),
            params![
                b.id,
                b.label,
                b.kind,
                b.dest_path,
                serde_json::to_string(&b.sources).unwrap_or_else(|_| "[]".into()),
                b.file_count,
                b.total_bytes,
                b.verified as i64,
                b.created_at,
                b.last_verified_at
            ],
        )
        .map_err(dberr)?;
        Ok(())
    }

    pub fn list_backups(&self) -> Result<Vec<BackupRecord>> {
        let c = self.conn()?;
        let mut st =
            c.prepare(&format!("SELECT {BACKUP_COLS} FROM backups ORDER BY created_at DESC, rowid DESC")).map_err(dberr)?;
        let rows = st.query_map([], backup).map_err(dberr)?;
        rows.collect::<rusqlite::Result<_>>().map_err(dberr)
    }

    pub fn get_backup(&self, id: &str) -> Result<BackupRecord> {
        let c = self.conn()?;
        c.query_row(&format!("SELECT {BACKUP_COLS} FROM backups WHERE id=?1"), [id], backup)
            .optional()
            .map_err(dberr)?
            .ok_or_else(|| Error::NotFound("That backup is not recorded".into()))
    }

    pub fn mark_backup_verified(&self, id: &str, ok: bool) -> Result<()> {
        let c = self.conn()?;
        c.execute(
            "UPDATE backups SET verified=?2, last_verified_at=?3 WHERE id=?1",
            params![id, ok as i64, time::now_iso()],
        )
        .map_err(dberr)?;
        Ok(())
    }

    pub fn insert_restore(&self, r: &NewRestore) -> Result<()> {
        let c = self.conn()?;
        c.execute(
            "INSERT INTO restores(backup_id,target_mode,target_root,files_restored,safety_backup_id,created_at)
             VALUES (?1,?2,?3,?4,?5,?6)",
            params![r.backup_id, r.target_mode, r.target_root, r.files_restored, r.safety_backup_id, time::now_iso()],
        )
        .map_err(dberr)?;
        Ok(())
    }

    // ----- activity -----
    pub fn log_activity(&self, level: &str, category: &str, message: &str, meta_json: Option<&str>) -> Result<()> {
        let c = self.conn()?;
        c.execute(
            "INSERT INTO activity_log(ts,level,category,message,meta_json) VALUES (?1,?2,?3,?4,?5)",
            params![time::now_iso(), level, category, message, meta_json],
        )
        .map_err(dberr)?;
        Ok(())
    }

    pub fn recent_activity(&self, limit: u32) -> Result<Vec<Activity>> {
        let c = self.conn()?;
        let mut st = c
            .prepare("SELECT id,ts,level,category,message FROM activity_log ORDER BY id DESC LIMIT ?1")
            .map_err(dberr)?;
        let rows = st
            .query_map([limit], |r| {
                Ok(Activity { id: r.get(0)?, ts: r.get(1)?, level: r.get(2)?, category: r.get(3)?, message: r.get(4)? })
            })
            .map_err(dberr)?;
        rows.collect::<rusqlite::Result<_>>().map_err(dberr)
    }

    // ----- module config -----
    pub fn get_module_config(&self, module: &str, key: &str) -> Result<Option<String>> {
        let c = self.conn()?;
        c.query_row("SELECT value FROM module_config WHERE module_id=?1 AND key=?2", params![module, key], |r| r.get(0))
            .optional()
            .map_err(dberr)
    }

    pub fn set_module_config(&self, module: &str, key: &str, value: &str) -> Result<()> {
        let c = self.conn()?;
        c.execute(
            "INSERT INTO module_config(module_id,key,value) VALUES (?1,?2,?3)
             ON CONFLICT(module_id,key) DO UPDATE SET value=excluded.value",
            params![module, key, value],
        )
        .map_err(dberr)?;
        Ok(())
    }

    // ----- diagnostics -----
    pub fn stats(&self) -> Result<Stats> {
        let c = self.conn()?;
        let one = |sql: &str| c.query_row(sql, [], |r| r.get::<_, i64>(0)).map_err(dberr);
        let last: Option<(String, i64)> = c
            .query_row(
                "SELECT created_at, verified FROM backups WHERE kind='backup' ORDER BY created_at DESC, rowid DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(dberr)?;
        Ok(Stats {
            installations: one("SELECT COUNT(*) FROM game_installations")?,
            games_with_installation: one("SELECT COUNT(DISTINCT game_id) FROM game_installations")?,
            backups: one("SELECT COUNT(*) FROM backups WHERE kind='backup'")?,
            last_backup_at: last.as_ref().map(|l| l.0.clone()),
            last_backup_verified: last.map(|l| l.1 != 0),
            profiles: one("SELECT COUNT(*) FROM profiles")?,
        })
    }

    pub fn schema_version(&self) -> Result<i64> {
        let c = self.conn()?;
        c.query_row("SELECT COALESCE(MAX(version),0) FROM schema_migrations", [], |r| r.get(0)).map_err(dberr)
    }

    pub fn applied_migrations(&self) -> Result<Vec<AppliedMigration>> {
        let c = self.conn()?;
        let mut st = c
            .prepare("SELECT version,name,applied_at FROM schema_migrations ORDER BY version")
            .map_err(dberr)?;
        let rows = st
            .query_map([], |r| Ok(AppliedMigration { version: r.get(0)?, name: r.get(1)?, applied_at: r.get(2)? }))
            .map_err(dberr)?;
        rows.collect::<rusqlite::Result<_>>().map_err(dberr)
    }

    pub fn quick_check(&self) -> Result<String> {
        let c = self.conn()?;
        c.query_row("PRAGMA quick_check", [], |r| r.get(0)).map_err(dberr)
    }

    // ----- installations (single) -----
    pub fn get_installation(&self, id: i64) -> Result<Installation> {
        let c = self.conn()?;
        c.query_row(&format!("SELECT {INST_COLS} FROM game_installations WHERE id=?1"), [id], installation)
            .optional()
            .map_err(dberr)?
            .ok_or_else(|| Error::NotFound("That installation is not recorded".into()))
    }

    // ----- operation journal -----
    pub fn begin_operation(&self, id: &str, kind: &str, game_id: &str, summary: &str, backup_id: Option<&str>) -> Result<()> {
        let c = self.conn()?;
        c.execute(
            "INSERT INTO operations(id,kind,game_id,status,summary,backup_id,started_at) VALUES (?1,?2,?3,'running',?4,?5,?6)",
            params![id, kind, game_id, summary, backup_id, time::now_iso()],
        )
        .map_err(dberr)?;
        Ok(())
    }

    pub fn finish_operation(&self, id: &str, status: &str, files: i64, recovery: &str) -> Result<()> {
        let c = self.conn()?;
        c.execute(
            "UPDATE operations SET status=?2, files_affected=?3, recovery=?4, finished_at=?5 WHERE id=?1",
            params![id, status, files, recovery, time::now_iso()],
        )
        .map_err(dberr)?;
        Ok(())
    }

    pub fn set_operation_backup(&self, id: &str, backup_id: &str) -> Result<()> {
        let c = self.conn()?;
        c.execute("UPDATE operations SET backup_id=?2 WHERE id=?1", params![id, backup_id]).map_err(dberr)?;
        Ok(())
    }

    /// Operations still marked running at startup were cut off. Returns how many.
    pub fn mark_interrupted(&self) -> Result<usize> {
        let c = self.conn()?;
        c.execute(
            "UPDATE operations SET status='interrupted', recovery='needs recovery', finished_at=?1 WHERE status='running'",
            [time::now_iso()],
        )
        .map_err(dberr)
    }

    fn op_row(r: &Row) -> rusqlite::Result<Operation> {
        Ok(Operation {
            id: r.get(0)?, kind: r.get(1)?, game_id: r.get(2)?, status: r.get(3)?, summary: r.get(4)?,
            files_affected: r.get(5)?, backup_id: r.get(6)?, recovery: r.get(7)?, started_at: r.get(8)?, finished_at: r.get(9)?,
        })
    }
    const OP_COLS: &'static str = "id,kind,game_id,status,summary,files_affected,backup_id,recovery,started_at,finished_at";

    pub fn list_operations(&self, limit: u32) -> Result<Vec<Operation>> {
        let c = self.conn()?;
        let mut st = c
            .prepare(&format!("SELECT {} FROM operations ORDER BY started_at DESC, rowid DESC LIMIT ?1", Self::OP_COLS))
            .map_err(dberr)?;
        let rows = st.query_map([limit], Self::op_row).map_err(dberr)?;
        rows.collect::<rusqlite::Result<_>>().map_err(dberr)
    }

    pub fn get_operation(&self, id: &str) -> Result<Operation> {
        let c = self.conn()?;
        c.query_row(&format!("SELECT {} FROM operations WHERE id=?1", Self::OP_COLS), [id], Self::op_row)
            .optional()
            .map_err(dberr)?
            .ok_or_else(|| Error::NotFound("That operation is not recorded".into()))
    }

    // ----- managed files -----
    fn mf_row(r: &Row) -> rusqlite::Result<ManagedFile> {
        Ok(ManagedFile {
            id: r.get(0)?, owner_kind: r.get(1)?, owner_id: r.get(2)?, operation_id: r.get(3)?, game_id: r.get(4)?,
            path: r.get(5)?, rel: r.get(6)?, size: r.get(7)?, blake3: r.get(8)?, state: r.get(9)?,
            replaced_backup_id: r.get(10)?, created_at: r.get(11)?,
        })
    }
    const MF_COLS: &'static str =
        "id,owner_kind,owner_id,operation_id,game_id,path,rel,size,blake3,state,replaced_backup_id,created_at";

    /// Record a file as pending *before* it is written.
    pub fn add_managed(&self, n: &NewManaged) -> Result<i64> {
        let c = self.conn()?;
        c.execute(
            "INSERT INTO managed_files(owner_kind,owner_id,operation_id,game_id,path,rel,size,blake3,state,replaced_backup_id,created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,'pending',?9,?10)",
            params![n.owner_kind, n.owner_id, n.operation_id, n.game_id, n.path, n.rel, n.size, n.blake3, n.replaced_backup_id, time::now_iso()],
        )
        .map_err(dberr)?;
        Ok(c.last_insert_rowid())
    }

    /// Fill in the size and checksum once the staged copy has been hashed (state stays pending).
    pub fn set_managed_hash(&self, id: i64, size: i64, blake3: &str) -> Result<()> {
        let c = self.conn()?;
        c.execute("UPDATE managed_files SET size=?2, blake3=?3 WHERE id=?1", params![id, size, blake3]).map_err(dberr)?;
        Ok(())
    }

    pub fn set_managed_state(&self, id: i64, state: &str) -> Result<()> {
        let c = self.conn()?;
        c.execute("UPDATE managed_files SET state=?2 WHERE id=?1", params![id, state]).map_err(dberr)?;
        Ok(())
    }

    pub fn managed_for_owner(&self, kind: &str, owner: &str) -> Result<Vec<ManagedFile>> {
        let c = self.conn()?;
        let mut st = c
            .prepare(&format!("SELECT {} FROM managed_files WHERE owner_kind=?1 AND owner_id=?2 AND state!='removed' ORDER BY id", Self::MF_COLS))
            .map_err(dberr)?;
        let rows = st.query_map(params![kind, owner], Self::mf_row).map_err(dberr)?;
        rows.collect::<rusqlite::Result<_>>().map_err(dberr)
    }

    pub fn managed_for_operation(&self, op: &str) -> Result<Vec<ManagedFile>> {
        let c = self.conn()?;
        let mut st = c
            .prepare(&format!("SELECT {} FROM managed_files WHERE operation_id=?1 AND state!='removed' ORDER BY id", Self::MF_COLS))
            .map_err(dberr)?;
        let rows = st.query_map([op], Self::mf_row).map_err(dberr)?;
        rows.collect::<rusqlite::Result<_>>().map_err(dberr)
    }

    /// The active (pending or done) record for an exact path, if any.
    pub fn managed_by_path(&self, path: &str) -> Result<Option<ManagedFile>> {
        let c = self.conn()?;
        c.query_row(
            &format!("SELECT {} FROM managed_files WHERE path=?1 COLLATE NOCASE AND state!='removed' ORDER BY id DESC LIMIT 1", Self::MF_COLS),
            [path],
            Self::mf_row,
        )
        .optional()
        .map_err(dberr)
    }

    /// (path, owner_kind, owner_id) for every finished managed file of a game.
    pub fn managed_index(&self, game_id: &str) -> Result<Vec<(String, String, String)>> {
        let c = self.conn()?;
        let mut st = c
            .prepare("SELECT path,owner_kind,owner_id FROM managed_files WHERE game_id=?1 AND state='done'")
            .map_err(dberr)?;
        let rows = st.query_map([game_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(dberr)?;
        rows.collect::<rusqlite::Result<_>>().map_err(dberr)
    }

    // ----- mods -----
    fn mod_row(r: &Row) -> rusqlite::Result<ModRecord> {
        Ok(ModRecord {
            id: r.get(0)?, name: r.get(1)?, version: r.get(2)?, game_id: r.get(3)?, library_path: r.get(4)?,
            file_count: r.get(5)?, total_bytes: r.get(6)?, imported_at: r.get(7)?,
            installed: r.get::<_, i64>(8)? != 0, install_root: r.get(9)?, installed_at: r.get(10)?,
        })
    }
    const MOD_COLS: &'static str =
        "id,name,version,game_id,library_path,file_count,total_bytes,imported_at,installed,install_root,installed_at";

    pub fn insert_mod(&self, m: &ModRecord) -> Result<()> {
        let c = self.conn()?;
        c.execute(
            &format!("INSERT INTO mods({}) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)", Self::MOD_COLS),
            params![m.id, m.name, m.version, m.game_id, m.library_path, m.file_count, m.total_bytes, m.imported_at, m.installed as i64, m.install_root, m.installed_at],
        )
        .map_err(dberr)?;
        Ok(())
    }

    pub fn list_mods(&self) -> Result<Vec<ModRecord>> {
        let c = self.conn()?;
        let mut st = c.prepare(&format!("SELECT {} FROM mods ORDER BY name COLLATE NOCASE", Self::MOD_COLS)).map_err(dberr)?;
        let rows = st.query_map([], Self::mod_row).map_err(dberr)?;
        rows.collect::<rusqlite::Result<_>>().map_err(dberr)
    }

    pub fn get_mod(&self, id: &str) -> Result<ModRecord> {
        let c = self.conn()?;
        c.query_row(&format!("SELECT {} FROM mods WHERE id=?1", Self::MOD_COLS), [id], Self::mod_row)
            .optional()
            .map_err(dberr)?
            .ok_or_else(|| Error::NotFound("That mod is not in your library".into()))
    }

    pub fn set_mod_installed(&self, id: &str, installed: bool, root: Option<&str>) -> Result<()> {
        let c = self.conn()?;
        c.execute(
            "UPDATE mods SET installed=?2, install_root=?3, installed_at=?4 WHERE id=?1",
            params![id, installed as i64, root, if installed { Some(time::now_iso()) } else { None }],
        )
        .map_err(dberr)?;
        Ok(())
    }

    pub fn delete_mod(&self, id: &str) -> Result<()> {
        let c = self.conn()?;
        c.execute("DELETE FROM mods WHERE id=?1", [id]).map_err(dberr)?;
        Ok(())
    }
}
