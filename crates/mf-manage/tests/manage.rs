use mf_db::Db;
use mf_games::{Candidate, Origin, StaticLocator};
use mf_installer::{import::import_package, install, package::Limits};
use mf_manage::{launch, prelaunch, scan, settings};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn noop(_: &mf_studio::Progress) {}
fn write(p: &Path, s: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, s).unwrap();
}
fn legacy(root: &Path, name: &str) -> PathBuf {
    let g = root.join(name);
    for f in ["GTA5.exe", "PlayGTAV.exe", "x64a.rpf", "x64b.rpf"] {
        write(&g.join(f), f);
    }
    write(&g.join("update/update.rpf"), "u");
    g
}
fn enhanced(root: &Path, name: &str) -> PathBuf {
    let g = root.join(name);
    for f in ["GTA5_Enhanced.exe", "PlayGTAV.exe", "x64a.rpf"] {
        write(&g.join(f), f);
    }
    g
}
struct Env { _t: TempDir, root: PathBuf, db: Db }
fn env() -> Env {
    let t = tempfile::tempdir().unwrap();
    let root = mf_core::safety::canonical(t.path()).unwrap();
    Env { _t: t, root, db: Db::open_in_memory().unwrap() }
}
fn snapshot(dir: &Path) -> Vec<(String, u64)> {
    let mut v: Vec<_> = walkdir::WalkDir::new(dir).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| (e.path().to_string_lossy().into_owned(), e.metadata().unwrap().len())).collect();
    v.sort();
    v
}
fn locator(dirs: &[&Path], origin: Origin) -> StaticLocator {
    StaticLocator { direct: dirs.iter().map(|d| Candidate { path: d.to_path_buf(), origin }).collect(), roots: vec![] }
}

// ------------------------------------------------------------ scanning / adding

#[test]
fn scan_preview_finds_games_adds_nothing_and_changes_no_files() {
    let e = env();
    let l = legacy(&e.root, "Steam/GTAV");
    let n = enhanced(&e.root, "Epic/GTAVEnhanced");
    let before = snapshot(&e.root);
    let found = scan::preview(&e.db, &locator(&[&l, &n], Origin::Steam)).unwrap();
    assert_eq!(found.len(), 2);
    assert!(found.iter().any(|d| d.game_id == "gta5-legacy") && found.iter().any(|d| d.game_id == "gta5-enhanced"));
    assert!(found.iter().all(|d| !d.already_added));
    assert!(e.db.list_installations().unwrap().is_empty(), "nothing added by scanning");
    assert_eq!(snapshot(&e.root), before, "scanning never writes");
}

#[test]
fn selected_discoveries_are_added_once_and_duplicates_flagged() {
    let e = env();
    let l = legacy(&e.root, "GTAV");
    let loc = locator(&[&l], Origin::Rockstar);
    let found = scan::preview(&e.db, &loc).unwrap();
    let items: Vec<_> = found.iter().map(|d| (d.game_id.clone(), d.path.clone(), d.origin.clone())).collect();
    assert_eq!(scan::add_selected(&e.db, &items).unwrap().len(), 1);
    assert_eq!(scan::add_selected(&e.db, &items).unwrap().len(), 0, "second add is a no-op");
    assert_eq!(e.db.list_installations().unwrap().len(), 1);
    assert!(scan::preview(&e.db, &loc).unwrap()[0].already_added);
    // A path spelled differently is still the same installation.
    let alt = format!("{}/./GTAV", l.parent().unwrap().display());
    assert!(scan::add_manual(&e.db, "gta5-legacy", &alt).is_err() || e.db.list_installations().unwrap().len() == 1);
}

#[test]
fn legacy_and_enhanced_are_never_confused() {
    let e = env();
    let n = enhanced(&e.root, "Enh");
    let l = legacy(&e.root, "Leg");
    let id = scan::identify(&e.db, &n.to_string_lossy()).unwrap();
    assert_eq!(id.matches.iter().map(|m| m.0.as_str()).collect::<Vec<_>>(), vec!["gta5-enhanced"]);
    let id = scan::identify(&e.db, &l.to_string_lossy()).unwrap();
    assert_eq!(id.matches.iter().map(|m| m.0.as_str()).collect::<Vec<_>>(), vec!["gta5-legacy"]);
    // A folder holding both executables is not Legacy.
    write(&l.join("GTA5_Enhanced.exe"), "x");
    assert!(scan::add_manual(&e.db, "gta5-legacy", &l.to_string_lossy()).is_err());
    // Adding Enhanced as Legacy is refused.
    assert!(scan::add_manual(&e.db, "gta5-legacy", &n.to_string_lossy()).is_err());
    assert!(scan::add_manual(&e.db, "gta5-enhanced", &n.to_string_lossy()).is_ok());
}

