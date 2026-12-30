use super::*;

fn mem() -> Db {
    let db = Db::open_in_memory().unwrap();
    db.upsert_game("fivem", "FiveM").unwrap();
    db
}

#[test]
fn migrations_apply_once() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("t.db");
    let db = Db::open(&p).unwrap();
    assert_eq!(db.schema_version().unwrap(), 10);
    drop(db);
    let db = Db::open(&p).unwrap();
    assert_eq!(db.applied_migrations().unwrap().len(), 10);
    assert_eq!(db.quick_check().unwrap(), "ok");
}

#[test]
fn settings_persist_across_reopen() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("t.db");
    let db = Db::open(&p).unwrap();
    db.set_setting("theme", "black").unwrap();
    db.set_setting("theme", "charcoal").unwrap();
    db.set_setting("density", "compact").unwrap();
    drop(db);
    let db = Db::open(&p).unwrap();
    assert_eq!(db.get_setting("theme").unwrap().as_deref(), Some("charcoal"));
    assert_eq!(db.all_settings().unwrap().len(), 2);
    assert_eq!(db.get_setting("missing").unwrap(), None);
}

#[test]
fn newer_schema_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("t.db");
    drop(Db::open(&p).unwrap());
    let c = rusqlite::Connection::open(&p).unwrap();
    c.execute("INSERT INTO schema_migrations VALUES (99,'future','x')", []).unwrap();
    drop(c);
    assert!(Db::open(&p).is_err());
}

#[test]
fn installations_upsert_and_manual_wins() {
    let db = mem();
    let n = |source| NewInstallation { game_id: "fivem", path: "C:\\FiveM", source, origin: "x", validated: true };
    let a = db.upsert_installation(&n("manual")).unwrap();
    let b = db.upsert_installation(&n("auto")).unwrap();
    assert_eq!(a.id, b.id);
    assert_eq!(b.source, "manual");
    assert_eq!(db.list_installations().unwrap().len(), 1);
    db.set_installation_validated(a.id, false).unwrap();
    let after = db.list_installations().unwrap();
    assert!(!after[0].validated);
    assert_eq!(after[0].last_seen_at, a.last_seen_at);
    db.remove_installation(a.id).unwrap();
    assert!(db.remove_installation(a.id).is_err());
}

#[test]
fn unknown_game_rejected_by_foreign_key() {
    let db = mem();
    let r = db.upsert_installation(&NewInstallation { game_id: "nope", path: "p", source: "auto", origin: "o", validated: false });
    assert!(r.is_err());
}

#[test]
fn profiles_crud_and_validation() {
    let db = mem();
    let p = db.create_profile("  Main  ", Some("fivem")).unwrap();
    assert_eq!(p.name, "Main");
    assert!(db.create_profile("main", None).is_err());
    assert!(db.create_profile("  ", None).is_err());
    assert!(db.create_profile("x", Some("unknown")).is_err());
    db.delete_profile(p.id).unwrap();
    assert!(db.delete_profile(p.id).is_err());
}

#[test]
fn backups_activity_and_stats() {
    let db = mem();
    assert!(db.stats().unwrap().last_backup_at.is_none());
    let rec = BackupRecord {
        id: "abc".into(), label: "l".into(), kind: "backup".into(), dest_path: "d".into(),
        sources: vec!["s".into()], file_count: 2, total_bytes: 10, verified: true,
        created_at: "2026-01-01T00:00:00Z".into(), last_verified_at: None,
    };
    db.insert_backup(&rec).unwrap();
    assert_eq!(db.get_backup("abc").unwrap(), rec);
    db.mark_backup_verified("abc", false).unwrap();
    let s = db.stats().unwrap();
    assert_eq!((s.backups, s.last_backup_verified), (1, Some(false)));
    db.log_activity("info", "test", "one", None).unwrap();
    db.log_activity("error", "test", "two", Some("{}")).unwrap();
    let a = db.recent_activity(1).unwrap();
    assert_eq!(a[0].message, "two");
    db.set_module_config("m", "k", "v").unwrap();
    assert_eq!(db.get_module_config("m", "k").unwrap().as_deref(), Some("v"));
}

#[test]
fn operation_journal_and_interruption() {
    let db = mem();
    db.begin_operation("op1", "mods_folder_prepare", "gta5-legacy", "Prepare", None).unwrap();
    db.begin_operation("op2", "mod_install", "gta5-legacy", "Install", None).unwrap();
    db.finish_operation("op2", "succeeded", 3, "not needed").unwrap();
    assert_eq!(db.mark_interrupted().unwrap(), 1);
    let ops = db.list_operations(10).unwrap();
    assert_eq!(db.get_operation("op1").unwrap().status, "interrupted");
    assert_eq!(db.get_operation("op1").unwrap().recovery, "needs recovery");
    assert_eq!(db.get_operation("op2").unwrap().status, "succeeded");
    assert_eq!(ops.len(), 2);
    assert!(db.begin_operation("op1", "x", "g", "dup", None).is_err());
}

