//! Tests use synthetic fixtures only. They are built here, carry no Rockstar or Sony data, and the
//! GTA V layout they follow is the third-party description, so a pass means "consistent with that
//! description", not "verified against the game".
use crate::adapters;
use crate::*;
use mf_db::Db;
use std::fs;
use std::path::{Path, PathBuf};

fn noise(n: usize, seed: &str) -> Vec<u8> {
    let mut v = vec![0u8; n];
    blake3::Hasher::new().update(seed.as_bytes()).finalize_xof().fill(&mut v);
    v
}

fn gta_bytes(title: &str, payload: &[u8]) -> Vec<u8> {
    let mut v = vec![0u8; 0x108];
    v[0..4].copy_from_slice(&2u32.to_le_bytes());
    for (i, u) in title.encode_utf16().enumerate() {
        v[4 + i * 2..6 + i * 2].copy_from_slice(&u.to_le_bytes());
    }
    v[0x104..0x108].copy_from_slice(&0xABCD1234u32.to_le_bytes());
    v.extend_from_slice(payload);
    v
}

fn write(p: &Path, b: &[u8]) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, b).unwrap();
}

struct Env {
    t: tempfile::TempDir,
    db: Db,
}
fn env() -> Env {
    Env { t: tempfile::tempdir().unwrap(), db: Db::open_in_memory().unwrap() }
}
impl Env {
    fn docs(&self) -> PathBuf { self.t.path().join("Documents") }
    fn profile(&self, game_dir: &str) -> PathBuf { self.docs().join("Rockstar Games").join(game_dir).join("Profiles").join("AB12CD34") }
    fn imports(&self) -> PathBuf { self.t.path().join("imports") }
}

fn legacy() -> GtaVPcRef { GtaVPcRef }
struct GtaVPcRef;
impl GtaVPcRef {
    fn inspect(&self, p: &Path) -> Inspection { adapters::pc_for_game("gta5-legacy").unwrap().inspect(p).unwrap() }
}

// ----- identification -----

#[test]
fn matching_save_is_consistent_with_reported_layout() {
    let e = env();
    let p = e.profile("GTA V").join("SGTA50000");
    write(&p, &gta_bytes("Franklin", &noise(64, "a")));
    let i = legacy().inspect(&p);
    assert_eq!(i.identified, Identified::Matches);
    let title = i.sections.iter().find(|s| s.label == "Save title").unwrap();
    assert_eq!(title.value.as_deref(), Some("Franklin"));
    assert_eq!(title.status, DataStatus::ReadOnly);
}

#[test]
fn autosave_slot_is_labelled() {
    let e = env();
    let p = e.profile("GTA V").join("SGTA50015");
    write(&p, &gta_bytes("Auto", &noise(32, "a")));
    let i = legacy().inspect(&p);
    let slot = i.sections.iter().find(|s| s.label == "Slot").unwrap();
    assert_eq!(slot.value.as_deref(), Some("16"));
    assert!(slot.note.is_some());
}

#[test]
fn wrong_name_short_file_and_odd_payload_are_not_trusted() {
    let e = env();
    let a = e.t.path().join("notes.txt");
    write(&a, &gta_bytes("x", &noise(32, "a")));
    assert_eq!(adapters::pc_for_game("gta5-legacy").unwrap().inspect(&a).unwrap().identified, Identified::NoMatch);

    let short = e.t.path().join("SGTA50001");
    write(&short, &[1, 2, 3]);
    assert_eq!(legacy().inspect(&short).identified, Identified::NoMatch);

    let odd = e.t.path().join("SGTA50002");
    write(&odd, &gta_bytes("T", &noise(33, "a")));
    assert_eq!(legacy().inspect(&odd).identified, Identified::Unverified);

    let junk = e.t.path().join("SGTA50003");
    let mut b = gta_bytes("", &noise(32, "a"));
    b[4] = 0x01; // a control character where the title should be
    write(&junk, &b);
    let i = legacy().inspect(&junk);
    assert_eq!(i.identified, Identified::Unverified);
    assert!(i.sections.iter().any(|s| s.label == "Save title" && s.status == DataStatus::Unsupported && s.value.is_none()));
}

