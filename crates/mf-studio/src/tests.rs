use crate::capabilities::{self, Support};
use crate::explorer;
use crate::journal;
use crate::modsfolder::{self, Action};
use crate::mods::{self, InstallAction, UninstallAction};
use crate::rpf;
use mf_backup::util::hash_file;
use mf_core::Error;
use mf_db::Db;
use std::fs;
use std::path::{Path, PathBuf};

fn noop(_: &crate::Progress) {}
fn write(p: &Path, text: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}
fn read(p: &Path) -> String {
    fs::read_to_string(p).unwrap()
}

/// A simulated GTA V Legacy install.
fn legacy(root: &Path) -> PathBuf {
    let g = root.join("GTAV");
    write(&g.join("GTA5.exe"), "exe");
    write(&g.join("PlayGTAV.exe"), "launcher");
    write(&g.join("update/update.rpf"), "update-archive");
    write(&g.join("update/x64/dlcpacks/patchday1ng/dlc.rpf"), "dlc1");
    write(&g.join("update/x64/dlcpacks/mpheist/dlc.rpf"), "dlc2");
    write(&g.join("x64a.rpf"), "x64a-data");
    write(&g.join("x64b.rpf"), "x64b-data");
    write(&g.join("common.rpf"), "not part of the mods folder");
    write(&g.join("Redistributable/vc.exe"), "redist");
    g
}

fn db() -> Db {
    Db::open_in_memory().unwrap()
}

/// (relative path, content hash) for every file under a folder.
fn snapshot(dir: &Path) -> Vec<(String, String)> {
    let mut v: Vec<_> = walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_type().is_file())
        .map(|e| (e.path().strip_prefix(dir).unwrap().to_string_lossy().into_owned(), hash_file(e.path()).unwrap().0)).collect();
    v.sort();
    v
}

fn prepare(db: &Db, g: &Path) -> modsfolder::ExecResult {
    let plan = modsfolder::plan("gta5-legacy", g).unwrap();
    modsfolder::execute(db, &plan, true, &mut noop).unwrap()
}

// ---------------------------------------------------------------- capabilities

#[test]
fn writes_are_only_enabled_for_legacy() {
    assert_eq!(capabilities::support("gta5-legacy", "mods_folder"), Support::Experimental);
    for g in ["gta5-enhanced", "rdr2", "fivem"] {
        assert!(capabilities::require_write(g, "mods_folder").is_err(), "{g}");
        assert!(capabilities::require_write(g, "mod_install").is_err(), "{g}");
        assert!(capabilities::enabled(g, "browse"));
    }
    assert!(!capabilities::enabled("fivem", "archive_header"));
}

// -------------------------------------------------------------------- explorer

#[test]
fn explorer_lists_sorted_and_tracks_paths() {
    let t = tempfile::tempdir().unwrap();
    let g = legacy(t.path());
    let l = explorer::list_dir(&g, "").unwrap();
    assert_eq!(l.parent, None);
    let names: Vec<_> = l.entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(&names[..2], &["Redistributable", "update"], "folders first: {names:?}");
    let sub = explorer::list_dir(&g, "update/x64").unwrap();
    assert_eq!(sub.parent.as_deref(), Some("update"));
    assert_eq!(sub.entries[0].rel, "update/x64/dlcpacks");
    let rpf = l.entries.iter().find(|e| e.name == "x64a.rpf").unwrap();
    assert_eq!((rpf.kind, rpf.size, rpf.ext.as_str()), ("RPF archive", 9, "rpf"));
}

#[test]
fn explorer_cannot_escape_the_game_folder() {
    let t = tempfile::tempdir().unwrap();
    let g = legacy(t.path());
    write(&t.path().join("secret.txt"), "private");
    for bad in ["..", "../secret.txt", "update/../../secret.txt", "/etc", "C:\\Windows", "update\\..\\x"] {
        assert!(explorer::list_dir(&g, bad).is_err(), "{bad} must be rejected");
        assert!(explorer::file_info(&g, bad).is_err(), "{bad} must be rejected");
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(t.path(), g.join("outside")).unwrap();
        assert!(matches!(explorer::list_dir(&g, "outside"), Err(Error::Blocked(_))));
        assert!(matches!(explorer::file_info(&g, "outside/secret.txt"), Err(Error::Blocked(_))));
        let listed = explorer::list_dir(&g, "").unwrap();
        assert!(listed.entries.iter().find(|e| e.name == "outside").unwrap().is_link);
    }
}

