//! Tests for the file-management and installer improvements: placement suggestions, manual placement, adapters, profiles, repair advice.
use mf_db::Db;
use mf_installer::adapters::{adapter, matches_rule};
use mf_installer::import::{import_package, import_package_at};
use mf_installer::package::{inspect, Limits};
use mf_installer::{install, profiles, repair, suggest};
use mf_studio::{compare, modsfolder};
use std::io::Write;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use zip::write::SimpleFileOptions;

fn noop(_: &mf_studio::Progress) {}

struct Env { _t: TempDir, root: PathBuf, db: Db, game: PathBuf }
impl Env {
    fn lib(&self) -> PathBuf { self.root.join("lib") }
    fn stage(&self) -> PathBuf { self.root.join("stage") }
    fn backups(&self) -> PathBuf { self.root.join("backups") }
    fn pkgs(&self) -> PathBuf { self.root.join("pkgs") }
}
fn write(p: &Path, s: &str) { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, s).unwrap(); }
fn env() -> Env {
    let t = tempfile::tempdir().unwrap();
    let root = mf_core::safety::canonical(t.path()).unwrap();
    let g = root.join("GTAV");
    for (p, c) in [("GTA5.exe", "exe"), ("PlayGTAV.exe", "l"), ("update/update.rpf", "u"), ("update/x64/dlcpacks/a/dlc.rpf", "d"), ("x64a.rpf", "x"), ("common.rpf", "c")] { write(&g.join(p), c); }
    let db = Db::open_in_memory().unwrap();
    let plan = modsfolder::plan("gta5-legacy", &g).unwrap();
    modsfolder::execute(&db, &plan, true, &mut noop).unwrap();
    Env { _t: t, root, db, game: g }
}
fn zip_of(path: &Path, entries: &[(&str, &[u8])]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for (n, b) in entries { z.start_file(*n, SimpleFileOptions::default()).unwrap(); z.write_all(b).unwrap(); }
    z.finish().unwrap();
}
fn make(e: &Env, file: &str, name: &str, files: &[(&str, &str)]) -> String {
    let m = format!(r#"{{"name":"{name}","version":"1.0"}}"#);
    let mut entries: Vec<(&str, &[u8])> = vec![("modforge.json", m.as_bytes())];
    for (n, c) in files { entries.push((n, c.as_bytes())); }
    let p = e.pkgs().join(file);
    zip_of(&p, &entries);
    import_package(&e.db, &p, "gta5-legacy", &e.lib(), &e.stage(), &Limits::default(), &mut noop).unwrap().record.id
}
fn put_on(e: &Env, id: &str) {
    let (pf, plan) = install::preflight(&e.db, id, "gta5-legacy", &e.game).unwrap();
    assert!(pf.can_install, "{:?}", pf.blockers);
    install::install(&e.db, &plan.unwrap(), &e.backups(), true, &mut noop).unwrap();
}

#[test]
fn adapters_claim_layouts_only_for_legacy() {
    assert_eq!(adapter("gta5-legacy").status, "experimental");
    for g in ["gta5-enhanced", "rdr2"] {
        let a = adapter(g);
        assert_eq!(a.status, "unavailable");
        assert!(a.rules.is_empty() && a.install_root.is_none(), "no layout may be claimed for {g}");
        assert!(matches_rule(g, "update/x64/dlcpacks/a/dlc.rpf").is_none());
    }
    assert!(matches_rule("gta5-legacy", "update/x64/a.rpf").is_some());
    assert!(matches_rule("gta5-legacy", "x64b.rpf").is_some());
    assert!(matches_rule("gta5-legacy", "scripts/thing.asi").is_none());
    assert!(matches_rule("gta5-legacy", "sub/x64b.rpf").is_none(), "the root pattern must not match nested files");
}

#[test]
fn suggestions_are_honest_about_what_they_know() {
    let e = env();
    let p = e.pkgs().join("s.zip");
    zip_of(&p, &[("update/x64/dlcpacks/car/dlc.rpf", b"d"), ("readme.txt", b"hi"), ("plugin.asi", b"MZ")]);
    let r = inspect(&p, &Limits::default()).unwrap();
    let s = suggest::suggest(&r, "gta5-legacy");
    assert_eq!(s.layout, "partly");
    assert_eq!((s.recognised, s.unrecognised), (1, 2));
    assert_eq!(s.outside_mods_folder, vec!["plugin.asi".to_string()]);
    assert!(s.needs_wizard);
    assert!(s.detected.iter().any(|d| d.game_id == "gta5-legacy" && d.basis == "layout"));
    assert!(s.notes.iter().any(|n| n.contains("cannot tell GTA V Legacy from Enhanced")));
    let t = s.placements.iter().find(|p| p.rel.starts_with("update/")).unwrap();
    assert_eq!(t.target.as_deref(), Some("mods/update/x64/dlcpacks/car/dlc.rpf"));
    // Unavailable games get no suggestions of a layout and an explanation instead.
    let s2 = suggest::suggest(&r, "rdr2");
    assert!(!s2.needs_wizard && s2.wizard_roots.is_empty());
    assert!(s2.notes.iter().any(|n| n.contains("Red Dead Redemption 2")));
}

#[test]
fn manual_placement_moves_files_under_a_chosen_folder_and_refuses_unsafe_ones() {
    let e = env();
    let p = e.pkgs().join("loose.zip");
    zip_of(&p, &[("dlc.rpf", b"data"), ("sub/extra.meta", b"meta")]);
    let imp = import_package_at(&e.db, &p, "gta5-legacy", &e.lib(), &e.stage(), &Limits::default(), Some("update/x64/dlcpacks/mine"), &mut noop).unwrap();
    let mf = mf_studio::mods::read_manifest(&mf_studio::mods::lib_dir(&imp.record)).unwrap();
    let mut rels: Vec<_> = mf.files.iter().map(|f| f.rel.clone()).collect();
    rels.sort();
    assert_eq!(rels, vec!["update/x64/dlcpacks/mine/dlc.rpf", "update/x64/dlcpacks/mine/sub/extra.meta"]);
    // The staging folder is always removed.
    assert!(!e.stage().exists() || std::fs::read_dir(e.stage()).unwrap().next().is_none());
    for bad in ["../escape", "C:/x", "a/../../b", "/abs"] {
        let r = import_package_at(&e.db, &p, "gta5-legacy", &e.lib(), &e.stage(), &Limits::default(), Some(bad), &mut noop);
        assert!(r.is_err(), "prefix {bad:?} must be refused");
    }
}

#[test]
fn profiles_switch_mod_sets_with_a_safety_snapshot() {
    let e = env();
    let a = make(&e, "a.zip", "Alpha", &[("update/x64/dlcpacks/a1/dlc.rpf", "A")]);
    let b = make(&e, "b.zip", "Bravo", &[("update/x64/dlcpacks/b1/dlc.rpf", "B")]);
    put_on(&e, &a);
    let vanilla = profiles::create(&e.db, "gta5-legacy", "Vanilla", "", &[]).unwrap();
    let both = profiles::create(&e.db, "gta5-legacy", "Both", "", &[a.clone(), b.clone()]).unwrap();
    assert!(profiles::create(&e.db, "gta5-legacy", "Vanilla", "", &[]).is_err(), "names are unique per game");
    assert!(profiles::create(&e.db, "gta5-legacy", "  ", "", &[]).is_err());

    let plan = profiles::plan_apply(&e.db, &both.id).unwrap();
    assert_eq!((plan.steps.len(), plan.unchanged), (1, 1));
    let r = profiles::apply(&e.db, &plan, &e.game, &e.backups(), true, &mut noop).unwrap();
    assert!(r.completed, "{:?}", r);
    assert!(e.game.join("mods/update/x64/dlcpacks/b1/dlc.rpf").is_file());
    assert!(profiles::list(&e.db, "gta5-legacy").unwrap().iter().any(|p| p.id == both.id && p.active));

    let plan = profiles::plan_apply(&e.db, &vanilla.id).unwrap();
    assert_eq!(plan.steps.len(), 2);
    assert!(profiles::apply(&e.db, &plan, &e.game, &e.backups(), false, &mut noop).is_err(), "needs confirmation");
    let r = profiles::apply(&e.db, &plan, &e.game, &e.backups(), true, &mut noop).unwrap();
    assert!(r.completed && r.backup_profile.is_some());
    assert!(!e.game.join("mods/update/x64/dlcpacks/a1/dlc.rpf").exists());
    // The automatic snapshot is itself a profile that brings the previous set back.
    let snap = profiles::list(&e.db, "gta5-legacy").unwrap().into_iter().find(|p| p.automatic && p.name.contains("Vanilla")).unwrap();
    assert_eq!(snap.mods.len(), 2);
    let back = profiles::plan_apply(&e.db, &snap.id).unwrap();
    assert!(profiles::apply(&e.db, &back, &e.game, &e.backups(), true, &mut noop).unwrap().completed);
    assert!(e.game.join("mods/update/x64/dlcpacks/a1/dlc.rpf").is_file());
}

#[test]
fn profile_with_a_removed_library_mod_is_blocked_not_guessed() {
    let e = env();
    let a = make(&e, "a.zip", "Alpha", &[("update/x64/dlcpacks/a1/dlc.rpf", "A")]);
    let p = profiles::create(&e.db, "gta5-legacy", "P", "", &[a.clone()]).unwrap();
    mf_studio::mods::remove_from_library(&e.db, &a, &e.lib()).unwrap();
    let plan = profiles::plan_apply(&e.db, &p.id).unwrap();
    assert_eq!(plan.missing, vec!["Alpha".to_string()]);
    assert!(profiles::apply(&e.db, &plan, &e.game, &e.backups(), true, &mut noop).is_err());
    assert_eq!(profiles::list(&e.db, "gta5-legacy").unwrap()[0].mods[0].state, "missing");
}

#[test]
fn profile_switch_that_hits_a_conflict_stops_cleanly() {
    let e = env();
    let a = make(&e, "a.zip", "Alpha", &[("update/x64/dlcpacks/same/dlc.rpf", "A")]);
    let b = make(&e, "b.zip", "Bravo", &[("update/x64/dlcpacks/same/dlc.rpf", "B")]);
    let p = profiles::create(&e.db, "gta5-legacy", "Clash", "", &[a.clone(), b.clone()]).unwrap();
    let plan = profiles::plan_apply(&e.db, &p.id).unwrap();
    let r = profiles::apply(&e.db, &plan, &e.game, &e.backups(), true, &mut noop).unwrap();
    assert!(!r.completed);
    // The first mod installs; the second would overwrite its file, so it is refused. Nothing is half-written.
    assert_eq!(r.steps.iter().filter(|s| s.outcome == "done").count(), 1);
    let failed = r.steps.iter().find(|s| s.outcome == "failed").unwrap();
    assert!(failed.detail.contains("replace the same files"), "{}", failed.detail);
    assert!(r.message.contains("stopped part-way"));
    let f = e.game.join("mods/update/x64/dlcpacks/same/dlc.rpf");
    assert!(["A", "B"].contains(&std::fs::read_to_string(f).unwrap().as_str()));
    assert!(repair::scan(&e.db, "gta5-legacy", Some(&e.game)).unwrap().damaged == 0);
}

#[test]
fn repair_report_explains_what_to_do() {
    let e = env();
    let a = make(&e, "a.zip", "Alpha", &[("update/x64/dlcpacks/a1/dlc.rpf", "A")]);
    put_on(&e, &a);
    let clean = repair::scan(&e.db, "gta5-legacy", Some(&e.game)).unwrap();
    assert!(clean.recommendations.is_empty() && clean.mods[0].recommendation.is_empty());
    std::fs::write(e.game.join("mods/update/x64/dlcpacks/a1/dlc.rpf"), "tampered").unwrap();
    let r = repair::scan(&e.db, "gta5-legacy", Some(&e.game)).unwrap();
    assert!(r.mods[0].recommendation.contains("Repair"));
    assert!(r.recommendations.iter().any(|x| x.contains("1 mod(s)")));
}

#[test]
fn compare_shows_original_versus_modified_text_and_is_honest_without_an_original() {
    let e = env();
    // A mod replaces an existing mods-folder text file; the engine saves the original in a safety backup.
    write(&e.game.join("mods/settings.cfg"), "a=1\nb=2\nc=3\nd=4\ne=5\nf=6\ng=7\nh=8\ni=9\nj=10\nk=11\nl=12\n");
    let id = make(&e, "cfg.zip", "Config", &[("settings.cfg", "a=1\nb=2\nc=3\nd=CHANGED\ne=5\nf=6\ng=7\nh=8\ni=9\nj=10\nk=11\nl=12\nnew=9\n")]);
    let (pf, plan) = install::preflight(&e.db, &id, "gta5-legacy", &e.game).unwrap();
    assert!(pf.can_install && pf.backup_files == 1, "{:?}", pf.blockers);
    install::install(&e.db, &plan.unwrap(), &e.backups(), true, &mut noop).unwrap();
    let c = compare::compare(&e.db, &e.game, "mods/settings.cfg").unwrap();
    assert_eq!(c.verdict, "modified");
    assert_eq!(c.matches_recorded, Some(true));
    let d = c.diff.unwrap();
    assert!(d.iter().any(|l| l.kind == "del" && l.text == "d=4"));
    assert!(d.iter().any(|l| l.kind == "add" && l.text == "d=CHANGED"));
    assert!(d.iter().any(|l| l.kind == "add" && l.text == "new=9"));
    assert!(d.iter().any(|l| l.kind == "gap"), "unchanged runs are collapsed: {d:?}");
    // A file ModForge did not touch has no original, and ModForge says so rather than guessing.
    let n = compare::compare(&e.db, &e.game, "GTA5.exe").unwrap();
    assert_eq!(n.verdict, "no-original");
    assert!(n.summary.contains("no saved copy"));
    // After the mod is removed the file is back to the original.
    let (up, _) = install::plan_safe_uninstall(&e.db, &id).unwrap();
    install::uninstall(&e.db, &up, true).unwrap();
    let after = compare::compare(&e.db, &e.game, "mods/settings.cfg").unwrap();
    assert!(std::fs::read_to_string(e.game.join("mods/settings.cfg")).unwrap().contains("d=4"), "original text is back");
    let _ = after;
}

#[test]
fn compare_uses_the_users_own_file_backup_and_refuses_paths_outside_the_game() {
    let e = env();
    let f = e.game.join("notes.ini");
    write(&f, "x=1\n");
    let plan = mf_backup::plan_backup(&[f.clone()], &e.backups(), "notes", mf_backup::Kind::Backup).unwrap();
    let res = mf_backup::execute(&plan, &mut |_| {}).unwrap();
    e.db.insert_backup(&mf_studio::journal::backup_record(&res)).unwrap();
    std::fs::write(&f, "x=2\n").unwrap();
    let c = compare::compare(&e.db, &e.game, "notes.ini").unwrap();
    assert_eq!(c.verdict, "modified");
    assert!(c.original_source.contains("backup you made"));
    assert!(compare::compare(&e.db, &e.game, "../outside.txt").is_err());
}

#[test]
fn zip_listing_is_read_only_and_refuses_other_files() {
    let e = env();
    let p = e.game.join("pack.zip");
    zip_of(&p, &[("a.txt", b"hello"), ("dir/b.bin", b"0123456789")]);
    let before = std::fs::read(&p).unwrap();
    let l = mf_studio::archive::list_zip(&p).unwrap();
    assert_eq!((l.total_entries, l.total_bytes, l.truncated), (2, 15, false));
    assert_eq!(std::fs::read(&p).unwrap(), before);
    assert!(mf_studio::archive::list_zip(&e.game.join("GTA5.exe")).is_err());
    let rpf = e.game.join("x64a.rpf");
    assert!(mf_studio::archive::list_zip(&rpf).is_err(), "RPF contents are not read");
}