#[test]
fn encrypted_payload_is_protected_and_shows_no_values() {
    let e = env();
    let p = e.t.path().join("SGTA50000");
    write(&p, &gta_bytes("T", &noise(64, "a")));
    let i = legacy().inspect(&p);
    let payload: Vec<_> = i.sections.iter().filter(|s| s.group == "payload").collect();
    assert_eq!(payload.len(), 1);
    assert_eq!(payload[0].status, DataStatus::Protected);
    assert!(payload[0].value.as_deref().unwrap().contains("encrypted"));
    assert!(!i.sections.iter().any(|s| s.status == DataStatus::Editable));
}

#[test]
fn inspecting_never_changes_the_file() {
    let e = env();
    let p = e.t.path().join("SGTA50000");
    write(&p, &gta_bytes("T", &noise(64, "a")));
    let before = fs::read(&p).unwrap();
    let _ = legacy().inspect(&p);
    assert_eq!(fs::read(&p).unwrap(), before);
}

#[test]
fn rdr2_is_identified_by_name_only() {
    let e = env();
    let p = e.t.path().join("SRDR30003");
    write(&p, &noise(100, "r"));
    let i = adapters::pc_for_game("rdr2").unwrap().inspect(&p).unwrap();
    assert_eq!(i.identified, Identified::Unverified);
    assert!(i.sections.iter().any(|s| s.group == "payload" && s.status == DataStatus::Unsupported));
}

#[test]
fn legacy_and_enhanced_are_separate_adapters() {
    assert_eq!(adapters::pc_for_game("gta5-legacy").unwrap().id(), "gta5-legacy-pc");
    assert_eq!(adapters::pc_for_game("gta5-enhanced").unwrap().id(), "gta5-enhanced-pc");
    assert!(adapters::pc_for_game("fivem").is_none());
}

// ----- scanning -----

#[test]
fn candidates_follow_documented_locations_and_exist_flags_are_real() {
    let e = env();
    fs::create_dir_all(e.profile("GTA V")).unwrap();
    let c = pc::candidates(&e.docs());
    assert_eq!(c.len(), 3);
    let legacy = c.iter().find(|c| c.game_id == "gta5-legacy").unwrap();
    assert!(legacy.path.ends_with(Path::new("Rockstar Games/GTA V/Profiles")));
    assert!(legacy.exists);
    assert!(!c.iter().find(|c| c.game_id == "gta5-enhanced").unwrap().exists);
}

#[test]
fn scan_registers_saves_once_and_tracks_missing_ones() {
    let e = env();
    let a = e.profile("GTA V").join("SGTA50000");
    let b = e.profile("GTA V").join("SGTA50001");
    write(&a, &gta_bytes("A", &noise(32, "a")));
    write(&b, &gta_bytes("B", &noise(32, "b")));
    write(&e.profile("GTA V").join("profile_cache.dat"), b"not a save");
    let r = scan(&e.db, Some(&e.docs()), None).unwrap();
    assert_eq!(r.new_saves, 2);
    assert_eq!(e.db.list_saves().unwrap().len(), 2);
    let r2 = scan(&e.db, Some(&e.docs()), None).unwrap();
    assert_eq!((r2.new_saves, r2.updated), (0, 2));
    assert_eq!(e.db.list_saves().unwrap().len(), 2);

    fs::remove_file(&b).unwrap();
    let r3 = scan(&e.db, Some(&e.docs()), None).unwrap();
    assert_eq!(r3.now_missing, 1);
    assert_eq!(e.db.save_stats().unwrap().missing, 1);
}

#[test]
fn scan_ignores_enhanced_folder_for_legacy_and_vice_versa() {
    let e = env();
    write(&e.profile("GTAV Enhanced").join("SGTA50000"), &gta_bytes("E", &noise(32, "e")));
    scan(&e.db, Some(&e.docs()), None).unwrap();
    let saves = e.db.list_saves().unwrap();
    assert_eq!(saves.len(), 1);
    assert_eq!(saves[0].adapter_id, "gta5-enhanced-pc");
}

