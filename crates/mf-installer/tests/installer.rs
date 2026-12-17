use mf_db::Db;
use mf_installer::import::{import_package, Imported};
use mf_installer::package::{inspect, safe_rel, Limits};
use mf_installer::{compat, conflicts, deps, install, lock, repair, update};
use mf_studio::{modsfolder, mods};
use std::io::Write;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use zip::write::SimpleFileOptions;

fn noop(_: &mf_studio::Progress) {}

struct Env {
    _t: TempDir,
    root: PathBuf,
    db: Db,
    game: PathBuf,
}
impl Env {
    fn lib(&self) -> PathBuf { self.root.join("lib") }
    fn stage(&self) -> PathBuf { self.root.join("stage") }
    fn backups(&self) -> PathBuf { self.root.join("backups") }
    fn pkgs(&self) -> PathBuf { self.root.join("pkgs") }
}

fn write(p: &Path, s: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, s).unwrap();
}

/// A simulated GTA V Legacy install with a prepared mods folder. Never a real game.
fn env() -> Env {
    let t = tempfile::tempdir().unwrap();
    let root = mf_core::safety::canonical(t.path()).unwrap();
    let g = root.join("GTAV");
    write(&g.join("GTA5.exe"), "exe");
    write(&g.join("PlayGTAV.exe"), "launcher");
    write(&g.join("update/update.rpf"), "update-archive");
    write(&g.join("update/x64/dlcpacks/patchday1ng/dlc.rpf"), "dlc1");
    write(&g.join("update/x64/dlcpacks/mpheist/dlc.rpf"), "dlc2");
    write(&g.join("x64a.rpf"), "x64a-data");
    write(&g.join("x64b.rpf"), "x64b-data");
    write(&g.join("common.rpf"), "common");
    write(&g.join("Redistributable/vc.exe"), "redist");
    let db = Db::open_in_memory().unwrap();
    let plan = modsfolder::plan("gta5-legacy", &g).unwrap();
    modsfolder::execute(&db, &plan, true, &mut noop).unwrap();
    Env { _t: t, root, db, game: g }
}

fn zip_of(path: &Path, entries: &[(&str, &[u8])]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for (n, b) in entries {
        z.start_file(*n, SimpleFileOptions::default()).unwrap();
        z.write_all(b).unwrap();
    }
    z.finish().unwrap();
}

fn imp(e: &Env, zip: &Path, game: &str) -> mf_core::Result<Imported> {
    import_package(&e.db, zip, game, &e.lib(), &e.stage(), &Limits::default(), &mut noop)
}