#[test]
fn manual_add_rejects_invalid_and_name_lookalike_folders() {
    let e = env();
    let fake = e.root.join("Grand Theft Auto V");
    write(&fake.join("readme.txt"), "not a game");
    let err = scan::add_manual(&e.db, "gta5-legacy", &fake.to_string_lossy()).unwrap_err();
    assert!(err.to_string().contains("GTA5.exe"), "{err}");
    assert!(scan::identify(&e.db, &fake.to_string_lossy()).unwrap().matches.is_empty());
    assert!(scan::add_manual(&e.db, "gta5-legacy", &e.root.join("missing").to_string_lossy()).is_err());
    assert!(scan::add_manual(&e.db, "gta5-legacy", "relative/path").is_err());
    assert!(e.db.list_installations().unwrap().is_empty());
}

// ------------------------------------------------------------ locate folder

#[test]
fn locate_folder_updates_record_without_touching_files() {
    let e = env();
    let old = legacy(&e.root, "Old");
    let new = legacy(&e.root, "New");
    let inst = scan::add_manual(&e.db, "gta5-legacy", &old.to_string_lossy()).unwrap();
    let before = snapshot(&e.root);
    let moved = scan::relocate(&e.db, inst.id, &new.to_string_lossy()).unwrap();
    assert!(moved.path.ends_with("New") && moved.validated && moved.source == "manual");
    assert_eq!(snapshot(&e.root), before);
    assert_eq!(e.db.list_installations().unwrap().len(), 1);
}

#[test]
fn locate_folder_refuses_wrong_edition_invalid_duplicate_and_same_folder() {
    let e = env();
    let a = legacy(&e.root, "A");
    let b = legacy(&e.root, "B");
    let n = enhanced(&e.root, "Enh");
    let ia = scan::add_manual(&e.db, "gta5-legacy", &a.to_string_lossy()).unwrap();
    let _ib = scan::add_manual(&e.db, "gta5-legacy", &b.to_string_lossy()).unwrap();
    let err = scan::relocate(&e.db, ia.id, &n.to_string_lossy()).unwrap_err().to_string();
    assert!(err.contains("Enhanced"), "{err}");
    let junk = e.root.join("junk");
    write(&junk.join("a.txt"), "a");
    assert!(scan::relocate(&e.db, ia.id, &junk.to_string_lossy()).is_err());
    assert!(scan::relocate(&e.db, ia.id, &b.to_string_lossy()).unwrap_err().to_string().contains("already"));
    assert!(scan::relocate(&e.db, ia.id, &a.to_string_lossy()).is_err());
    assert!(e.db.get_installation(ia.id).unwrap().path.ends_with("A"));
}

#[test]
fn locate_folder_is_blocked_while_mods_are_installed_there() {
    let e = env();
    let old = legacy(&e.root, "Old");
    let new = legacy(&e.root, "New");
    let inst = scan::add_manual(&e.db, "gta5-legacy", &old.to_string_lossy()).unwrap();
    let plan = mf_studio::modsfolder::plan("gta5-legacy", &old).unwrap();
    mf_studio::modsfolder::execute(&e.db, &plan, true, &mut noop).unwrap();
    let m = install_test_mod(&e, &old);
    assert_eq!(scan::installed_mod_count(&e.db, &inst).unwrap(), 1);
    let err = scan::relocate(&e.db, inst.id, &new.to_string_lossy()).unwrap_err();
    assert!(err.to_string().contains("installed mod"), "{err}");
    assert!(e.db.get_installation(inst.id).unwrap().path.ends_with("Old"));
    let _ = m;
}