#[test]
fn manual_folder_needs_a_game_and_a_real_folder() {
    let e = env();
    let dir = e.t.path().join("MySaves");
    write(&dir.join("SGTA50004"), &gta_bytes("M", &noise(32, "m")));
    assert!(scan(&e.db, None, Some(("fivem", &dir))).is_err());
    assert!(scan(&e.db, None, Some(("gta5-legacy", &e.t.path().join("nope")))).is_err());
    assert!(scan(&e.db, None, Some(("gta5-legacy", Path::new("relative")))).is_err());
    let r = scan(&e.db, None, Some(("gta5-legacy", &dir))).unwrap();
    assert_eq!(r.new_saves, 1);
}

#[cfg(unix)]
#[test]
fn scan_skips_symbolic_links() {
    let e = env();
    let real = e.t.path().join("real/SGTA50000");
    write(&real, &gta_bytes("R", &noise(32, "r")));
    let dir = e.profile("GTA V");
    fs::create_dir_all(&dir).unwrap();
    std::os::unix::fs::symlink(&real, dir.join("SGTA50001")).unwrap();
    let r = scan(&e.db, Some(&e.docs()), None).unwrap();
    assert_eq!(r.new_saves, 0);
}

// ----- import -----

#[test]
fn pc_import_copies_verifies_and_leaves_the_original_alone() {
    let e = env();
    let src = e.t.path().join("downloads/SGTA50007");
    let bytes = gta_bytes("Imp", &noise(48, "i"));
    write(&src, &bytes);
    let rec = import(&e.db, &e.imports(), &src, Platform::Pc, Some("gta5-legacy")).unwrap();
    assert_eq!(rec.origin, "import");
    assert_eq!(rec.identified, "matches");
    assert_eq!(fs::read(&rec.path).unwrap(), bytes);
    assert!(Path::new(&rec.path).starts_with(e.imports()));
    assert_eq!(fs::read(&src).unwrap(), bytes);
    assert_eq!(e.db.save_stats().unwrap().imports, 1);
}

#[test]
fn pc_import_rejects_wrong_files_folders_and_unsafe_paths() {
    let e = env();
    let bad = e.t.path().join("readme.txt");
    write(&bad, b"hello");
    assert!(import(&e.db, &e.imports(), &bad, Platform::Pc, Some("gta5-legacy")).is_err());
    assert!(import(&e.db, &e.imports(), e.t.path(), Platform::Pc, Some("gta5-legacy")).is_err());
    assert!(import(&e.db, &e.imports(), Path::new("SGTA50000"), Platform::Pc, Some("gta5-legacy")).is_err());
    let ok = e.t.path().join("SGTA50000");
    write(&ok, &gta_bytes("T", &noise(32, "a")));
    assert!(import(&e.db, &e.imports(), &ok, Platform::Pc, None).is_err());
    assert!(import(&e.db, &e.imports(), &ok, Platform::Pc, Some("fivem")).is_err());
    assert!(!e.imports().exists() || fs::read_dir(e.imports()).unwrap().count() == 0);
    assert_eq!(e.db.list_saves().unwrap().len(), 0);
}

#[test]
fn ps5_import_keeps_everything_but_claims_little() {
    let e = env();
    let named = e.t.path().join("SARC0003");
    write(&named, &noise(64 * 1024, "ps5"));
    let r = import(&e.db, &e.imports(), &named, Platform::Ps5, None).unwrap();
    assert_eq!((r.platform.as_str(), r.game_id.as_str(), r.identified.as_str()), ("ps5", "gta6-ps5", "unverified"));
    let (_, insp) = inspect(&e.db, &r.id).unwrap();
    let c = insp.sections.iter().find(|s| s.label == "Contents").unwrap();
    assert_eq!(c.status, DataStatus::Protected);
    assert!(c.value.as_deref().unwrap().contains("entropy"));

    let other = e.t.path().join("something.bin");
    write(&other, &noise(2048, "x"));
    let r2 = import(&e.db, &e.imports(), &other, Platform::Ps5, None).unwrap();
    assert_eq!((r2.game_id.as_str(), r2.identified.as_str()), ("ps5-unknown", "no_match"));

    let plain = e.t.path().join("memory.dat");
    write(&plain, &vec![b'A'; 4096]);
    let r3 = import(&e.db, &e.imports(), &plain, Platform::Ps5, None).unwrap();
    let (_, i3) = inspect(&e.db, &r3.id).unwrap();
    assert_eq!(i3.sections.iter().find(|s| s.label == "Contents").unwrap().status, DataStatus::Unsupported);

    let zip = e.t.path().join("export.zip");
    write(&zip, b"PK\x03\x04rest");
    let r4 = import(&e.db, &e.imports(), &zip, Platform::Ps5, None).unwrap();
    let (_, i4) = inspect(&e.db, &r4.id).unwrap();
    assert!(i4.sections.iter().any(|s| s.label == "Container" && s.status == DataStatus::Unsupported));
}