#[test]
fn explorer_search_and_filter() {
    let t = tempfile::tempdir().unwrap();
    let g = legacy(t.path());
    let r = explorer::search(&g, "x64", &[]).unwrap();
    assert!(r.entries.iter().all(|e| e.name.to_lowercase().contains("x64")));
    assert_eq!(r.entries.len(), 2);
    let rpfs = explorer::search(&g, "", &["rpf".into()]).unwrap();
    assert_eq!(rpfs.entries.len(), 6);
    let both = explorer::search(&g, "dlc", &["rpf".into()]).unwrap();
    assert_eq!(both.entries.len(), 2);
    assert!(explorer::search(&g, "  ", &[]).is_err());
    assert!(explorer::search(&g, "nothing-matches-this", &[]).unwrap().entries.is_empty());
}

#[test]
fn explorer_hash_info_and_export() {
    let t = tempfile::tempdir().unwrap();
    let g = legacy(t.path());
    let (h, size) = explorer::file_hash(&g, "x64a.rpf").unwrap();
    assert_eq!(size, 9);
    assert_eq!(h, blake3::hash(b"x64a-data").to_hex().to_string());
    assert!(explorer::file_hash(&g, "update").is_err());

    let out = t.path().join("exports");
    fs::create_dir_all(&out).unwrap();
    let ex = explorer::export_file(&g, "x64a.rpf", &out).unwrap();
    assert_eq!(read(&out.join("x64a.rpf")), "x64a-data");
    assert_eq!(ex.blake3, h);
    // no overwrite, and never into the game folder
    assert!(matches!(explorer::export_file(&g, "x64a.rpf", &out), Err(Error::Blocked(_))));
    assert!(matches!(explorer::export_file(&g, "x64a.rpf", &g.join("update")), Err(Error::Blocked(_))));
    assert_eq!(read(&g.join("x64a.rpf")), "x64a-data");
}

#[test]
fn explorer_tags_managed_files() {
    let t = tempfile::tempdir().unwrap();
    let g = legacy(t.path());
    let mut l = explorer::list_dir(&g, "").unwrap();
    let g = mf_core::safety::canonical(&g).unwrap(); let mut index = std::collections::HashMap::new();
    index.insert(explorer::norm_key(&g.join("x64a.rpf").to_string_lossy()), "Mods folder".to_string());
    index.insert(explorer::norm_key(&g.join("update/x64/dlcpacks/mpheist/dlc.rpf").to_string_lossy()), "Mod: Pack".to_string());
    explorer::tag_managed(&mut l.entries, &index);
    assert_eq!(l.entries.iter().find(|e| e.name == "x64a.rpf").unwrap().managed.as_deref(), Some("Mods folder"));
    assert!(l.entries.iter().find(|e| e.name == "update").unwrap().managed.is_some());
    assert!(l.entries.iter().find(|e| e.name == "x64b.rpf").unwrap().managed.is_none());
}

// ------------------------------------------------------------------------ rpf

fn header(magic: &[u8; 4], entries: u32, names: u32, enc: &[u8; 4], big: bool) -> [u8; 16] {
    let mut h = [0u8; 16];
    h[0..4].copy_from_slice(magic);
    let w = |v: u32| if big { v.to_be_bytes() } else { v.to_le_bytes() };
    h[4..8].copy_from_slice(&w(entries));
    h[8..12].copy_from_slice(&w(names));
    h[12..16].copy_from_slice(enc);
    h
}

#[test]
fn rpf_header_variants() {
    let open = rpf::parse_header(&header(b"RPF7", 10, 200, b"OPEN", true), 4096).unwrap();
    assert_eq!((open.version.as_str(), open.entry_count, open.names_length), ("RPF7", 10, 200));
    assert_eq!(open.encryption, "None (open)");
    assert!(open.header_consistent);

    let le = rpf::parse_header(&header(b"RPF7", 10, 200, &0x0FFF_FFF9u32.to_le_bytes(), false), 4096).unwrap();
    assert_eq!((le.entry_count, le.encryption.as_str()), (10, "AES"));
    assert!(le.byte_order.starts_with("little"));

    let ng = rpf::parse_header(&header(b"RPF7", 10, 200, &0x0FEF_FFFFu32.to_be_bytes(), true), 4096).unwrap();
    assert_eq!(ng.encryption, "NG");

    let rdr = rpf::parse_header(&header(b"RPF8", 3, 40, b"OPEN", true), 4096).unwrap();
    assert_eq!(rdr.version, "RPF8");

    // numbers that cannot fit in the file are flagged, not trusted
    let bad = rpf::parse_header(&header(b"RPF7", 9_999_999, 200, b"OPEN", true), 4096).unwrap();
    assert!(!bad.header_consistent);

    assert!(rpf::parse_header(&header(b"PK\x03\x04", 1, 1, b"OPEN", true), 4096).is_none());
    assert!(rpf::parse_header(&header(b"RPFx", 1, 1, b"OPEN", true), 4096).is_none());
}