fn install_test_mod(e: &Env, game: &Path) -> String {
    use std::io::Write;
    let zp = e.root.join("pkg.zip");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&zp).unwrap());
    z.start_file("modforge.json", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(br#"{"name":"Test","version":"1"}"#).unwrap();
    z.start_file("scripts/a.txt", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(b"a").unwrap();
    z.finish().unwrap();
    let r = import_package(&e.db, &zp, "gta5-legacy", &e.root.join("lib"), &e.root.join("stage"), &Limits::default(), &mut noop).unwrap();
    let (pf, plan) = install::preflight(&e.db, &r.record.id, "gta5-legacy", game).unwrap();
    assert!(pf.can_install, "{:?}", pf.blockers);
    install::install(&e.db, &plan.unwrap(), &e.root.join("backups"), true, &mut noop).unwrap();
    r.record.id
}

// ------------------------------------------------------------ graphics settings

const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<Settings>
  <graphics>
    <TextureQuality value="2" />
    <ShadowQuality value="3" />
    <MSAA value="4" />
    <AnisotropicFiltering value="8" />
    <CityDensity value="1.000000" />
  </graphics>
  <video>
    <ScreenWidth value="1920" />
    <ScreenHeight value="1080" />
    <RefreshRate value="60" />
    <VSync value="1" />
    <Windowed value="2" />
  </video>
</Settings>
"#;

fn with_settings(e: &Env) -> (mf_db::Installation, PathBuf, PathBuf) {
    let g = legacy(&e.root, "G");
    let inst = scan::add_manual(&e.db, "gta5-legacy", &g.to_string_lossy()).unwrap();
    let docs = e.root.join("Documents");
    let f = settings::candidates(&settings::gta5_legacy(), &docs).remove(0);
    write(&f, XML);
    (inst, f, e.root.join("backups"))
}

#[test]
fn settings_show_real_stored_values_and_only_what_is_in_the_file() {
    let a = settings::gta5_legacy();
    let v = settings::read_view(&a, XML);
    let get = |id: &str| v.iter().find(|s| s.id == id).unwrap();
    assert_eq!(get("width").value.as_deref(), Some("1920"));
    assert_eq!(get("msaa").value.as_deref(), Some("4"));
    assert!(get("width").editable);
    assert!(get("texture").editable && get("texture").labels == ["Normal", "High", "Very High"]);
    assert_eq!(get("dof").presence, "not-in-file", "settings missing from the file are never invented");
    // Remove an element: it is reported as not in the file, never invented.
    let missing = XML.replace("<RefreshRate value=\"60\" />", "");
    let v = settings::read_view(&a, &missing);
    let r = v.iter().find(|s| s.id == "refresh").unwrap();
    assert_eq!((r.value.clone(), r.presence, r.editable), (None, "not-in-file", false));
    assert!(settings::adapter_for("gta5-enhanced").is_none());
    assert!(settings::unavailable_reason("gta5-enhanced").starts_with("Research required"));
}

#[test]
fn settings_values_are_validated() {
    let e = env();
    let (inst, f, _) = with_settings(&e);
    let a = settings::gta5_legacy();
    for (id, val) in [("width", "99999"), ("width", "abc"), ("msaa", "3"), ("aniso", "3"), ("density", "1.5"), ("vsync", "9"), ("texture", "3"), ("shadow", "4"), ("fxaa", "1"), ("nonsense", "1")] {
        assert!(settings::plan(&inst, &a, &f, &[(id.into(), val.into())]).is_err(), "{id}={val} should be refused");
    }
    assert!(settings::plan(&inst, &a, &f, &[("width".into(), "1920".into())]).is_err(), "no-op is refused");
    let p = settings::plan(&inst, &a, &f, &[("width".into(), "2560".into()), ("height".into(), "1440".into())]).unwrap();
    assert_eq!(p.changes.len(), 2);
    assert_eq!(std::fs::read_to_string(&f).unwrap(), XML, "planning changes nothing");
}

#[test]
fn settings_apply_backs_up_changes_only_requested_values_and_restores() {
    let e = env();
    let (inst, f, backups) = with_settings(&e);
    let a = settings::gta5_legacy();
    let p = settings::plan(&inst, &a, &f, &[("width".into(), "2560".into()), ("msaa".into(), "8".into())]).unwrap();
    assert!(settings::apply(&e.db, &a, &p, &backups, false, &mut noop).is_err(), "needs confirmation");
    settings::apply(&e.db, &a, &p, &backups, true, &mut noop).unwrap();
    let now = std::fs::read_to_string(&f).unwrap();
    assert_eq!(now, XML.replace("1920", "2560").replace("<MSAA value=\"4\"", "<MSAA value=\"8\""));
    assert!(!f.with_extension("xml.modforge-part").exists());
    let backs = e.db.list_backups().unwrap();
    assert!(backs.iter().any(|b| b.label.contains("pre-settings") && b.verified));
    let ch = e.db.list_settings_changes(inst.id, 10).unwrap();
    assert_eq!((ch[0].kind.as_str(), ch[0].outcome.as_str()), ("apply", "succeeded"));
    // Restore previous settings.
    settings::restore_change(&e.db, &inst, &ch[0].id, &backups, true).unwrap();
    assert_eq!(std::fs::read_to_string(&f).unwrap(), XML);
    assert!(settings::restore_change(&e.db, &inst, &ch[0].id, &backups, true).is_err(), "only once");
}

#[test]
fn settings_apply_refuses_when_the_file_changed_after_preview() {
    let e = env();
    let (inst, f, backups) = with_settings(&e);
    let a = settings::gta5_legacy();
    let p = settings::plan(&inst, &a, &f, &[("width".into(), "2560".into())]).unwrap();
    write(&f, &XML.replace("1080", "900"));
    let err = settings::apply(&e.db, &a, &p, &backups, true, &mut noop).unwrap_err();
    assert!(err.to_string().contains("changed since the preview"));
    assert!(std::fs::read_to_string(&f).unwrap().contains("900"));
}

// ------------------------------------------------------------ launch

#[test]
fn launch_validation_allows_only_known_exes_and_arguments() {
    let e = env();
    let g = legacy(&e.root, "G");
    write(&g.join("evil.exe"), "x");
    assert!(launch::validate("gta5-legacy", &g, "PlayGTAV.exe", &[]).is_ok());
    assert!(launch::validate("gta5-legacy", &g, "evil.exe", &[]).is_err());
    assert!(launch::validate("gta5-legacy", &g, "../GTA5.exe", &[]).is_err());
    assert!(launch::validate("gta5-legacy", &g, "GTA5_Enhanced.exe", &[]).is_err(), "Enhanced exe is not a Legacy option");
    assert!(launch::validate("gta5-legacy", &g, "PlayGTAV.exe", &["-safemode".into()]).is_ok());
    for bad in ["-safemode & calc", "; rm -rf", "-foo", "--config=x", "\"-safemode\""] {
        assert!(launch::validate("gta5-legacy", &g, "PlayGTAV.exe", &[bad.into()]).is_err(), "{bad}");
    }
    assert!(launch::validate("gta5-enhanced", &g, "PlayGTAV.exe", &["-safemode".into()]).is_err(), "Legacy arguments are not applied to Enhanced");
    assert!(launch::validate("gta5-legacy", &g, "x.exe", &[]).is_err());
    assert!(launch::validate("gta5-legacy", &e.root.join("none"), "PlayGTAV.exe", &[]).is_err());
}

#[test]
fn launch_settings_are_saved_and_validated() {
    let e = env();
    let g = legacy(&e.root, "G");
    let inst = scan::add_manual(&e.db, "gta5-legacy", &g.to_string_lossy()).unwrap();
    let c = launch::config(&e.db, &inst).unwrap();
    assert_eq!((c.exe.as_str(), c.saved), ("PlayGTAV.exe", false));
    assert!(launch::save(&e.db, &inst, "GTA5.exe", &["-safemode".into(), "-safemode".into()], true).is_ok());
    let c = launch::config(&e.db, &inst).unwrap();
    assert_eq!((c.exe.as_str(), c.args.len(), c.block_on_failed, c.saved), ("GTA5.exe", 1, true, true));
    assert!(launch::save(&e.db, &inst, "cmd.exe", &[], false).is_err());
    assert!(launch::save(&e.db, &inst, "GTA5.exe", &["-x".into()], false).is_err());
}

#[cfg(unix)]
#[test]
fn launch_records_what_the_os_reports() {
    use std::os::unix::fs::PermissionsExt;
    let e = env();
    let g = legacy(&e.root, "G");
    let inst = scan::add_manual(&e.db, "gta5-legacy", &g.to_string_lossy()).unwrap();
    // A harmless real executable stands in for the game.
    std::fs::copy("/bin/true", g.join("PlayGTAV.exe")).unwrap();
    std::fs::set_permissions(g.join("PlayGTAV.exe"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let r = launch::launch(&e.db, &inst).unwrap();
    assert!(r.pid > 0 && r.message.contains("does not track"));
    let log = e.db.list_launch_log(inst.id, 5).unwrap();
    assert_eq!((log[0].outcome.as_str(), log[0].pid.is_some()), ("started", true));
    // A file the OS cannot execute is reported as failed, not as started.
    std::fs::set_permissions(g.join("PlayGTAV.exe"), std::fs::Permissions::from_mode(0o644)).unwrap();
    assert!(launch::launch(&e.db, &inst).is_err());
    assert_eq!(e.db.list_launch_log(inst.id, 5).unwrap()[0].outcome, "failed");
    // A missing executable is refused before anything runs.
    std::fs::remove_file(g.join("PlayGTAV.exe")).unwrap();
    std::fs::remove_file(g.join("GTA5.exe")).unwrap();
    assert!(launch::launch(&e.db, &inst).is_err());
}

// ------------------------------------------------------------ pre-launch

fn status(r: &prelaunch::Report, id: &str) -> prelaunch::Status {
    r.items.iter().find(|i| i.id == id).unwrap().status
}

#[test]
fn prelaunch_is_honest_about_what_it_cannot_check() {
    use prelaunch::Status::*;
    let e = env();
    let g = legacy(&e.root, "G");
    let inst = scan::add_manual(&e.db, "gta5-legacy", &g.to_string_lossy()).unwrap();
    let r = prelaunch::run(&e.db, &inst, Some(true), false).unwrap();
    assert_eq!(status(&r, "path"), Passed);
    assert_eq!(status(&r, "exe"), Passed);
    assert_eq!(status(&r, "integrity"), NotChecked, "never claims integrity was verified");
    assert_eq!(status(&r, "known"), NotChecked);
    assert_eq!(status(&r, "backup"), Unknown);
    assert!(r.can_continue);
    assert_eq!(status(&prelaunch::run(&e.db, &inst, Some(false), false).unwrap(), "config"), Unknown);
    assert_eq!(status(&prelaunch::run(&e.db, &inst, None, false).unwrap(), "config"), NotChecked);
    let r = prelaunch::run(&e.db, &inst, Some(true), true).unwrap();
    assert_eq!(status(&r, "config"), Warning);
    assert!(r.can_continue, "harmless warnings do not block");
}

#[test]
fn prelaunch_fails_for_missing_folder_or_exe_and_cannot_continue() {
    let e = env();
    let g = legacy(&e.root, "G");
    let inst = scan::add_manual(&e.db, "gta5-legacy", &g.to_string_lossy()).unwrap();
    std::fs::remove_file(g.join("PlayGTAV.exe")).unwrap();
    std::fs::remove_file(g.join("GTA5.exe")).unwrap();
    let r = prelaunch::run(&e.db, &inst, None, false).unwrap();
    assert_eq!(status(&r, "exe"), prelaunch::Status::Failed);
    assert_eq!(status(&r, "path"), prelaunch::Status::Failed, "GTA5.exe is required to validate");
    assert!(!r.can_continue && r.block_reason.is_some());
}

#[test]
fn prelaunch_reports_damaged_mods_and_blocks_on_failed_only_when_configured() {
    use prelaunch::Status::*;
    let e = env();
    let g = legacy(&e.root, "G");
    let inst = scan::add_manual(&e.db, "gta5-legacy", &g.to_string_lossy()).unwrap();
    let plan = mf_studio::modsfolder::plan("gta5-legacy", &g).unwrap();
    mf_studio::modsfolder::execute(&e.db, &plan, true, &mut noop).unwrap();
    install_test_mod(&e, &g);
    let r = prelaunch::run(&e.db, &inst, Some(true), false).unwrap();
    assert_eq!(status(&r, "mods"), Passed);
    assert_eq!(status(&r, "backup"), Warning, "mods installed but no backup of the game folder");
    std::fs::remove_file(g.join("mods/scripts/a.txt")).unwrap();
    let r = prelaunch::run(&e.db, &inst, Some(true), false).unwrap();
    assert_eq!(status(&r, "mods"), Warning);
    assert!(r.can_continue);
    // An unfinished operation is a failed item. It only blocks when the user opted in.
    let op = mf_studio::journal::begin(&e.db, "mod_install", "gta5-legacy", "Install X").unwrap();
    let _ = op;
    mf_studio::mods::flag_interrupted(&e.db).unwrap();
    let r = prelaunch::run(&e.db, &inst, Some(true), false).unwrap();
    assert_eq!(status(&r, "ops"), Failed);
    assert!(r.can_continue);
    launch::save(&e.db, &inst, "PlayGTAV.exe", &[], true).unwrap();
    let r = prelaunch::run(&e.db, &inst, Some(true), false).unwrap();
    assert!(!r.can_continue);
}

#[test]
fn mod_counts_come_from_real_records() {
    let e = env();
    let g = legacy(&e.root, "G");
    let inst = scan::add_manual(&e.db, "gta5-legacy", &g.to_string_lossy()).unwrap();
    assert_eq!(scan::installed_mod_count(&e.db, &inst).unwrap(), 0);
    let plan = mf_studio::modsfolder::plan("gta5-legacy", &g).unwrap();
    mf_studio::modsfolder::execute(&e.db, &plan, true, &mut noop).unwrap();
    install_test_mod(&e, &g);
    assert_eq!(scan::installed_mod_count(&e.db, &inst).unwrap(), 1);
}

#[test]
fn finds_cached_steam_art_flat_and_nested_and_ignores_missing() {
    use mf_manage::art::{steam_app_id, steam_art, steam_art_named, steam_roots};
    let t = tempfile::tempdir().unwrap();
    let steam = t.path().join("Steam");
    let game = steam.join("steamapps").join("common").join("Grand Theft Auto V");
    std::fs::create_dir_all(&game).unwrap();
    let roots = steam_roots(&game, &[]);
    assert!(roots.contains(&steam));
    assert!(steam_art(&roots, 271590).is_none());
    let nested = steam.join("appcache/librarycache/271590/abc123");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::write(nested.join("header.jpg"), b"\xFF\xD8\xFFdata").unwrap();
    assert_eq!(steam_art(&roots, 271590), Some(nested.join("header.jpg")));
    let flat = steam.join("appcache/librarycache/271590");
    std::fs::write(flat.join("library_hero.jpg"), b"\xFF\xD8\xFFdata").unwrap();
    assert_eq!(steam_art(&roots, 271590), Some(flat.join("library_hero.jpg")));
    assert_eq!(steam_art_named(&roots, 271590, &["header.jpg"]), Some(nested.join("header.jpg")));
    assert_eq!(steam_art_named(&roots, 271590, &["logo.png"]), None);
    assert_eq!(steam_app_id("rdr2"), Some(1174180));
    assert_eq!(steam_app_id("fivem"), None);
}

#[test]
fn fivem_uses_its_own_file_and_booleans_are_checked() {
    let a = settings::fivem();
    assert_eq!(a.base, settings::Base::AppData);
    assert!(settings::candidates(&a, std::path::Path::new("/r")).remove(0).ends_with("CitizenFX/gta5_settings.xml"));
    let xml = "<Settings><graphics><FXAA_Enabled value=\"false\"/><DoF value=\"true\"/></graphics></Settings>";
    let v = settings::read_view(&a, xml);
    assert_eq!(v.iter().find(|s| s.id == "fxaa").unwrap().value.as_deref(), Some("false"));
    assert_eq!(v.iter().find(|s| s.id == "fxaa").unwrap().kind, "bool");
}

#[test]
fn rdr2_shows_stored_values_read_only_in_both_formats() {
    let a = settings::rdr2();
    let xml = "<rage__fwuiSystemSettingsCollection><graphics><shadowQuality>kSettingLevel_Ultra</shadowQuality><anisotropicFiltering value=\"4\"/></graphics><video><screenWidth value=\"2560\"/></video></rage__fwuiSystemSettingsCollection>";
    let v = settings::read_view(&a, xml);
    let get = |id: &str| v.iter().find(|s| s.id == id).unwrap();
    assert_eq!(get("shadow").value.as_deref(), Some("kSettingLevel_Ultra"));
    assert_eq!(get("aniso").value.as_deref(), Some("4"));
    assert_eq!(get("width").value.as_deref(), Some("2560"));
    assert!(v.iter().all(|s| !s.editable), "nothing is editable until values are verified");
    assert_eq!(get("gamma").presence, "not-in-file");
}