#[test]
fn no_ps5_capability_is_marked_supported_or_editable() {
    for g in game_support().iter().filter(|g| g.platform == Platform::Ps5) {
        for f in &g.features {
            if f.label.contains("Edit") || f.label.contains("Read save contents") {
                assert_eq!(f.support, Support::NotSupported, "{}", f.label);
            }
        }
    }
    for g in game_support() {
        assert!(g.features.iter().all(|f| f.label != "Edit values" || f.support == Support::NotSupported), "{}", g.name);
    }
    let m = ps5_matrix();
    assert!(!m.external.is_empty() && !m.unavailable.is_empty());
}

// ----- export -----

#[test]
fn export_copies_but_never_overwrites_or_writes_into_save_areas() {
    let e = env();
    let p = e.profile("GTA V").join("SGTA50000");
    write(&p, &gta_bytes("T", &noise(32, "a")));
    scan(&e.db, Some(&e.docs()), None).unwrap();
    let id = e.db.list_saves().unwrap()[0].id.clone();
    let out = e.t.path().join("out");
    fs::create_dir_all(&out).unwrap();
    let blocked = [pc::rockstar_root(&e.docs())];
    let x = export(&e.db, &id, &out, &blocked).unwrap();
    assert_eq!(fs::read(&x.dest).unwrap(), fs::read(&p).unwrap());
    assert!(matches!(export(&e.db, &id, &out, &blocked), Err(mf_core::Error::Blocked(_))));
    assert!(matches!(export(&e.db, &id, &e.profile("GTA V"), &blocked), Err(mf_core::Error::Blocked(_))));
    assert!(export(&e.db, &id, Path::new("relative"), &blocked).is_err());
    assert!(export(&e.db, &id, &e.t.path().join("missing"), &blocked).is_err());
}

// ----- comparison -----

fn two_saves(e: &Env, payload_b: Vec<u8>, title_b: &str) -> (String, String) {
    let pa = e.profile("GTA V").join("SGTA50000");
    let pb = e.profile("GTA V").join("SGTA50001");
    write(&pa, &gta_bytes("Same", &noise(64, "p")));
    write(&pb, &gta_bytes(title_b, &payload_b));
    scan(&e.db, Some(&e.docs()), None).unwrap();
    let find = |n: &str| e.db.list_saves().unwrap().into_iter().find(|s| s.name == n).unwrap().id;
    (find("SGTA50000"), find("SGTA50001"))
}

#[test]
fn compare_identical_and_changed_saves() {
    let e = env();
    let (a, b) = two_saves(&e, noise(64, "p"), "Same");
    let c = compare_saved(&e.db, &a, &b).unwrap();
    assert!(c.identical);
    assert_eq!(c.payload.differing_bytes, 0);
    assert!(c.header.iter().all(|h| !h.changed));

    let mut changed = noise(64, "p");
    changed[10] ^= 0xFF;
    let e2 = env();
    let (a2, b2) = two_saves(&e2, changed, "Other");
    let c2 = compare_saved(&e2.db, &a2, &b2).unwrap();
    assert!(!c2.identical);
    assert_eq!(c2.payload.differing_bytes, 1);
    assert_eq!(c2.payload.first_difference, Some(0x108 + 10));
    assert!(c2.header.iter().any(|h| h.label == "Save title" && h.changed));
    assert!(!c2.unreadable.is_empty());
    assert!(c2.payload.note.contains("encrypted"));
}