fn manifest(name: &str, version: &str, extra: &str) -> String {
    format!(r#"{{"name":"{name}","version":"{version}"{extra}}}"#)
}

fn make(e: &Env, file: &str, name: &str, version: &str, extra: &str, files: &[(&str, &str)]) -> Imported {
    let m = manifest(name, version, extra);
    let mut entries: Vec<(&str, &[u8])> = vec![("modforge.json", m.as_bytes())];
    for (n, c) in files {
        entries.push((n, c.as_bytes()));
    }
    let p = e.pkgs().join(file);
    zip_of(&p, &entries);
    imp(e, &p, "gta5-legacy").unwrap()
}

fn confirm_install(e: &Env, id: &str) -> mf_core::Result<mods::InstallResult> {
    let (pf, plan) = install::preflight(&e.db, id, "gta5-legacy", &e.game)?;
    assert!(pf.can_install, "blockers: {:?}", pf.blockers);
    install::install(&e.db, &plan.unwrap(), &e.backups(), true, &mut noop)
}

// ------------------------------------------------------------ archive validation

#[test]
fn path_safety_rules() {
    for bad in ["../evil.txt", "a/../../evil.txt", "/abs.txt", "C:/x.txt", "C:\\x.txt", "a/b.txt:stream", "CON", "a/NUL.txt", "a/b./c.txt", "", "a\u{0}b", "a//..", "\\\\server\\share\\x"] {
        assert!(safe_rel(bad, 240).is_err(), "should refuse {bad:?}");
    }
    assert_eq!(safe_rel("a\\b/c.txt", 240).unwrap(), "a/b/c.txt");
    assert!(safe_rel(&"a/".repeat(200), 240).is_err());
}

#[test]
fn zip_hostile_entries_are_refused_and_nothing_is_written() {
    let e = env();
    for (i, name) in ["../evil.txt", "/abs.txt", "C:/Windows/evil.txt", "x/..\\..\\evil.txt", "file.txt:hidden", "NUL.txt"].iter().enumerate() {
        let p = e.pkgs().join(format!("bad{i}.zip"));
        zip_of(&p, &[("ok.txt", b"ok"), (name, b"bad")]);
        let err = imp(&e, &p, "gta5-legacy").err().unwrap_or_else(|| panic!("{name} accepted"));
        assert!(err.to_string().contains("Unsafe package"), "{name}: {err}");
    }
    assert!(e.db.list_mods().unwrap().is_empty());
    assert!(!e.root.join("evil.txt").exists());
    assert!(!e.lib().exists() || std::fs::read_dir(e.lib()).unwrap().next().is_none());
}

#[test]
fn zip_case_duplicates_symlinks_bombs_and_limits() {
    let e = env();
    let p = e.pkgs().join("dup.zip");
    zip_of(&p, &[("a/File.txt", b"1"), ("a/file.TXT", b"2")]);
    assert!(inspect(&p, &Limits::default()).is_err());

    let p = e.pkgs().join("link.zip");
    {
        let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
        z.add_symlink("link", "/etc/passwd", SimpleFileOptions::default()).unwrap();
        z.finish().unwrap();
    }
    assert!(inspect(&p, &Limits::default()).is_err());

    let p = e.pkgs().join("bomb.zip");
    let zeros = vec![0u8; 8 * 1024 * 1024];
    {
        let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
        z.start_file("big.bin", SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)).unwrap();
        z.write_all(&zeros).unwrap();
        z.finish().unwrap();
    }
    let strict = Limits { max_ratio: 50, ..Limits::default() };
    assert!(inspect(&p, &strict).unwrap_err().to_string().contains("bomb"));

    let tiny = Limits { max_total_bytes: 1000, ..Limits::default() };
    assert!(inspect(&p, &tiny).is_err());
    let few = Limits { max_entries: 2, ..Limits::default() };
    let p = e.pkgs().join("many.zip");
    zip_of(&p, &[("a", b"1"), ("b", b"2"), ("c", b"3")]);
    assert!(inspect(&p, &few).is_err());
}

#[test]
fn unsupported_package_types_are_labelled() {
    let e = env();
    for ext in ["rar", "7z", "tar", "gz"] {
        let p = e.pkgs().join(format!("x.{ext}"));
        write(&p, "data");
        let err = imp(&e, &p, "gta5-legacy").err().unwrap();
        assert!(err.to_string().to_lowercase().contains("unsupported"), "{ext}: {err}");
    }
}

#[test]
fn corrupt_zip_is_refused() {
    let e = env();
    let p = e.pkgs().join("corrupt.zip");
    write(&p, "this is not a zip");
    assert!(imp(&e, &p, "gta5-legacy").is_err());
}

#[test]
fn executables_are_warned_about_and_never_run() {
    let e = env();
    let m = make(&e, "exe.zip", "Tool", "1.0", "", &[("scripts/run.bat", "echo hi"), ("scripts/plugin.asi", "x"), ("a.txt", "a")]);
    assert!(m.report.executables.len() >= 2);
    let pkg = e.db.get_mod_package(&m.record.id).unwrap().unwrap();
    assert!(pkg.warnings.iter().any(|w| w.starts_with("high:")));
    let c = compat::check(&e.db, &m.record.id, "gta5-legacy").unwrap();
    assert_eq!(c.verdict, "warnings");
}