#[test]
fn managed_files_lifecycle() {
    let db = mem();
    let n = |path: &'static str| NewManaged { owner_kind: "mod", owner_id: "m1", operation_id: "op1", game_id: "gta5-legacy", path, rel: "a", size: 3, blake3: "h", replaced_backup_id: None };
    let a = db.add_managed(&n("C:\\g\\mods\\a")).unwrap();
    db.add_managed(&n("C:\\g\\mods\\b")).unwrap();
    assert!(db.managed_index("gta5-legacy").unwrap().is_empty(), "pending files are not yet managed");
    db.set_managed_state(a, "done").unwrap();
    assert_eq!(db.managed_index("gta5-legacy").unwrap().len(), 1);
    assert_eq!(db.managed_for_owner("mod", "m1").unwrap().len(), 2);
    assert_eq!(db.managed_for_operation("op1").unwrap().len(), 2);
    assert!(db.managed_by_path("C:\\g\\mods\\a").unwrap().is_some());
    db.set_managed_state(a, "removed").unwrap();
    assert!(db.managed_by_path("C:\\g\\mods\\a").unwrap().is_none());
}

#[test]
fn mods_crud() {
    let db = mem();
    let m = ModRecord { id: "m1".into(), name: "Pack".into(), version: Some("1.0".into()), game_id: "fivem".into(), library_path: "p".into(), file_count: 1, total_bytes: 2, imported_at: "t".into(), installed: false, install_root: None, installed_at: None };
    db.insert_mod(&m).unwrap();
    db.set_mod_installed("m1", true, Some("root")).unwrap();
    let got = db.get_mod("m1").unwrap();
    assert!(got.installed && got.install_root.as_deref() == Some("root") && got.installed_at.is_some());
    db.set_mod_installed("m1", false, None).unwrap();
    assert!(!db.get_mod("m1").unwrap().installed);
    db.delete_mod("m1").unwrap();
    assert!(db.get_mod("m1").is_err());
}

fn sample_save(id: &str, path: &str, platform: &str) -> crate::SaveRecord {
    crate::SaveRecord {
        id: id.into(), platform: platform.into(), game_id: "gta5-legacy".into(), adapter_id: "gta5-legacy-pc".into(),
        name: "SGTA50000".into(), path: path.into(), origin: "scan".into(), imported_from: None, size: 100,
        blake3: "aa".into(), modified: Some(5), identified: "matches".into(), note: String::new(), missing: false,
        first_seen_at: String::new(), last_seen_at: String::new(),
    }
}

#[test]
fn saves_upsert_dedupes_by_path_ignoring_case() {
    let db = Db::open_in_memory().unwrap();
    let (a, new_a) = db.upsert_save(&sample_save("s1", r"C:\Saves\SGTA50000", "pc")).unwrap();
    assert!(new_a);
    let mut again = sample_save("s2", r"c:\saves\sgta50000", "pc");
    again.size = 200;
    let (b, new_b) = db.upsert_save(&again).unwrap();
    assert!(!new_b);
    assert_eq!(b.id, a.id);
    assert_eq!(b.size, 200);
    assert_eq!(db.list_saves().unwrap().len(), 1);
}

#[test]
fn save_stats_count_real_rows_only() {
    let db = Db::open_in_memory().unwrap();
    assert_eq!(db.save_stats().unwrap(), crate::SaveStats::default());
    db.upsert_save(&sample_save("s1", "/a", "pc")).unwrap();
    db.upsert_save(&sample_save("s2", "/b", "ps5")).unwrap();
    db.link_save_backup("s1", "b1").unwrap();
    db.link_save_backup("s1", "b2").unwrap();
    db.add_save_event(Some("s1"), "import", "x").unwrap();
    db.set_save_missing("s2", true).unwrap();
    let s = db.save_stats().unwrap();
    assert_eq!((s.total, s.pc, s.missing, s.with_backup, s.backups, s.imports, s.exports), (1, 1, 0, 1, 2, 1, 0));
    assert!(s.latest_backup_at.is_some());
    assert_eq!(db.backup_ids_for_save("s1").unwrap().len(), 2);
    db.delete_save("s1").unwrap();
    assert_eq!(db.backup_ids_for_save("s1").unwrap().len(), 0);
    assert!(db.get_save("s1").is_err());
}