#[test]
fn compare_counts_length_difference_and_refuses_mixed_formats() {
    let e = env();
    let (a, b) = two_saves(&e, noise(80, "p"), "Same");
    let c = compare_saved(&e.db, &a, &b).unwrap();
    assert!(c.payload.differing_bytes >= 16);
    assert!(compare_saved(&e.db, &a, &a).is_err());

    write(&e.profile("GTAV Enhanced").join("SGTA50000"), &gta_bytes("E", &noise(32, "e")));
    scan(&e.db, Some(&e.docs()), None).unwrap();
    let enh = e.db.list_saves().unwrap().into_iter().find(|s| s.adapter_id == "gta5-enhanced-pc").unwrap().id;
    let err = compare_saved(&e.db, &a, &enh).unwrap_err().to_string();
    assert!(err.contains("different"), "{err}");
}

// ----- removal -----

#[test]
fn remove_forgets_scanned_saves_but_deletes_only_our_own_import_copies() {
    let e = env();
    let p = e.profile("GTA V").join("SGTA50000");
    write(&p, &gta_bytes("T", &noise(32, "a")));
    scan(&e.db, Some(&e.docs()), None).unwrap();
    let scanned = e.db.list_saves().unwrap()[0].id.clone();
    remove(&e.db, &e.imports(), &scanned).unwrap();
    assert!(p.is_file(), "a scanned save's file must never be deleted");
    assert!(e.db.get_save(&scanned).is_err());

    let src = e.t.path().join("SGTA50009");
    write(&src, &gta_bytes("T", &noise(32, "b")));
    let rec = import(&e.db, &e.imports(), &src, Platform::Pc, Some("gta5-legacy")).unwrap();
    assert!(Path::new(&rec.path).is_file());
    remove(&e.db, &e.imports(), &rec.id).unwrap();
    assert!(!Path::new(&rec.path).exists());
    assert!(src.is_file());
}

#[test]
fn inspect_reports_a_missing_file_instead_of_stale_data() {
    let e = env();
    let p = e.profile("GTA V").join("SGTA50000");
    write(&p, &gta_bytes("T", &noise(32, "a")));
    scan(&e.db, Some(&e.docs()), None).unwrap();
    let id = e.db.list_saves().unwrap()[0].id.clone();
    fs::remove_file(&p).unwrap();
    assert!(inspect(&e.db, &id).is_err());
    assert!(e.db.get_save(&id).unwrap().missing);
}

// ----- the shared backup engine, used on a save -----

#[test]
fn backup_then_restore_brings_back_the_original_with_a_safety_backup() {
    use mf_backup::{Kind, Progress};
    let e = env();
    let p = e.profile("GTA V").join("SGTA50000");
    let original = gta_bytes("Before", &noise(64, "a"));
    write(&p, &original);
    let dest = e.t.path().join("backups");
    let plan = mf_backup::plan_backup(&[p.clone()], &dest, "Save: SGTA50000", Kind::Backup).unwrap();
    let mut cb = |_: &Progress| {};
    let done = mf_backup::execute(&plan, &mut cb).unwrap();
    assert!(done.verified);

    write(&p, &gta_bytes("After", &noise(64, "z")));
    let rp = mf_backup::plan_restore(&done.dest_dir, None).unwrap();
    assert_eq!(rp.overwrite_count, 1);
    let safety_root = e.t.path().join("safety");
    let r = mf_backup::execute_restore(&rp, &safety_root, true, &mut cb).unwrap();
    assert!(r.safety_backup.is_some(), "replacing a save must take a safety backup first");
    assert_eq!(fs::read(&p).unwrap(), original);
    assert!(mf_backup::execute_restore(&rp, &safety_root, false, &mut cb).is_err());
}

#[test]
fn detection_report_has_metadata_but_no_payload_bytes_and_no_user_name() {
    let e = env();
    let src = e.t.path().join("downloads/SGTA50009");
    let payload = noise(300, "secret-payload");
    write(&src, &gta_bytes("Report", &payload));
    import(&e.db, &e.imports(), &src, Platform::Pc, Some("gta5-legacy")).unwrap();
    let text = crate::report::build(&e.db, "0.3.0", "2026-12-17T00:00:00Z").unwrap();
    assert!(text.contains("SGTA50009") && text.contains("gta5-legacy") && text.contains("blake3:"));
    assert!(text.contains("Saves tracked: 1"));
    let hex_payload: String = payload.iter().take(16).map(|b| format!("{b:02x}")).collect();
    assert!(!text.to_lowercase().contains(&hex_payload), "payload bytes must not appear");
}