#[test]
fn single_mods_folder_is_stripped_with_a_note() {
    let e = env();
    let m = make(&e, "wrapped.zip", "Wrapped", "1.0", "", &[("mods/scripts/a.txt", "a"), ("mods/b.txt", "b")]);
    let files: Vec<_> = mods::read_manifest(&mods::lib_dir(&m.record)).unwrap().files.into_iter().map(|f| f.rel).collect();
    assert!(files.contains(&"scripts/a.txt".to_string()), "{files:?}");
    assert!(!m.report.layout_note.clone().unwrap_or_default().is_empty());
}

// ------------------------------------------------------------ metadata

#[test]
fn metadata_is_stored_as_declared_and_unknown_editions_ignored() {
    let e = env();
    let extra = r#","author":"Someone","description":"Does a thing","instructions":"Just install","source":"https://example.com","editions":["gta5-legacy","made-up-game"],"requires":[{"name":"Base","minVersion":"1.2"}]"#;
    let m = make(&e, "meta.zip", "Meta", "2.0", extra, &[("a.txt", "a")]);
    let p = e.db.get_mod_package(&m.record.id).unwrap().unwrap();
    assert_eq!((p.author.as_str(), p.source_kind.as_str()), ("Someone", "zip"));
    assert!(p.manifest_declared);
    assert_eq!(p.editions, vec!["gta5-legacy"]);
    assert!(!p.package_blake3.is_empty());
    let d = e.db.mod_dependencies(&m.record.id).unwrap();
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].min_version.as_deref(), Some("1.2"));
}

