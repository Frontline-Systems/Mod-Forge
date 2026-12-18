//! Tests for the file-management and installer improvements: placement suggestions, manual placement, adapters, profiles, repair advice.
use mf_db::Db;
use mf_installer::adapters::{adapter, matches_rule};
use mf_installer::import::{import_package, import_package_at};
use mf_installer::package::{inspect, Limits};
use mf_installer::{install, profiles, repair, suggest, switch};
use mf_studio::{compare, modsfolder, workspace};
use std::io::Write;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use zip::write::SimpleFileOptions;

fn noop(_: &mf_studio::Progress) {}

struct Env { _t: TempDir, root: PathBuf, db: Db, game: PathBuf, backup_dir: PathBuf }

impl Env {
    fn lib(&self) -> PathBuf { self.root.join("lib") }
    fn stage(&self) -> PathBuf { self.root.join("stage") }
    fn backups(&self) -> PathBuf { self.root.join("backups") }
    fn pkgs(&self) -> PathBuf { self.root.join("pkgs") }
    fn sw(&self, running: bool, free: Option<u64>) -> switch::Env<'_> { switch::Env { game_dir: &self.game, backup_root: &self.backup_dir, game_running: running, free_space: free } }
    fn plan(&self, profile: &str) -> profiles::ApplyPlan { switch::plan(&self.db, profile, &self.sw(false, None)).unwrap() }
    fn apply(&self, plan: &profiles::ApplyPlan) -> mf_core::Result<switch::SwitchResult> { switch::apply(&self.db, plan, &self.sw(false, None), true, &mut noop) }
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
    let backup_dir = root.join("backups");
    Env { _t: t, root, db, game: g, backup_dir }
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

    let plan = e.plan(&both.id);
    assert_eq!((plan.steps.len(), plan.unchanged), (1, 1));
    let r = e.apply(&plan).unwrap();
    assert!(r.completed, "{:?}", r);
    assert!(e.game.join("mods/update/x64/dlcpacks/b1/dlc.rpf").is_file());
    assert!(profiles::list(&e.db, "gta5-legacy").unwrap().iter().any(|p| p.id == both.id && p.active));

    let plan = e.plan(&vanilla.id);
    assert_eq!(plan.steps.len(), 2);
    assert!(switch::apply(&e.db, &plan, &e.sw(false, None), false, &mut noop).is_err(), "needs confirmation");
    let r = e.apply(&plan).unwrap();
    assert!(r.completed && r.backup_profile.is_some());
    assert!(!e.game.join("mods/update/x64/dlcpacks/a1/dlc.rpf").exists());
    // The automatic snapshot is itself a profile that brings the previous set back.
    let snap = profiles::list(&e.db, "gta5-legacy").unwrap().into_iter().find(|p| p.automatic && p.name.contains("Vanilla")).unwrap();
    assert_eq!(snap.mods.len(), 2);
    let back = e.plan(&snap.id);
    assert!(e.apply(&back).unwrap().completed);
    assert!(e.game.join("mods/update/x64/dlcpacks/a1/dlc.rpf").is_file());
}

#[test]
fn profile_with_a_removed_library_mod_is_blocked_not_guessed() {
    let e = env();
    let a = make(&e, "a.zip", "Alpha", &[("update/x64/dlcpacks/a1/dlc.rpf", "A")]);
    let p = profiles::create(&e.db, "gta5-legacy", "P", "", &[a.clone()]).unwrap();
    mf_studio::mods::remove_from_library(&e.db, &a, &e.lib()).unwrap();
    let plan = e.plan(&p.id);
    assert_eq!(plan.missing, vec!["Alpha".to_string()]);
    assert!(e.apply(&plan).is_err());
    assert_eq!(profiles::list(&e.db, "gta5-legacy").unwrap()[0].mods[0].state, "missing");
}