#[test]
fn rpf_inspect_reads_files_and_ignores_others() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("a.rpf");
    let mut bytes = header(b"RPF7", 2, 20, b"OPEN", true).to_vec();
    bytes.extend(vec![0u8; 100]);
    fs::write(&p, &bytes).unwrap();
    assert_eq!(rpf::inspect(&p).unwrap().unwrap().entry_count, 2);
    write(&t.path().join("tiny.rpf"), "x");
    assert!(rpf::inspect(&t.path().join("tiny.rpf")).unwrap().is_none());
    assert!(rpf::inspect(&t.path().join("missing.rpf")).is_err());

    let g = legacy(t.path());
    fs::write(g.join("x64a.rpf"), &bytes).unwrap();
    assert!(explorer::file_info(&g, "x64a.rpf").unwrap().rpf.is_some());
    assert!(explorer::file_info(&g, "x64b.rpf").unwrap().rpf.is_none());
}

// ------------------------------------------------------------- mods folder

#[test]
fn mods_folder_plan_selects_only_what_is_needed_and_changes_nothing() {
    let t = tempfile::tempdir().unwrap();
    let g = legacy(t.path());
    let before = snapshot(&g);
    let plan = modsfolder::plan("gta5-legacy", &g).unwrap();
    let rels: Vec<_> = plan.items.iter().map(|i| i.rel.as_str()).collect();
    assert_eq!(rels.len(), 5, "{rels:?}");
    for want in ["update/update.rpf", "update/x64/dlcpacks/mpheist/dlc.rpf", "x64a.rpf", "x64b.rpf"] {
        assert!(rels.contains(&want), "{want} missing from {rels:?}");
    }
    for unwanted in ["GTA5.exe", "common.rpf", "PlayGTAV.exe", "Redistributable/vc.exe"] {
        assert!(!rels.contains(&unwanted));
    }
    assert!(plan.items.iter().all(|i| i.action == Action::Copy));
    assert!(!g.join("mods").exists(), "planning must not create the folder");
    assert_eq!(snapshot(&g), before);
    let v = plan.view();
    assert_eq!((v.copy_count, v.conflict_count, v.present_count), (5, 0, 0));
    assert!(v.groups.iter().any(|g| g.name == "update" && g.files == 3));
}

#[test]
fn mods_folder_refuses_unsafe_or_unsupported_targets() {
    let t = tempfile::tempdir().unwrap();
    // Enhanced and other games: blocked by capability
    let e = t.path().join("Enh");
    write(&e.join("GTA5_Enhanced.exe"), "x");
    write(&e.join("update/update.rpf"), "x");
    write(&e.join("x64a.rpf"), "x");
    assert!(matches!(modsfolder::plan("gta5-enhanced", &e), Err(Error::Blocked(_))));
    // a Legacy-looking folder that is really Enhanced
    let mixed = legacy(&t.path().join("m"));
    write(&mixed.join("GTA5_Enhanced.exe"), "x");
    assert!(matches!(modsfolder::plan("gta5-legacy", &mixed), Err(Error::Blocked(_))));
    // incomplete installs
    let g = legacy(&t.path().join("n"));
    fs::remove_file(g.join("update/update.rpf")).unwrap();
    assert!(matches!(modsfolder::plan("gta5-legacy", &g), Err(Error::Blocked(_))));
    let g2 = legacy(&t.path().join("o"));
    fs::remove_file(g2.join("x64a.rpf")).unwrap();
    fs::remove_file(g2.join("x64b.rpf")).unwrap();
    assert!(matches!(modsfolder::plan("gta5-legacy", &g2), Err(Error::Blocked(_))));
    // not a game folder / relative path
    assert!(modsfolder::plan("gta5-legacy", t.path()).is_err());
    assert!(modsfolder::plan("gta5-legacy", Path::new("relative")).is_err());
    // a file called "mods"
    let g3 = legacy(&t.path().join("p"));
    write(&g3.join("mods"), "i am a file");
    assert!(matches!(modsfolder::plan("gta5-legacy", &g3), Err(Error::Blocked(_))));
}