#[test]
fn package_for_another_edition_is_refused_for_legacy() {
    let e = env();
    let p = e.pkgs().join("enh.zip");
    zip_of(&p, &[("modforge.json", manifest("EnhOnly", "1", r#","editions":["gta5-enhanced"]"#).as_bytes()), ("a.txt", b"a")]);
    let err = imp(&e, &p, "gta5-legacy").err().unwrap();
    assert!(err.to_string().contains("not for the selected game"), "{err}");
    assert!(e.db.list_mods().unwrap().is_empty());
}

#[test]
fn folder_and_single_file_sources_import() {
    let e = env();
    let dir = e.pkgs().join("folder-mod");
    write(&dir.join("scripts/a.txt"), "a");
    let r = import_package(&e.db, &dir, "gta5-legacy", &e.lib(), &e.stage(), &Limits::default(), &mut noop).unwrap();
    assert_eq!(r.report.kind, "folder");
    let f = e.pkgs().join("single.txt");
    write(&f, "x");
    let r = import_package(&e.db, &f, "gta5-legacy", &e.lib(), &e.stage(), &Limits::default(), &mut noop).unwrap();
    assert_eq!(r.report.kind, "file");
    assert!(std::fs::read_dir(e.stage()).unwrap().next().is_none(), "staging is cleaned up");
}

// ------------------------------------------------------------ compatibility

#[test]
fn enhanced_and_rdr2_installs_are_not_supported() {
    let e = env();
    let m = make(&e, "c.zip", "C", "1", "", &[("a.txt", "a")]);
    for g in ["gta5-enhanced", "rdr2"] {
        let c = compat::check(&e.db, &m.record.id, g).unwrap();
        assert_eq!(c.verdict, "blocked", "{g}");
    }
    let c = compat::check(&e.db, &m.record.id, "gta5-legacy").unwrap();
    assert_ne!(c.verdict, "blocked");
}

// ------------------------------------------------------------ install / uninstall

#[test]
fn install_preview_then_install_then_uninstall_restores_originals() {
    let e = env();
    let m = make(&e, "i.zip", "Inst", "1.0", "", &[("scripts/new.txt", "new"), ("update/update.rpf", "modded")]);
    // Seed an existing file in the mods folder so the install has to back it up.
    write(&e.game.join("mods/update/update.rpf"), "original-in-mods");
    let (pf, plan) = install::preflight(&e.db, &m.record.id, "gta5-legacy", &e.game).unwrap();
    assert!(pf.can_install, "{:?}", pf.blockers);
    let v = pf.install.as_ref().unwrap();
    assert_eq!((v.create, v.replace), (1, 1));
    assert_eq!(pf.backup_files, 1);
    assert!(pf.new_folders.iter().any(|f| f.ends_with("scripts")));
    // Preview changes nothing.
    assert!(!e.game.join("mods/scripts/new.txt").exists());
    // Never silently overwrites: confirmation is required.
    assert!(install::install(&e.db, plan.as_ref().unwrap(), &e.backups(), false, &mut noop).is_err());
    let r = install::install(&e.db, plan.as_ref().unwrap(), &e.backups(), true, &mut noop).unwrap();
    assert_eq!((r.created, r.replaced), (1, 1));
    assert_eq!(std::fs::read_to_string(e.game.join("mods/update/update.rpf")).unwrap(), "modded");
    assert!(e.db.get_mod(&m.record.id).unwrap().installed);
    // Vanilla game files are untouched.
    assert_eq!(std::fs::read_to_string(e.game.join("update/update.rpf")).unwrap(), "update-archive");

    let (up, needed) = install::plan_safe_uninstall(&e.db, &m.record.id).unwrap();
    assert!(needed.is_empty());
    install::uninstall(&e.db, &up, true).unwrap();
    assert!(!e.game.join("mods/scripts/new.txt").exists());
    assert_eq!(std::fs::read_to_string(e.game.join("mods/update/update.rpf")).unwrap(), "original-in-mods");
    assert!(!e.db.get_mod(&m.record.id).unwrap().installed);
}

#[test]
fn failed_install_rolls_back_completely() {
    let e = env();
    let m = make(&e, "f.zip", "Fail", "1.0", "", &[("a.txt", "a"), ("b.txt", "b")]);
    let (pf, plan) = install::preflight(&e.db, &m.record.id, "gta5-legacy", &e.game).unwrap();
    assert!(pf.can_install);
    // After the preview, a file appears where the mod wants to write.
    write(&e.game.join("mods/b.txt"), "appeared later");
    let err = install::install(&e.db, &plan.unwrap(), &e.backups(), true, &mut noop).unwrap_err();
    assert!(err.to_string().contains("appeared since the preview"), "{err}");
    assert!(!e.game.join("mods/a.txt").exists(), "partial files removed");
    assert_eq!(std::fs::read_to_string(e.game.join("mods/b.txt")).unwrap(), "appeared later");
    assert!(!e.db.get_mod(&m.record.id).unwrap().installed);
    let ops = e.db.list_operations(10).unwrap();
    assert!(ops.iter().any(|o| o.kind == "mod_install" && o.status == "failed"));
}

#[test]
fn install_into_unprepared_game_is_blocked() {
    let e = env();
    std::fs::remove_dir_all(e.game.join("mods")).unwrap();
    let m = make(&e, "u.zip", "U", "1", "", &[("a.txt", "a")]);
    let (pf, plan) = install::preflight(&e.db, &m.record.id, "gta5-legacy", &e.game).unwrap();
    assert!(!pf.can_install && plan.is_none());
    assert!(pf.blockers.iter().any(|b| b.contains("mods folder")));
}

// ------------------------------------------------------------ dependencies

#[test]
fn dependencies_block_until_met_and_protect_dependents() {
    let e = env();
    let user = make(&e, "user.zip", "UserMod", "1.0", r#","requires":[{"name":"Base","minVersion":"1.2"},{"name":"Extra","optional":true}]"#, &[("user.txt", "u")]);
    let (pf, _) = install::preflight(&e.db, &user.record.id, "gta5-legacy", &e.game).unwrap();
    assert!(!pf.can_install);
    assert!(pf.blockers.iter().any(|b| b.contains("Base")));
    assert!(!pf.blockers.iter().any(|b| b.contains("Extra")), "optional deps never block");

    let old = make(&e, "base1.zip", "Base", "1.1", "", &[("base.txt", "b1")]);
    confirm_install(&e, &old.record.id).unwrap();
    let st = deps::check(&e.db, &user.record.id).unwrap();
    assert_eq!(st.iter().find(|d| d.name == "Base").unwrap().state, "too-old");

    // 1.10 is newer than 1.9 and 1.2 (numeric compare).
    assert_eq!(deps::version_cmp("1.10", "1.9"), std::cmp::Ordering::Greater);
    assert_eq!(deps::version_cmp("v2", "2.0.0"), std::cmp::Ordering::Equal);

    let (up, _) = install::plan_safe_uninstall(&e.db, &old.record.id).unwrap();
    install::uninstall(&e.db, &up, true).unwrap();
    let new = make(&e, "base2.zip", "Base", "1.3", "", &[("base.txt", "b3")]);
    confirm_install(&e, &new.record.id).unwrap();
    confirm_install(&e, &user.record.id).unwrap();

    let (up, needed) = install::plan_safe_uninstall(&e.db, &new.record.id).unwrap();
    assert_eq!(needed, vec!["UserMod"]);
    let err = install::uninstall(&e.db, &up, true).unwrap_err();
    assert!(err.to_string().contains("UserMod"));
    assert!(e.db.get_mod(&new.record.id).unwrap().installed);
}

// ------------------------------------------------------------ conflicts

#[test]
fn conflicts_are_reported_never_resolved_silently() {
    let e = env();
    let a = make(&e, "a.zip", "ModA", "1", "", &[("shared.txt", "from A"), ("a.txt", "a")]);
    let b = make(&e, "b.zip", "ModB", "1", "", &[("Shared.txt", "from B"), ("b.txt", "b")]);
    let list = conflicts::scan(&e.db, Some("gta5-legacy")).unwrap();
    let c = list.iter().find(|c| c.kind == "same-file").expect("same-file conflict");
    assert_eq!(c.mods.len(), 2);
    assert!(!c.resolutions.is_empty());

    confirm_install(&e, &a.record.id).unwrap();
    let (pf, plan) = install::preflight(&e.db, &b.record.id, "gta5-legacy", &e.game).unwrap();
    assert!(!pf.can_install);
    assert!(plan.map(|p| p.view().blocked).unwrap_or(1) >= 1 || !pf.blockers.is_empty());
    assert!(!e.game.join("mods/b.txt").exists());
    assert_eq!(std::fs::read_to_string(e.game.join("mods/shared.txt")).unwrap(), "from A");

    // Identical content is a duplicate, not a conflict.
    let e2 = env();
    make(&e2, "c.zip", "ModC", "1", "", &[("same.txt", "same")]);
    make(&e2, "d.zip", "ModD", "1", "", &[("same.txt", "same")]);
    let l = conflicts::scan(&e2.db, None).unwrap();
    assert!(l.iter().any(|c| c.kind == "duplicate" && c.severity == "warning"));
}

// ------------------------------------------------------------ updates

#[test]
fn update_replaces_old_version_and_logs_it() {
    let e = env();
    let v1 = make(&e, "v1.zip", "Pack", "1.0", "", &[("a.txt", "1"), ("gone.txt", "g")]);
    confirm_install(&e, &v1.record.id).unwrap();
    let v2 = make(&e, "v2.zip", "Pack", "1.1", "", &[("a.txt", "2"), ("new.txt", "n")]);
    let offers = update::find(&e.db, "gta5-legacy").unwrap();
    assert_eq!(offers.len(), 1);
    assert_eq!(offers[0].to_id, v2.record.id);
    let pv = update::preview(&e.db, &v1.record.id, &v2.record.id).unwrap();
    assert_eq!((pv.added.as_slice(), pv.removed.as_slice(), pv.changed.as_slice()), (&["new.txt".to_string()][..], &["gone.txt".to_string()][..], &["a.txt".to_string()][..]));
    assert!(update::swap(&e.db, &v1.record.id, &v2.record.id, "update", &e.game, &e.backups(), false, &mut noop).is_err());
    let r = update::swap(&e.db, &v1.record.id, &v2.record.id, "update", &e.game, &e.backups(), true, &mut noop).unwrap();
    assert_eq!(r.outcome, "completed");
    assert_eq!(std::fs::read_to_string(e.game.join("mods/a.txt")).unwrap(), "2");
    assert!(!e.game.join("mods/gone.txt").exists());
    assert!(e.db.get_mod(&v2.record.id).unwrap().installed && !e.db.get_mod(&v1.record.id).unwrap().installed);
    assert_eq!(e.db.list_mod_updates(10).unwrap()[0].state, "completed");

    // Going back to the previous version is the same safe operation.
    let r = update::swap(&e.db, &v2.record.id, &v1.record.id, "restore_previous", &e.game, &e.backups(), true, &mut noop).unwrap();
    assert_eq!(r.outcome, "completed");
    assert_eq!(std::fs::read_to_string(e.game.join("mods/a.txt")).unwrap(), "1");
}

#[test]
fn failed_update_puts_the_old_version_back() {
    let e = env();
    let v1 = make(&e, "v1.zip", "Pack", "1.0", "", &[("a.txt", "1")]);
    confirm_install(&e, &v1.record.id).unwrap();
    let v2 = make(&e, "v2.zip", "Pack", "2.0", "", &[("a.txt", "2"), ("blocked.txt", "x")]);
    // A folder sits where v2 wants to write a file, so v2 cannot be installed.
    std::fs::create_dir_all(e.game.join("mods/blocked.txt")).unwrap();
    let r = update::swap(&e.db, &v1.record.id, &v2.record.id, "update", &e.game, &e.backups(), true, &mut noop).unwrap();
    assert_eq!(r.outcome, "rolled-back");
    assert_eq!(std::fs::read_to_string(e.game.join("mods/a.txt")).unwrap(), "1");
    assert!(e.db.get_mod(&v1.record.id).unwrap().installed);
    assert!(!e.db.get_mod(&v2.record.id).unwrap().installed);
    assert_eq!(e.db.list_mod_updates(10).unwrap()[0].state, "rolled_back");
}

#[test]
fn update_refuses_to_discard_files_the_user_changed() {
    let e = env();
    let v1 = make(&e, "v1.zip", "Pack", "1.0", "", &[("a.txt", "1")]);
    confirm_install(&e, &v1.record.id).unwrap();
    let v2 = make(&e, "v2.zip", "Pack", "2.0", "", &[("a.txt", "2")]);
    write(&e.game.join("mods/a.txt"), "my own edit");
    assert!(update::swap(&e.db, &v1.record.id, &v2.record.id, "update", &e.game, &e.backups(), true, &mut noop).is_err());
    assert_eq!(std::fs::read_to_string(e.game.join("mods/a.txt")).unwrap(), "my own edit");
}

// ------------------------------------------------------------ repair

#[test]
fn repair_restores_missing_and_modified_files_with_a_backup() {
    let e = env();
    let m = make(&e, "r.zip", "Rep", "1.0", "", &[("a.txt", "aaa"), ("b.txt", "bbb"), ("c.txt", "ccc")]);
    confirm_install(&e, &m.record.id).unwrap();
    let r = repair::scan(&e.db, "gta5-legacy", Some(&e.game)).unwrap();
    assert_eq!((r.healthy, r.damaged), (1, 0));
    std::fs::remove_file(e.game.join("mods/a.txt")).unwrap();
    write(&e.game.join("mods/b.txt"), "tampered");
    let r = repair::scan(&e.db, "gta5-legacy", Some(&e.game)).unwrap();
    assert_eq!(r.damaged, 1);
    assert!(r.mods[0].repairable);
    let plan = repair::plan_repair(&e.db, &m.record.id).unwrap();
    let v = plan.view();
    assert_eq!((v.restore, v.replace), (1, 1));
    assert!(repair::execute_repair(&e.db, &plan, &e.backups(), false, &mut noop).is_err());
    repair::execute_repair(&e.db, &plan, &e.backups(), true, &mut noop).unwrap();
    assert_eq!(std::fs::read_to_string(e.game.join("mods/a.txt")).unwrap(), "aaa");
    assert_eq!(std::fs::read_to_string(e.game.join("mods/b.txt")).unwrap(), "bbb");
    assert_eq!(repair::scan(&e.db, "gta5-legacy", None).unwrap().damaged, 0);
    assert!(!e.game.join("mods/b.txt.modforge-old").exists());
    // The tampered file was backed up before being replaced.
    assert!(e.db.list_backups().unwrap().iter().any(|b| b.label.contains("pre-repair")));
    assert_eq!(e.db.list_repair_log(10).unwrap()[0].outcome, "succeeded");
}

#[test]
fn repair_is_refused_when_the_library_copy_is_damaged() {
    let e = env();
    let m = make(&e, "r.zip", "Rep", "1.0", "", &[("a.txt", "aaa")]);
    confirm_install(&e, &m.record.id).unwrap();
    std::fs::remove_file(e.game.join("mods/a.txt")).unwrap();
    let lib = mods::lib_dir(&m.record).join("files/a.txt");
    std::fs::write(&lib, "damaged").unwrap();
    let r = repair::scan(&e.db, "gta5-legacy", None).unwrap();
    assert_eq!(r.mods[0].state, "library-damaged");
    assert!(repair::plan_repair(&e.db, &m.record.id).is_err());
    assert!(!e.game.join("mods/a.txt").exists(), "no bad data was copied in");
}

#[test]
fn revalidate_fixes_records_when_files_were_deleted_outside_modforge() {
    let e = env();
    let m = make(&e, "r.zip", "Gone", "1.0", "", &[("a.txt", "a")]);
    confirm_install(&e, &m.record.id).unwrap();
    std::fs::remove_file(e.game.join("mods/a.txt")).unwrap();
    assert_eq!(repair::revalidate(&e.db, "gta5-legacy").unwrap().len(), 1);
    assert!(!e.db.get_mod(&m.record.id).unwrap().installed);
}

#[test]
fn interrupted_operations_are_recovered_and_block_new_installs_until_then() {
    let e = env();
    let a = make(&e, "a.zip", "A", "1", "", &[("a.txt", "a")]);
    let (_, plan) = install::preflight(&e.db, &a.record.id, "gta5-legacy", &e.game).unwrap();
    let plan = plan.unwrap();
    // Simulate a crash: an operation left running with a file written and recorded.
    let op = mf_studio::journal::begin(&e.db, "mod_install", "gta5-legacy", "Install A").unwrap();
    write(&e.game.join("mods/a.txt"), "a");
    let h = mf_backup::util::hash_file(&e.game.join("mods/a.txt")).unwrap().0;
    e.db.add_managed(&mf_db::NewManaged { owner_kind: "mod", owner_id: &a.record.id, operation_id: &op, game_id: "gta5-legacy", path: &e.game.join("mods/a.txt").to_string_lossy(), rel: "a.txt", size: 1, blake3: &h, replaced_backup_id: None }).unwrap();
    assert_eq!(mods::flag_interrupted(&e.db).unwrap(), 1);
    let err = install::install(&e.db, &plan, &e.backups(), true, &mut noop).unwrap_err();
    assert!(err.to_string().contains("did not finish"), "{err}");
    let out = repair::recover_interrupted(&e.db, "gta5-legacy", &e.game.join("mods")).unwrap();
    assert_eq!(out.len(), 1);
    assert!(!e.game.join("mods/a.txt").exists());
    assert_eq!(repair::scan(&e.db, "gta5-legacy", None).unwrap().interrupted.len(), 0);
}

// ------------------------------------------------------------ concurrency

#[test]
fn one_change_at_a_time_per_game() {
    let g1 = lock::acquire("lock-test-game").unwrap();
    assert!(lock::acquire("lock-test-game").is_err());
    assert!(lock::acquire("another-game").is_ok(), "other games are not blocked");
    drop(g1);
    assert!(lock::acquire("lock-test-game").is_ok());
}

#[test]
fn install_is_refused_while_the_game_is_locked() {
    let e = env();
    let m = make(&e, "l.zip", "L", "1", "", &[("a.txt", "a")]);
    let (_, plan) = install::preflight(&e.db, &m.record.id, "gta5-legacy", &e.game).unwrap();
    let _held = lock::acquire(&e.game.join("mods").to_string_lossy()).unwrap();
    let err = install::install(&e.db, &plan.unwrap(), &e.backups(), true, &mut noop).unwrap_err();
    assert!(err.to_string().contains("already changing"));
    assert!(!e.game.join("mods/a.txt").exists());
}