#[test]
fn a_set_that_conflicts_with_itself_is_refused_at_planning_and_nothing_changes() {
    let e = env();
    let a = make(&e, "a.zip", "Alpha", &[("update/x64/dlcpacks/same/dlc.rpf", "A")]);
    let b = make(&e, "b.zip", "Bravo", &[("update/x64/dlcpacks/same/dlc.rpf", "B")]);
    let p = profiles::create(&e.db, "gta5-legacy", "Clash", "", &[a.clone(), b.clone()]).unwrap();
    let plan = e.plan(&p.id);
    assert!(plan.blockers.iter().any(|b| b.contains("Dependencies and conflicts")), "{:?}", plan.blockers);
    assert!(e.apply(&plan).is_err());
    assert!(!e.game.join("mods/update/x64/dlcpacks/same/dlc.rpf").exists(), "nothing was written");
    assert!(e.db.list_profile_txns(None, false, 10).unwrap().is_empty(), "no transaction is opened for a refused plan");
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

// ---------------------------------------------------------------- transactional profile switching (simulated game folders)

fn installed(e: &Env, id: &str) -> bool { e.db.get_mod(id).unwrap().installed }

/// Two mods A and B to switch to while C is installed.
fn trio(e: &Env) -> (String, String, String, profiles::ApplyPlan, String) {
    let a = make(e, "a.zip", "Alpha", &[("update/x64/dlcpacks/a1/dlc.rpf", "A")]);
    let b = make(e, "b.zip", "Bravo", &[("update/x64/dlcpacks/b1/dlc.rpf", "B")]);
    let c = make(e, "c.zip", "Charlie", &[("update/x64/dlcpacks/c1/dlc.rpf", "C")]);
    put_on(e, &c);
    let target = profiles::create(&e.db, "gta5-legacy", "AB", "", &[a.clone(), b.clone()]).unwrap();
    let plan = e.plan(&target.id);
    (a, b, c, plan, target.id)
}

#[test]
fn switch_succeeds_verifies_and_only_then_records_the_active_profile() {
    let e = env();
    let (a, b, c, plan, pid) = trio(&e);
    assert!(plan.blockers.is_empty(), "{:?}", plan.blockers);
    assert!(plan.checks.iter().all(|c| c.ok), "{:?}", plan.checks);
    assert_eq!(e.db.get_active_profile("gta5-legacy").unwrap(), None);
    let r = e.apply(&plan).unwrap();
    assert!(r.completed && r.recovery_complete && !r.rolled_back, "{:?}", r);
    assert!(installed(&e, &a) && installed(&e, &b) && !installed(&e, &c));
    assert_eq!(e.db.get_active_profile("gta5-legacy").unwrap(), Some(pid));
    let tx = e.db.list_profile_txns(None, false, 5).unwrap();
    assert_eq!((tx.len(), tx[0].state.as_str()), (1, "committed"));
    assert_eq!(tx[0].previous_mods, vec![c]);
}

#[test]
fn a_failure_part_way_rolls_back_every_completed_change_and_verifies_it() {
    let e = env();
    let (a, b, c, plan, _pid) = trio(&e);
    // While Alpha installs, Bravo's library copy disappears, so Bravo's step fails after Alpha and the uninstall of Charlie succeeded.
    let b_lib = PathBuf::from(e.db.get_mod(&b).unwrap().library_path);
    let mut kill_b = |_: &mf_studio::Progress| { let _ = std::fs::remove_dir_all(&b_lib); };
    let r = switch::apply(&e.db, &plan, &e.sw(false, None), true, &mut kill_b).unwrap();
    assert!(!r.completed && r.rolled_back, "{:?}", r);
    assert!(r.recovery_complete, "recovery must be verified: {:?}", r.verification);
    assert!(r.steps.iter().any(|s| s.outcome == "failed") && r.steps.iter().any(|s| s.outcome == "rolled_back"));
    assert!(!installed(&e, &a) && !installed(&e, &b), "nothing from the target stays installed");
    assert!(installed(&e, &c), "the previous mod is back");
    assert!(e.game.join("mods/update/x64/dlcpacks/c1/dlc.rpf").is_file());
    assert!(!e.game.join("mods/update/x64/dlcpacks/a1/dlc.rpf").exists());
    assert_eq!(e.db.get_active_profile("gta5-legacy").unwrap(), None, "active profile is unchanged by a failed switch");
    assert_eq!(e.db.list_profile_txns(None, false, 5).unwrap()[0].state, "rolled_back");
    assert!(repair::scan(&e.db, "gta5-legacy", Some(&e.game)).unwrap().damaged == 0);
}

#[test]
fn incomplete_recovery_is_reported_as_incomplete() {
    let e = env();
    let (_a, b, c, plan, _pid) = trio(&e);
    // Bravo AND Charlie lose their library copies: the switch fails, and Charlie cannot be put back.
    let libs: Vec<PathBuf> = [&b, &c].iter().map(|i| PathBuf::from(e.db.get_mod(i).unwrap().library_path)).collect();
    let mut kill = |_: &mf_studio::Progress| { for l in &libs { let _ = std::fs::remove_dir_all(l); } };
    let r = switch::apply(&e.db, &plan, &e.sw(false, None), true, &mut kill).unwrap();
    assert!(!r.completed && !r.recovery_complete, "{:?}", r);
    assert!(r.message.contains("could NOT"), "{}", r.message);
    assert!(r.steps.iter().any(|s| s.outcome == "rollback_failed"));
    assert_eq!(e.db.list_profile_txns(None, false, 5).unwrap()[0].state, "rollback_incomplete");
    assert_eq!(e.db.get_active_profile("gta5-legacy").unwrap(), None);
}

#[test]
fn a_switch_cut_short_is_recovered_on_restart() {
    let e = env();
    let (a, _b, c, plan, pid) = trio(&e);
    // Simulate ModForge dying after it recorded the switch, removed Charlie and installed Alpha.
    let target = e.db.get_mod_profile(&pid).unwrap();
    e.db.insert_profile_txn(&mf_db::ProfileTxn { id: "t1".into(), game_id: "gta5-legacy".into(), profile_id: pid.clone(), profile_name: target.name.clone(), previous_profile_id: None,
        previous_mods: vec![c.clone()], target_mods: vec![a.clone()], state: "running".into(), steps: "[]".into(), detail: String::new(), started_at: "2026-12-18T10:00:00Z".into(), finished_at: None }).unwrap();
    let (pre, p) = install::plan_safe_uninstall(&e.db, &c).unwrap();
    assert!(pre.items.len() > 0 && p.is_empty());
    install::uninstall(&e.db, &pre, true).unwrap();
    let (pf, ip) = install::preflight(&e.db, &a, "gta5-legacy", &e.game).unwrap();
    assert!(pf.can_install);
    install::install(&e.db, &ip.unwrap(), &e.backups(), true, &mut noop).unwrap();
    assert!(installed(&e, &a) && !installed(&e, &c));
    let _ = plan;
    // "Restart".
    let game = e.game.clone();
    let rs = switch::recover_open(&e.db, &e.backups(), &|g| (g == "gta5-legacy").then(|| game.clone())).unwrap();
    assert_eq!(rs.len(), 1);
    assert!(rs[0].complete, "{}", rs[0].detail);
    assert!(installed(&e, &c) && !installed(&e, &a));
    assert_eq!(e.db.list_profile_txns(None, false, 5).unwrap()[0].state, "rolled_back");
    assert!(e.db.list_profile_txns(None, true, 5).unwrap().is_empty());
    // Recovering again does nothing.
    assert!(switch::recover_open(&e.db, &e.backups(), &|_| None).unwrap().is_empty());
}

#[test]
fn insufficient_disk_space_blocks_before_any_change() {
    let e = env();
    let (a, _b, c, _plan, pid) = trio(&e);
    let plan = switch::plan(&e.db, &pid, &e.sw(false, Some(10))).unwrap();
    assert!(plan.blockers.iter().any(|b| b.contains("Enough disk space")), "{:?}", plan.blockers);
    assert!(switch::apply(&e.db, &plan, &e.sw(false, Some(10)), true, &mut noop).is_err());
    assert!(installed(&e, &c) && !installed(&e, &a));
    assert!(e.db.list_profile_txns(None, false, 5).unwrap().is_empty());
}

#[test]
fn permission_failure_blocks_before_any_change() {
    let e = env();
    let (a, _b, c, _plan, pid) = trio(&e);
    // The backup location is "inside" a regular file, so it can never be written, even by an administrator.
    let blocker = e.root.join("not-a-folder");
    std::fs::write(&blocker, "x").unwrap();
    let bad = blocker.join("backups");
    let env_bad = switch::Env { game_dir: &e.game, backup_root: &bad, game_running: false, free_space: None };
    let plan = switch::plan(&e.db, &pid, &env_bad).unwrap();
    assert!(plan.blockers.iter().any(|b| b.contains("backup location")), "{:?}", plan.blockers);
    assert!(switch::apply(&e.db, &plan, &env_bad, true, &mut noop).is_err());
    assert!(installed(&e, &c) && !installed(&e, &a));
}

#[test]
fn switching_is_blocked_while_the_game_is_running() {
    let e = env();
    let (a, _b, c, _plan, pid) = trio(&e);
    let plan = switch::plan(&e.db, &pid, &e.sw(true, None)).unwrap();
    assert!(plan.blockers.iter().any(|b| b.contains("running")), "{:?}", plan.blockers);
    assert!(switch::apply(&e.db, &plan, &e.sw(true, None), true, &mut noop).is_err());
    // A plan made while the game was closed is re-checked when it runs.
    let ok_plan = e.plan(&pid);
    assert!(switch::apply(&e.db, &ok_plan, &e.sw(true, None), true, &mut noop).is_err());
    assert!(installed(&e, &c) && !installed(&e, &a));
}

fn zip_with_manifest(e: &Env, file: &str, name: &str, requires: &str, files: &[(&str, &str)]) -> String {
    let m = format!(r#"{{"name":"{name}","version":"1.0","requires":[{{"name":"{requires}"}}]}}"#);
    let mut entries: Vec<(&str, &[u8])> = vec![("modforge.json", m.as_bytes())];
    for (n, c) in files { entries.push((n, c.as_bytes())); }
    let p = e.pkgs().join(file);
    zip_of(&p, &entries);
    import_package(&e.db, &p, "gta5-legacy", &e.lib(), &e.stage(), &Limits::default(), &mut noop).unwrap().record.id
}

#[test]
fn a_mod_that_a_remaining_mod_needs_cannot_be_removed_by_a_switch() {
    let e = env();
    let base = make(&e, "base.zip", "Base", &[("update/x64/dlcpacks/base/dlc.rpf", "B")]);
    let needs = zip_with_manifest(&e, "needs.zip", "Needs", "Base", &[("update/x64/dlcpacks/n/dlc.rpf", "N")]);
    put_on(&e, &base); put_on(&e, &needs);
    let only_needs = profiles::create(&e.db, "gta5-legacy", "OnlyNeeds", "", &[needs.clone()]).unwrap();
    let plan = e.plan(&only_needs.id);
    assert!(plan.blockers.iter().any(|b| b.contains("Base") && b.contains("needs")), "{:?}", plan.blockers);
    assert!(installed(&e, &base) && installed(&e, &needs));
}

// ---------------------------------------------------------------- workspace management (simulated game folders)

fn ws(e: &Env) -> workspace::Report { workspace::inspect(&e.db, "gta5-legacy", &e.game, &mut noop).unwrap() }

#[test]
fn workspace_is_detected_validated_measured_and_compared_with_the_recorded_originals() {
    let e = env();
    let r = ws(&e);
    assert!(r.exists && r.valid, "{:?}", r.structure);
    assert!(r.managed_files >= 2 && r.ok == r.managed_files && r.modified == 0 && r.missing == 0);
    assert_eq!(r.disk_bytes, r.managed_bytes);
    assert!(r.free_space.is_some());
    // Damage one file, delete another, add an unrelated one.
    std::fs::write(e.game.join("mods/x64a.rpf"), "tampered").unwrap();
    std::fs::remove_file(e.game.join("mods/update/update.rpf")).unwrap();
    write(&e.game.join("mods/my-notes.txt"), "mine");
    let r = ws(&e);
    assert_eq!((r.modified, r.missing, r.other_files), (1, 1, 1));
    assert!(r.files.iter().find(|f| f.rel == "x64a.rpf").unwrap().state == "modified");
    assert!(r.files.iter().all(|f| f.state == "ok" || f.repairable), "originals are untouched, so both can be repaired");
    // A workspace that does not exist yet is reported as such, with an honest estimate for creating it.
    let fresh = tempfile::tempdir().unwrap();
    let g = mf_core::safety::canonical(fresh.path()).unwrap().join("GTAV");
    for (p, c) in [("GTA5.exe", "e"), ("PlayGTAV.exe", "l"), ("update/update.rpf", "u"), ("x64a.rpf", "xxxx")] { write(&g.join(p), c); }
    let r = workspace::inspect(&e.db, "gta5-legacy", &g, &mut noop).unwrap();
    assert!(!r.exists && !r.valid && r.managed_files == 0);
    let est = workspace::estimate("gta5-legacy", &g).unwrap();
    assert!(est.files_to_copy >= 2 && est.required_bytes >= 5 && est.enough);
}

#[test]
fn a_single_workspace_file_is_repaired_from_its_original_and_the_users_version_is_kept() {
    let e = env();
    std::fs::write(e.game.join("mods/x64a.rpf"), "tampered").unwrap();
    assert!(workspace::repair_file(&e.db, "gta5-legacy", &e.game, "x64a.rpf", false).is_err(), "needs confirmation");
    workspace::repair_file(&e.db, "gta5-legacy", &e.game, "x64a.rpf", true).unwrap();
    assert_eq!(std::fs::read_to_string(e.game.join("mods/x64a.rpf")).unwrap(), "x");
    assert_eq!(std::fs::read_to_string(e.game.join("mods/x64a.rpf.modforge-replaced")).unwrap(), "tampered");
    assert_eq!(ws(&e).modified, 0);
    // If the game's original changed since (a game update), the file is not "repaired" from something that no longer matches.
    std::fs::write(e.game.join("mods/x64a.rpf"), "tampered2").unwrap();
    std::fs::write(e.game.join("x64a.rpf"), "UPDATED").unwrap();
    let err = workspace::repair_file(&e.db, "gta5-legacy", &e.game, "x64a.rpf", true).unwrap_err().to_string();
    assert!(err.contains("changed since it was copied"), "{err}");
    assert_eq!(std::fs::read_to_string(e.game.join("mods/x64a.rpf")).unwrap(), "tampered2", "nothing was touched");
    assert!(!ws(&e).files.iter().find(|f| f.rel == "x64a.rpf").unwrap().repairable);
    // Unknown files are refused.
    assert!(workspace::repair_file(&e.db, "gta5-legacy", &e.game, "../GTA5.exe", true).is_err());
}

#[test]
fn workspace_backup_and_restore_whole_and_single_file() {
    let e = env();
    write(&e.game.join("mods/my-notes.txt"), "mine");
    let whole = workspace::backup(&e.game, &e.backups(), None, &mut noop).unwrap();
    assert!(whole.verified && whole.file_count >= 3);
    let one = workspace::backup(&e.game, &e.backups(), Some(&["x64a.rpf".to_string()]), &mut noop).unwrap();
    assert_eq!(one.file_count, 1);
    assert!(workspace::backup(&e.game, &e.backups(), Some(&["missing.rpf".to_string()]), &mut noop).is_err());
    assert!(workspace::backup(&e.game, &e.backups(), Some(&["../GTA5.exe".to_string()]), &mut noop).is_err());
    // Damage, then restore the whole backup.
    std::fs::write(e.game.join("mods/x64a.rpf"), "tampered").unwrap();
    std::fs::remove_file(e.game.join("mods/my-notes.txt")).unwrap();
    let r = workspace::restore(&e.game, &whole.dest_dir, &e.root.join("safety"), true, &mut noop).unwrap();
    assert!(r.restored >= 2);
    assert_eq!(std::fs::read_to_string(e.game.join("mods/x64a.rpf")).unwrap(), "x");
    assert_eq!(std::fs::read_to_string(e.game.join("mods/my-notes.txt")).unwrap(), "mine");
    assert!(r.safety_backup.is_some(), "what was replaced was saved first");
    // A backup of something else is refused.
    let other = e.root.join("elsewhere"); write(&other.join("f.txt"), "f");
    let foreign = mf_backup::execute(&mf_backup::plan_backup(&[other], &e.backups(), "foreign", mf_backup::Kind::Backup).unwrap(), &mut |_| {}).unwrap();
    assert!(workspace::restore(&e.game, &foreign.dest_dir, &e.root.join("safety"), true, &mut noop).is_err());
    // A damaged backup is refused rather than half-restored.
    let data = whole.dest_dir.join(mf_backup::DATA_DIR);
    let victim = walkdir::WalkDir::new(&data).into_iter().flatten().find(|x| x.file_type().is_file()).unwrap();
    std::fs::write(victim.path(), "corrupt!!").unwrap();
    std::fs::write(e.game.join("mods/x64a.rpf"), "tampered-again").unwrap();
    assert!(workspace::restore(&e.game, &whole.dest_dir, &e.root.join("safety"), true, &mut noop).is_err());
    assert_eq!(std::fs::read_to_string(e.game.join("mods/x64a.rpf")).unwrap(), "tampered-again");
}

#[test]
fn removing_the_workspace_keeps_unrelated_and_changed_files_unless_told_otherwise() {
    let e = env();
    write(&e.game.join("mods/my-notes.txt"), "mine");
    write(&e.game.join("mods/plugins/user.asi"), "asi");
    std::fs::write(e.game.join("mods/x64a.rpf"), "I edited this").unwrap();
    let plan = workspace::plan_remove(&e.db, "gta5-legacy", &e.game).unwrap();
    assert!(plan.blockers.is_empty() && plan.changed == vec!["x64a.rpf".to_string()] && plan.other_files == 2);
    assert!(workspace::remove(&e.db, "gta5-legacy", &e.game, &e.backups(), false, false, &mut noop).is_err(), "needs confirmation");
    let r = workspace::remove(&e.db, "gta5-legacy", &e.game, &e.backups(), false, true, &mut noop).unwrap();
    assert!(r.removed >= 1 && r.kept_changed == 1 && r.backup.is_none(), "unchanged files are recoverable from the originals");
    assert_eq!(std::fs::read_to_string(e.game.join("mods/x64a.rpf")).unwrap(), "I edited this");
    assert_eq!(std::fs::read_to_string(e.game.join("mods/my-notes.txt")).unwrap(), "mine");
    assert!(e.game.join("mods/plugins/user.asi").is_file());
    assert!(!e.game.join("mods/update/update.rpf").exists());
    // The game's own originals are never touched.
    assert_eq!(std::fs::read_to_string(e.game.join("update/update.rpf")).unwrap(), "u");
    // Removing the changed file too backs it up (verified) first.
    let r = workspace::remove(&e.db, "gta5-legacy", &e.game, &e.backups(), true, true, &mut noop).unwrap();
    let b = r.backup.expect("the changed file was backed up first");
    assert!(b.verified && b.file_count == 1);
    assert!(!e.game.join("mods/x64a.rpf").exists() && e.game.join("mods/my-notes.txt").is_file());
}

#[test]
fn workspace_removal_is_refused_while_mods_are_installed() {
    let e = env();
    let a = make(&e, "a.zip", "Alpha", &[("update/x64/dlcpacks/a1/dlc.rpf", "A")]);
    put_on(&e, &a);
    let plan = workspace::plan_remove(&e.db, "gta5-legacy", &e.game).unwrap();
    assert!(plan.blockers.iter().any(|b| b.contains("Alpha")));
    assert!(workspace::remove(&e.db, "gta5-legacy", &e.game, &e.backups(), true, true, &mut noop).is_err());
    assert!(e.game.join("mods/update/x64/dlcpacks/a1/dlc.rpf").is_file());
}

#[test]
fn workspace_reset_rebuilds_pristine_files_and_keeps_unrelated_ones() {
    let e = env();
    write(&e.game.join("mods/my-notes.txt"), "mine");
    std::fs::write(e.game.join("mods/x64a.rpf"), "broken").unwrap();
    std::fs::remove_file(e.game.join("mods/update/update.rpf")).unwrap();
    let (r, x) = workspace::reset(&e.db, "gta5-legacy", &e.game, &e.backups(), true, true, &mut noop).unwrap();
    assert!(r.backup.is_some() && x.verified);
    let after = ws(&e);
    assert!(after.ok == after.managed_files && after.modified == 0 && after.missing == 0, "{after:?}");
    assert_eq!(std::fs::read_to_string(e.game.join("mods/x64a.rpf")).unwrap(), "x");
    assert_eq!(std::fs::read_to_string(e.game.join("mods/my-notes.txt")).unwrap(), "mine");
}