#[test]
fn mods_folder_copies_verifies_records_and_protects_originals() {
    let t = tempfile::tempdir().unwrap();
    let g = legacy(t.path());
    let db = db();
    let before: Vec<_> = snapshot(&g);
    let plan = modsfolder::plan("gta5-legacy", &g).unwrap();
    assert!(modsfolder::execute(&db, &plan, false, &mut noop).is_err(), "needs confirmation");
    assert!(!g.join("mods").exists());

    let r = modsfolder::execute(&db, &plan, true, &mut noop).unwrap();
    assert_eq!((r.copied, r.verified), (5, true));
    assert_eq!(read(&g.join("mods/update/x64/dlcpacks/mpheist/dlc.rpf")), "dlc2");
    assert_eq!(read(&g.join("mods/x64a.rpf")), "x64a-data");
    assert!(!g.join("mods/common.rpf").exists());
    // originals byte-identical
    let after: Vec<_> = snapshot(&g).into_iter().filter(|(p, _)| !p.starts_with("mods")).collect();
    assert_eq!(after, before);
    // recorded
    let st = modsfolder::status(&db, &g).unwrap();
    assert_eq!((st.exists, st.managed_files), (true, 5));
    let op = db.get_operation(&r.operation_id).unwrap();
    assert_eq!((op.status.as_str(), op.files_affected, op.kind.as_str()), ("succeeded", 5, "mods_folder_prepare"));
    assert!(modsfolder::verify(&db, &g, &mut noop).unwrap().problems.is_empty());
    assert!(fs::read_dir(g.join("mods")).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().ends_with(".modforge-part")));
}

#[test]
fn mods_folder_second_run_finds_everything_present_and_never_overwrites() {
    let t = tempfile::tempdir().unwrap();
    let g = legacy(t.path());
    let db = db();
    prepare(&db, &g);
    let again = modsfolder::plan("gta5-legacy", &g).unwrap();
    assert_eq!(again.counts(), (0, 0, 5, 0));

    // the user edits a copy; ModForge must report a conflict and leave it alone
    write(&g.join("mods/x64a.rpf"), "user edited this");
    fs::remove_file(g.join("mods/x64b.rpf")).unwrap();
    let plan = modsfolder::plan("gta5-legacy", &g).unwrap();
    let (copy, _, present, conflicts) = plan.counts();
    assert_eq!((copy, present, conflicts), (1, 3, 1));
    let v = plan.view();
    assert_eq!(v.conflicts[0].rel, "x64a.rpf");
    let r = modsfolder::execute(&db, &plan, true, &mut noop).unwrap();
    assert_eq!((r.copied, r.conflicts_skipped), (1, 1));
    assert_eq!(read(&g.join("mods/x64a.rpf")), "user edited this");
    assert_eq!(read(&g.join("mods/x64b.rpf")), "x64b-data");
    // verification notices the user's edit to a copy ModForge made
    let v = modsfolder::verify(&db, &g, &mut noop).unwrap();
    assert_eq!(v.problems.len(), 1);
    assert!(v.problems[0].contains("x64a.rpf"));
}

#[test]
fn mods_folder_failure_rolls_back_only_its_own_files() {
    let t = tempfile::tempdir().unwrap();
    let g = legacy(t.path());
    let db = db();
    let plan = modsfolder::plan("gta5-legacy", &g).unwrap();
    // a source vanishes after the preview (the game was being updated, say)
    fs::remove_file(g.join("x64b.rpf")).unwrap();
    let err = modsfolder::execute(&db, &plan, true, &mut noop).unwrap_err();
    assert!(err.to_string().contains("rolled back"), "{err}");
    assert!(snapshot(&g.join("mods")).is_empty(), "nothing may remain: {:?}", snapshot(&g.join("mods")));
    assert_eq!(read(&g.join("x64a.rpf")), "x64a-data");
    let ops = db.list_operations(5).unwrap();
    assert_eq!(ops[0].status, "failed");
    assert!(ops[0].recovery.contains("rolled back"), "{}", ops[0].recovery);
    assert!(db.managed_index("gta5-legacy").unwrap().is_empty());
}