#[test]
fn hex_view_is_bounded_aligned_and_read_only() {
    let e = env();
    let f = e.profile("GTA V").join("SGTA50000");
    write(&f, &gta_bytes("Hex", &noise(5000, "hex")));
    scan(&e.db, Some(&e.docs()), None).unwrap();
    let id = e.db.list_saves().unwrap().remove(0).id;
    let before = fs::read(&f).unwrap();
    let v = hex_view(&e.db, &id, 0, 64).unwrap();
    assert_eq!((v.offset, v.rows.len(), v.file_size), (0, 4, before.len() as u64));
    assert_eq!(&v.rows[0].hex[..11], "02 00 00 00"); // version field written by the fixture
    let v = hex_view(&e.db, &id, 37, 10_000_000).unwrap();
    assert_eq!(v.offset, 32, "aligned to a row");
    assert!(v.rows.len() * 16 <= HEX_MAX_BYTES, "length is capped");
    let v = hex_view(&e.db, &id, u64::MAX, 64).unwrap();
    assert!(v.offset < v.file_size);
    assert_eq!(fs::read(&f).unwrap(), before, "viewing changes nothing");
}

#[test]
fn single_game_scan_only_touches_that_game() {
    let e = env();
    write(&e.profile("GTA V").join("SGTA50000"), &gta_bytes("A", &noise(32, "a")));
    write(&e.docs().join("Rockstar Games").join("Red Dead Redemption 2").join("Profiles").join("p").join("SRDR30000"), &noise(64, "r"));
    let r = scan_filtered(&e.db, Some(&e.docs()), None, Some("rdr2")).unwrap();
    assert_eq!(r.folders.len(), 1);
    assert_eq!(e.db.list_saves().unwrap().iter().filter(|s| s.game_id == "rdr2").count(), 1);
    assert_eq!(e.db.list_saves().unwrap().iter().filter(|s| s.game_id == "gta5-legacy").count(), 0);
}

#[test]
fn duplicate_makes_an_independent_copy_and_leaves_the_game_folder_alone() {
    let e = env();
    let f = e.profile("GTA V").join("SGTA50000");
    write(&f, &gta_bytes("Dup", &noise(64, "d")));
    scan(&e.db, Some(&e.docs()), None).unwrap();
    let id = e.db.list_saves().unwrap().remove(0).id;
    let imports = e.t.path().join("imports");
    let copy = duplicate(&e.db, &imports, &id).unwrap();
    assert_eq!(copy.origin, "import");
    assert_ne!(copy.path, f.to_string_lossy());
    assert!(copy.path.starts_with(&*imports.to_string_lossy()));
    assert_eq!(copy.blake3, e.db.get_save(&id).unwrap().blake3);
    assert_eq!(fs::read_dir(f.parent().unwrap()).unwrap().count(), 1, "nothing new in the game folder");
}

#[test]
fn a_save_can_be_compared_with_its_backup() {
    let e = env();
    let f = e.profile("GTA V").join("SGTA50000");
    write(&f, &gta_bytes("Backed", &noise(64, "one")));
    scan(&e.db, Some(&e.docs()), None).unwrap();
    let id = e.db.list_saves().unwrap().remove(0).id;
    let plan = mf_backup::plan_backup(&[f.clone()], &e.t.path().join("bk"), "Save: test", mf_backup::Kind::Backup).unwrap();
    let r = mf_backup::execute(&plan, &mut |_| {}).unwrap();
    assert!(compare_with_backup(&e.db, &id, &r.dest_dir).unwrap().identical);
    write(&f, &gta_bytes("Backed", &noise(64, "two")));
    let c = compare_with_backup(&e.db, &id, &r.dest_dir).unwrap();
    assert!(!c.identical && c.payload.differing_bytes > 0);
}