#[test]
fn rows_from_removed_console_features_stay_in_the_database_but_are_not_used() {
    let db = Db::open_in_memory().unwrap();
    {
        let c = db.conn().unwrap();
        c.execute("INSERT INTO consoles(id,label,model,note,created_at) VALUES ('c1','Living room','PS5','','2026-12-01T00:00:00Z')", []).unwrap();
        c.execute("INSERT INTO saves(id,platform,game_id,adapter_id,name,path,origin,size,blake3,identified,note,missing,first_seen_at,last_seen_at) VALUES ('old','ps5','gta6-ps5','gta6-ps5','SARC0003','/imports/old/SARC0003','import',10,'aa','unverified','',0,'','')", []).unwrap();
        c.execute("INSERT INTO save_consoles(save_id,console_id) VALUES ('old','c1')", []).unwrap();
    }
    db.upsert_save(&sample_save("s1", "/a", "pc")).unwrap();
    assert_eq!(db.list_saves().unwrap().len(), 1, "only PC saves are listed");
    assert_eq!(db.save_stats().unwrap().total, 1);
    let c = db.conn().unwrap();
    let n = |sql: &str| -> i64 { c.query_row(sql, [], |r| r.get(0)).unwrap() };
    assert_eq!((n("SELECT COUNT(*) FROM consoles"), n("SELECT COUNT(*) FROM saves WHERE platform='ps5'"), n("SELECT COUNT(*) FROM save_consoles")), (1, 1, 1), "nothing was deleted");
}

#[test]
fn recently_opened_tracks_opens_not_file_dates() {
    let db = Db::open_in_memory().unwrap();
    let mut a = sample_save("s1", "/a", "pc");
    a.modified = Some(9_000_000); // newest file
    let mut b = sample_save("s2", "/b", "pc");
    b.modified = Some(1);
    db.upsert_save(&a).unwrap();
    db.upsert_save(&b).unwrap();
    db.upsert_save(&sample_save("s3", "/c", "ps5")).unwrap();
    assert!(db.recently_opened(10).unwrap().is_empty(), "nothing opened yet");
    db.touch_save("s2").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    db.touch_save("s1").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    db.touch_save("s2").unwrap();
    let r = db.recently_opened(10).unwrap();
    assert_eq!(r.iter().map(|o| o.save.id.as_str()).collect::<Vec<_>>(), ["s2", "s1"]);
    assert!(db.touch_save("nope").is_err());
}

#[test]
fn upgrading_an_existing_database_keeps_settings_and_takes_a_snapshot_first() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("modforge.db");
    // A database exactly as ModForge 0.4.29 left it (schema 9), with a user's own settings.
    {
        let c = rusqlite::Connection::open(&p).unwrap();
        c.execute_batch("CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, name TEXT NOT NULL, applied_at TEXT NOT NULL);").unwrap();
        for m in crate::migrations::MIGRATIONS.iter().filter(|m| m.version <= 9) {
            c.execute_batch(m.sql).unwrap();
            c.execute("INSERT INTO schema_migrations VALUES (?1,?2,'t')", rusqlite::params![m.version, m.name]).unwrap();
        }
        c.execute("INSERT INTO settings(key,value,updated_at) VALUES ('theme','gold','t')", []).unwrap();
    }
    let db = Db::open(&p).unwrap();
    assert_eq!(db.schema_version().unwrap(), 10);
    assert_eq!(db.get_setting("theme").unwrap().as_deref(), Some("gold"));
    let snaps: Vec<_> = std::fs::read_dir(d.path().join("db-snapshots")).unwrap().flatten().collect();
    assert_eq!(snaps.len(), 1);
    let old = rusqlite::Connection::open(snaps[0].path()).unwrap();
    assert_eq!(old.query_row("SELECT MAX(version) FROM schema_migrations", [], |r| r.get::<_, i64>(0)).unwrap(), 9);
    assert_eq!(old.query_row("SELECT value FROM settings WHERE key='theme'", [], |r| r.get::<_, String>(0)).unwrap(), "gold");
    // Opening again upgrades nothing, so no further snapshot is made. A brand new database gets none either.
    drop(db);
    drop(Db::open(&p).unwrap());
    assert_eq!(std::fs::read_dir(d.path().join("db-snapshots")).unwrap().count(), 1);
    drop(Db::open(&d.path().join("new").join("modforge.db")).unwrap());
    assert!(!d.path().join("new").join("db-snapshots").exists());
}

#[test]
fn update_history_and_snapshot_limit() {
    let d = tempfile::tempdir().unwrap();
    let db = Db::open(&d.path().join("modforge.db")).unwrap();
    let id = db.update_begin("2.0.0-alpha.1", "2.0.0-alpha.2", "development").unwrap();
    assert_eq!(db.updates_open().unwrap().len(), 1);
    db.update_state(id, "installing", "").unwrap();
    assert!(db.updates_open().unwrap()[0].finished_at.is_none());
    db.update_state(id, "installed", "").unwrap();
    assert!(db.updates_open().unwrap().is_empty());
    assert!(db.updates_history(5).unwrap()[0].finished_at.is_some());
    assert!(db.update_begin("a", "b", "nightly").is_err());
    for _ in 0..8 { db.snapshot("before-update").unwrap(); }
    assert_eq!(std::fs::read_dir(d.path().join("db-snapshots")).unwrap().count(), 5);
}