#[test]
fn interrupted_operation_is_flagged_and_recoverable() {
    let t = tempfile::tempdir().unwrap();
    let g = legacy(t.path());
    let db = db();
    let plan = modsfolder::plan("gta5-legacy", &g).unwrap();
    let mods = g.join("mods");
    // Simulate a crash: two files finished, one half-copied, then the process died.
    let op = journal::begin(&db, "mods_folder_prepare", "gta5-legacy", "Prepare mods folder", ).unwrap();
    let owner = mods.to_string_lossy().into_owned();
    let items: Vec<_> = plan.items.iter().take(3).collect();
    for (n, item) in items.iter().enumerate() {
        let dest = Path::new(&item.dest);
        let id = db.add_managed(&mf_db::NewManaged { owner_kind: "mods_folder", owner_id: &owner, operation_id: &op, game_id: "gta5-legacy", path: &item.dest, rel: &item.rel, size: 0, blake3: "", replaced_backup_id: None }).unwrap();
        let (h, size) = journal::stage(Path::new(&item.src), dest).unwrap();
        db.set_managed_hash(id, size as i64, &h).unwrap();
        if n < 2 {
            journal::commit(dest).unwrap();
            db.set_managed_state(id, "done").unwrap();
        } // the third stays as a .modforge-part file with a pending row
    }
    assert_eq!(mods::flag_interrupted(&db).unwrap(), 1);
    let o = db.get_operation(&op).unwrap();
    assert_eq!((o.status.as_str(), o.recovery.as_str()), ("interrupted", "needs recovery"));
    assert!(snapshot(&mods).len() >= 3);

    let rep = journal::rollback_operation(&db, &op).unwrap();
    assert_eq!(rep.removed, 2);
    assert!(rep.failed.is_empty() && rep.left_alone.is_empty());
    assert!(snapshot(&mods).is_empty(), "files and part files must be gone: {:?}", snapshot(&mods));
    assert_eq!(db.get_operation(&op).unwrap().status, "rolled_back");
    assert!(journal::rollback_operation(&db, &op).is_err(), "cannot roll back twice");
    // originals untouched
    assert_eq!(read(&g.join("update/update.rpf")), "update-archive");
}

#[test]
fn rollback_never_deletes_files_the_user_changed() {
    let t = tempfile::tempdir().unwrap();
    let g = legacy(t.path());
    let db = db();
    let r = prepare(&db, &g);
    write(&g.join("mods/x64a.rpf"), "my own edit");
    write(&g.join("mods/unrelated.txt"), "not managed");
    let rep = journal::rollback_operation(&db, &r.operation_id).unwrap();
    assert_eq!(rep.removed, 4);
    assert_eq!(rep.left_alone.len(), 1);
    assert_eq!(read(&g.join("mods/x64a.rpf")), "my own edit");
    assert_eq!(read(&g.join("mods/unrelated.txt")), "not managed");
}

// ------------------------------------------------------------- mod library

fn make_mod(root: &Path, name: &str, version: Option<&str>, files: &[(&str, &str)]) -> PathBuf {
    let d = root.join(format!("src-{name}"));
    for (rel, text) in files {
        write(&d.join(rel), text);
    }
    let meta = match version {
        Some(v) => format!(r#"{{"name":"{name}","version":"{v}"}}"#),
        None => format!(r#"{{"name":"{name}"}}"#),
    };
    write(&d.join("modforge.json"), &meta);
    d
}

struct Env {
    _t: tempfile::TempDir,
    game: PathBuf,
    lib: PathBuf,
    backups: PathBuf,
    root: PathBuf,
    db: Db,
}

fn env() -> Env {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().to_path_buf();
    let game = legacy(&root);
    let db = db();
    prepare(&db, &game);
    Env { lib: root.join("library"), backups: root.join("backups"), game, root, db, _t: t }
}

fn import(e: &Env, dir: &Path) -> mf_db::ModRecord {
    mods::import(&e.db, dir, "gta5-legacy", &e.lib, &mut noop).unwrap()
}

fn install(e: &Env, m: &mf_db::ModRecord) -> mods::InstallResult {
    let plan = mods::plan_install(&e.db, &m.id, "gta5-legacy", &e.game).unwrap();
    mods::execute_install(&e.db, &plan, &e.backups, true, &mut noop).unwrap()
}

#[test]
fn mod_import_records_metadata_and_validates() {
    let e = env();
    let src = make_mod(&e.root, "Police Pack", Some("1.2"), &[("update/x64/dlcpacks/police/dlc.rpf", "police"), ("readme.txt", "hi")]);
    let m = import(&e, &src);
    assert_eq!((m.name.as_str(), m.version.as_deref(), m.file_count, m.game_id.as_str()), ("Police Pack", Some("1.2"), 2, "gta5-legacy"));
    assert!(Path::new(&m.library_path).join("files/update/x64/dlcpacks/police/dlc.rpf").is_file());
    assert!(!Path::new(&m.library_path).join("files/modforge.json").exists(), "metadata is not installed");
    assert_eq!(e.db.list_mods().unwrap().len(), 1);
    assert!(mods::import(&e.db, &src, "gta5-legacy", &e.lib, &mut noop).is_err(), "duplicate");
    // other games and editions cannot import
    assert!(matches!(mods::import(&e.db, &src, "gta5-enhanced", &e.lib, &mut noop), Err(Error::Blocked(_))));
    // single file, default name from the file
    write(&e.root.join("single.meta"), "m");
    let one = import(&e, &e.root.join("single.meta"));
    assert_eq!((one.name.as_str(), one.file_count), ("single", 1));
    // empty folder / missing / relative
    fs::create_dir_all(e.root.join("empty")).unwrap();
    assert!(mods::import(&e.db, &e.root.join("empty"), "gta5-legacy", &e.lib, &mut noop).is_err());
    assert!(mods::import(&e.db, &e.root.join("nope"), "gta5-legacy", &e.lib, &mut noop).is_err());
    assert!(mods::import(&e.db, Path::new("rel"), "gta5-legacy", &e.lib, &mut noop).is_err());
    assert_eq!(e.db.list_mods().unwrap().len(), 2);
}

#[test]
fn mod_install_and_uninstall_roundtrip_restores_everything() {
    let e = env();
    let originals = snapshot(&e.game).into_iter().filter(|(p, _)| !p.starts_with("mods")).collect::<Vec<_>>();
    let src = make_mod(&e.root, "Pack", Some("1.0"), &[
        ("update/x64/dlcpacks/new/dlc.rpf", "new-dlc"),
        ("update/update.rpf", "patched-update"),          // replaces the mods-folder copy
        ("data/handling.meta", "handling"),
    ]);
    let m = import(&e, &src);
    let plan = mods::plan_install(&e.db, &m.id, "gta5-legacy", &e.game).unwrap();
    let v = plan.view();
    assert_eq!((v.create, v.replace, v.same, v.blocked), (2, 1, 0, 0));
    assert!(plan.items.iter().any(|i| i.action == InstallAction::Replace && i.rel == "update/update.rpf"));
    assert!(mods::execute_install(&e.db, &plan, &e.backups, false, &mut noop).is_err(), "needs confirmation");
    assert_eq!(read(&e.game.join("mods/update/update.rpf")), "update-archive");

    let r = mods::execute_install(&e.db, &plan, &e.backups, true, &mut noop).unwrap();
    assert_eq!((r.created, r.replaced), (2, 1));
    assert_eq!(read(&e.game.join("mods/update/update.rpf")), "patched-update");
    assert_eq!(read(&e.game.join("mods/data/handling.meta")), "handling");
    assert!(e.db.get_mod(&m.id).unwrap().installed);
    // the game's own files are untouched, and a verified safety backup exists
    assert_eq!(snapshot(&e.game).into_iter().filter(|(p, _)| !p.starts_with("mods")).collect::<Vec<_>>(), originals);
    let bid = r.backup_id.expect("replaced files need a safety backup");
    assert_eq!(e.db.get_backup(&bid).unwrap().kind, "safety");
    assert_eq!(e.db.get_operation(&r.operation_id).unwrap().backup_id.as_deref(), Some(bid.as_str()));
    // tracked, and the mods-folder check does not blame the mod's replacement
    assert_eq!(e.db.managed_for_owner("mod", &m.id).unwrap().len(), 3);
    assert!(modsfolder::verify(&e.db, &e.game, &mut noop).unwrap().problems.is_empty());
    assert!(mods::plan_install(&e.db, &m.id, "gta5-legacy", &e.game).is_err(), "already installed");

    // uninstall: preview, then execute
    let up = mods::plan_uninstall(&e.db, &m.id).unwrap();
    let kinds: Vec<_> = up.items.iter().map(|i| i.action).collect();
    assert_eq!(kinds.iter().filter(|a| **a == UninstallAction::Remove).count(), 2);
    assert_eq!(kinds.iter().filter(|a| **a == UninstallAction::RestoreOriginal).count(), 1);
    assert!(mods::execute_uninstall(&e.db, &up, false).is_err());
    let rep = mods::execute_uninstall(&e.db, &up, true).unwrap();
    assert_eq!((rep.removed, rep.restored), (2, 1));
    assert_eq!(read(&e.game.join("mods/update/update.rpf")), "update-archive");
    assert!(!e.game.join("mods/data/handling.meta").exists());
    assert!(!e.game.join("mods/update/x64/dlcpacks/new/dlc.rpf").exists());
    assert!(!e.db.get_mod(&m.id).unwrap().installed);
    assert_eq!(e.db.managed_for_owner("mod", &m.id).unwrap().len(), 0);
    assert_eq!(snapshot(&e.game).into_iter().filter(|(p, _)| !p.starts_with("mods")).collect::<Vec<_>>(), originals);
    assert!(modsfolder::verify(&e.db, &e.game, &mut noop).unwrap().problems.is_empty());
    // history recorded each step
    let kinds: Vec<String> = e.db.list_operations(20).unwrap().into_iter().map(|o| o.kind).collect();
    for k in ["mods_folder_prepare", "mod_import", "mod_install", "mod_uninstall"] {
        assert!(kinds.contains(&k.to_string()), "{k} in {kinds:?}");
    }
}

#[test]
fn uninstall_leaves_user_modified_files_and_other_files_alone() {
    let e = env();
    let src = make_mod(&e.root, "Pack", None, &[("data/a.meta", "a"), ("data/b.meta", "b")]);
    let m = import(&e, &src);
    install(&e, &m);
    write(&e.game.join("mods/data/a.meta"), "user tweaked");
    write(&e.game.join("mods/data/mine.meta"), "user file");
    fs::remove_file(e.game.join("mods/data/b.meta")).unwrap();
    let up = mods::plan_uninstall(&e.db, &m.id).unwrap();
    assert!(up.items.iter().any(|i| i.action == UninstallAction::LeaveModified));
    assert!(up.items.iter().any(|i| i.action == UninstallAction::AlreadyGone));
    let rep = mods::execute_uninstall(&e.db, &up, true).unwrap();
    assert_eq!((rep.left_alone.len(), rep.missing, rep.removed), (1, 1, 0));
    assert_eq!(read(&e.game.join("mods/data/a.meta")), "user tweaked");
    assert_eq!(read(&e.game.join("mods/data/mine.meta")), "user file");
}

#[test]
fn conflicting_mods_are_blocked_until_the_first_is_removed() {
    let e = env();
    let a = import(&e, &make_mod(&e.root, "A", None, &[("data/shared.meta", "from-a")]));
    let b = import(&e, &make_mod(&e.root, "B", None, &[("data/shared.meta", "from-b"), ("data/own.meta", "own")]));
    install(&e, &a);
    let plan = mods::plan_install(&e.db, &b.id, "gta5-legacy", &e.game).unwrap();
    let v = plan.view();
    assert_eq!((v.blocked, v.create), (1, 1));
    assert!(v.items[0].reason.as_deref().unwrap().contains("A"), "{:?}", v.items[0]);
    assert!(matches!(mods::execute_install(&e.db, &plan, &e.backups, true, &mut noop), Err(Error::Blocked(_))));
    assert!(!e.game.join("mods/data/own.meta").exists(), "nothing is installed while conflicts remain");
    // library removal is refused for installed mods
    assert!(matches!(mods::remove_from_library(&e.db, &a.id, &e.lib), Err(Error::Blocked(_))));
    let up = mods::plan_uninstall(&e.db, &a.id).unwrap();
    mods::execute_uninstall(&e.db, &up, true).unwrap();
    install(&e, &b);
    assert_eq!(read(&e.game.join("mods/data/shared.meta")), "from-b");
}

#[test]
fn install_needs_a_prepared_mods_folder_and_a_healthy_library() {
    let t = tempfile::tempdir().unwrap();
    let g = legacy(t.path());
    let db = db();
    let lib = t.path().join("library");
    let m = mods::import(&db, &make_mod(t.path(), "Pack", None, &[("a.meta", "a")]), "gta5-legacy", &lib, &mut noop).unwrap();
    assert!(matches!(mods::plan_install(&db, &m.id, "gta5-legacy", &g), Err(Error::Blocked(_))), "no mods folder yet");
    prepare(&db, &g);
    // wrong edition
    assert!(mods::plan_install(&db, &m.id, "gta5-enhanced", &g).is_err());
    // damaged library copy is caught before anything is written
    let plan = mods::plan_install(&db, &m.id, "gta5-legacy", &g).unwrap();
    write(&Path::new(&m.library_path).join("files/a.meta"), "corrupted");
    assert!(matches!(mods::execute_install(&db, &plan, &t.path().join("b"), true, &mut noop), Err(Error::Verification(_))));
    assert!(!g.join("mods/a.meta").exists());
    assert!(!db.get_mod(&m.id).unwrap().installed);
}

#[test]
fn failed_install_rolls_back_and_restores_replaced_files() {
    let e = env();
    let src = make_mod(&e.root, "Pack", None, &[("update/update.rpf", "patched"), ("z-last.meta", "z")]);
    let m = import(&e, &src);
    let plan = mods::plan_install(&e.db, &m.id, "gta5-legacy", &e.game).unwrap();
    // make the second file's destination unusable: a folder appears where the file should go
    fs::create_dir_all(e.game.join("mods/z-last.meta")).unwrap();
    let err = mods::execute_install(&e.db, &plan, &e.backups, true, &mut noop).unwrap_err();
    assert!(err.to_string().contains("rolled back"), "{err}");
    assert_eq!(read(&e.game.join("mods/update/update.rpf")), "update-archive", "the replaced file must be restored");
    assert!(!e.db.get_mod(&m.id).unwrap().installed);
    assert_eq!(e.db.list_operations(1).unwrap()[0].status, "failed");
    assert!(e.db.managed_for_owner("mod", &m.id).unwrap().is_empty());
}

#[test]
fn interrupted_install_can_be_recovered_by_the_user() {
    let e = env();
    let m = import(&e, &make_mod(&e.root, "Pack", None, &[("update/update.rpf", "patched"), ("data/x.meta", "x")]));
    let plan = mods::plan_install(&e.db, &m.id, "gta5-legacy", &e.game).unwrap();
    mods::execute_install(&e.db, &plan, &e.backups, true, &mut noop).unwrap();
    // pretend the app died before the operation was closed
    let op = e.db.list_operations(1).unwrap()[0].id.clone();
    e.db.finish_operation(&op, "running", 2, "").unwrap();
    assert_eq!(mods::flag_interrupted(&e.db).unwrap(), 1);
    assert_eq!(e.db.get_operation(&op).unwrap().status, "interrupted");
    let rep = journal::rollback_operation(&e.db, &op).unwrap();
    assert_eq!((rep.removed, rep.restored), (1, 1));
    assert_eq!(read(&e.game.join("mods/update/update.rpf")), "update-archive");
    assert!(!e.db.get_mod(&m.id).unwrap().installed);
}

#[test]
fn library_removal_only_touches_its_own_folder() {
    let e = env();
    let m = import(&e, &make_mod(&e.root, "Pack", None, &[("a.meta", "a")]));
    write(&e.root.join("keep/me.txt"), "keep");
    mods::remove_from_library(&e.db, &m.id, &e.lib).unwrap();
    assert!(!Path::new(&m.library_path).exists());
    assert!(e.db.get_mod(&m.id).is_err());
    assert_eq!(read(&e.root.join("keep/me.txt")), "keep");
    // a record pointing somewhere else is refused
    let mut bad = import(&e, &make_mod(&e.root, "Other", None, &[("a.meta", "a")]));
    bad.id = "forged".into();
    bad.library_path = e.root.join("keep").to_string_lossy().into_owned();
    e.db.insert_mod(&bad).unwrap();
    assert!(matches!(mods::remove_from_library(&e.db, "forged", &e.lib), Err(Error::Blocked(_))));
    assert_eq!(read(&e.root.join("keep/me.txt")), "keep");
}
