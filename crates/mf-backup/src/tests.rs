use super::*;
use std::fs;
use std::path::{Path, PathBuf};

fn write(p: &Path, text: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}
fn read(p: &Path) -> String {
    fs::read_to_string(p).unwrap()
}
fn noop(_: &Progress) {}

/// Source folder with a nested layout, plus a destination root.
fn fixture() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let src = t.path().join("saves");
    write(&src.join("a.sav"), "alpha");
    write(&src.join("sub/b.sav"), "bravo");
    write(&src.join("sub/deep/c.sav"), "charlie");
    let dest = t.path().join("backups");
    (t, src, dest)
}

fn do_backup(src: &Path, dest: &Path) -> BackupResult {
    let plan = plan_backup(&[src.to_path_buf()], dest, "My saves", Kind::Backup).unwrap();
    execute(&plan, &mut noop).unwrap()
}

#[test]
fn plan_describes_files_without_touching_disk() {
    let (_t, src, dest) = fixture();
    let plan = plan_backup(std::slice::from_ref(&src), &dest, "My saves", Kind::Backup).unwrap();
    assert_eq!(plan.file_count, 3);
    assert_eq!(plan.total_bytes, 5 + 5 + 7);
    assert!(!dest.exists(), "planning must not create anything");
    assert!(plan.dest_dir.file_name().unwrap().to_string_lossy().starts_with("My-saves-"));
}

#[test]
fn backup_copies_verifies_and_leaves_originals_alone() {
    let (_t, src, dest) = fixture();
    let r = do_backup(&src, &dest);
    assert!(r.verified && r.file_count == 3);
    assert!(r.dest_dir.join("manifest.json").is_file());
    assert_eq!(read(&r.dest_dir.join("data/0/sub/deep/c.sav")), "charlie");
    assert_eq!(read(&src.join("a.sav")), "alpha");
    assert!(!r.dest_dir.with_extension("partial").exists());
    let report = verify_dir(&r.dest_dir, &mut noop).unwrap();
    assert_eq!((report.checked, report.problems.len()), (3, 0));
}

#[test]
fn single_file_and_multiple_sources() {
    let (t, src, dest) = fixture();
    let extra = t.path().join("notes.txt");
    write(&extra, "hello");
    let plan = plan_backup(&[src.join("a.sav"), extra], &dest, "mix", Kind::Backup).unwrap();
    assert_eq!(plan.file_count, 2);
    let r = execute(&plan, &mut noop).unwrap();
    assert_eq!(read(&r.dest_dir.join("data/1/notes.txt")), "hello");
}

#[test]
fn verification_catches_corruption() {
    let (_t, src, dest) = fixture();
    let r = do_backup(&src, &dest);
    write(&r.dest_dir.join("data/0/a.sav"), "tampered");
    let report = verify_dir(&r.dest_dir, &mut noop).unwrap();
    assert_eq!(report.problems.len(), 1);
    fs::remove_file(r.dest_dir.join("data/0/sub/b.sav")).unwrap();
    assert_eq!(verify_dir(&r.dest_dir, &mut noop).unwrap().problems.len(), 2);
}

#[test]
fn unsafe_plans_are_blocked() {
    let (t, src, dest) = fixture();
    // destination inside the source
    assert!(matches!(plan_backup(std::slice::from_ref(&src), &src.join("out"), "x", Kind::Backup), Err(mf_core::Error::Blocked(_))));
    // missing source, relative paths, nothing selected, duplicates
    assert!(plan_backup(&[t.path().join("nope")], &dest, "x", Kind::Backup).is_err());
    assert!(plan_backup(&[PathBuf::from("relative")], &dest, "x", Kind::Backup).is_err());
    assert!(plan_backup(&[], &dest, "x", Kind::Backup).is_err());
    assert!(plan_backup(&[src.clone(), src.clone()], &dest, "x", Kind::Backup).is_err());
    // empty folder
    let empty = t.path().join("empty");
    fs::create_dir_all(&empty).unwrap();
    assert!(plan_backup(&[empty], &dest, "x", Kind::Backup).is_err());
    // protected destination
    let sys = if cfg!(windows) { PathBuf::from(r"C:\Windows\Temp\x") } else { PathBuf::from("/etc/modforge") };
    assert!(matches!(plan_backup(&[src], &sys, "x", Kind::Backup), Err(mf_core::Error::Blocked(_))));
}

#[test]
fn failed_backup_cleans_up_and_keeps_originals() {
    let (_t, src, dest) = fixture();
    let plan = plan_backup(std::slice::from_ref(&src), &dest, "x", Kind::Backup).unwrap();
    fs::remove_file(src.join("sub/b.sav")).unwrap(); // vanishes between preview and run
    assert!(execute(&plan, &mut noop).is_err());
    assert!(!plan.dest_dir.exists());
    assert!(!plan.dest_dir.with_file_name(format!("{}.partial", plan.dest_dir.file_name().unwrap().to_string_lossy())).exists());
    assert_eq!(read(&src.join("a.sav")), "alpha");
}

#[test]
fn restore_recreates_deleted_files() {
    let (_t, src, dest) = fixture();
    let r = do_backup(&src, &dest);
    fs::remove_dir_all(&src).unwrap();
    let plan = plan_restore(&r.dest_dir, None).unwrap();
    assert_eq!((plan.create_count, plan.overwrite_count, plan.identical_count), (3, 0, 0));
    let res = execute_restore(&plan, &dest, true, &mut noop).unwrap();
    assert_eq!((res.restored, res.safety_backup.is_none()), (3, true));
    assert_eq!(read(&src.join("sub/deep/c.sav")), "charlie");
}

#[test]
fn restore_requires_confirmation() {
    let (_t, src, dest) = fixture();
    let r = do_backup(&src, &dest);
    write(&src.join("a.sav"), "changed");
    let plan = plan_restore(&r.dest_dir, None).unwrap();
    assert!(matches!(execute_restore(&plan, &dest, false, &mut noop), Err(mf_core::Error::Blocked(_))));
    assert_eq!(read(&src.join("a.sav")), "changed");
}

#[test]
fn restore_overwrite_takes_a_safety_backup_first() {
    let (_t, src, dest) = fixture();
    let r = do_backup(&src, &dest);
    write(&src.join("a.sav"), "newer progress");
    let plan = plan_restore(&r.dest_dir, None).unwrap();
    assert_eq!((plan.overwrite_count, plan.identical_count), (1, 2));
    let res = execute_restore(&plan, &dest, true, &mut noop).unwrap();
    assert_eq!((res.restored, res.skipped_identical), (1, 2));
    assert_eq!(read(&src.join("a.sav")), "alpha");
    let safety = res.safety_backup.expect("overwrites must be backed up");
    assert_eq!(safety.kind, "safety");
    // the replaced file is recoverable from the safety backup
    assert_eq!(read(&safety.dest_dir.join("data/0/a.sav")), "newer progress");
    assert!(verify_dir(&safety.dest_dir, &mut noop).unwrap().problems.is_empty());
}

#[test]
fn restore_to_alternate_folder_leaves_originals() {
    let (t, src, dest) = fixture();
    let r = do_backup(&src, &dest);
    write(&src.join("a.sav"), "live");
    let alt = t.path().join("elsewhere");
    let plan = plan_restore(&r.dest_dir, Some(&alt)).unwrap();
    assert_eq!(plan.create_count, 3);
    execute_restore(&plan, &dest, true, &mut noop).unwrap();
    assert_eq!(read(&alt.join("0/a.sav")), "alpha");
    assert_eq!(read(&src.join("a.sav")), "live");
}

#[test]
fn restore_refuses_a_damaged_backup() {
    let (_t, src, dest) = fixture();
    let r = do_backup(&src, &dest);
    fs::remove_dir_all(&src).unwrap();
    let plan = plan_restore(&r.dest_dir, None).unwrap();
    write(&r.dest_dir.join("data/0/a.sav"), "tampered");
    assert!(matches!(execute_restore(&plan, &dest, true, &mut noop), Err(mf_core::Error::Verification(_))));
    assert!(!src.exists(), "nothing may be written from a damaged backup");
}

#[test]
fn restore_refuses_when_targets_changed_since_preview() {
    let (_t, src, dest) = fixture();
    let r = do_backup(&src, &dest);
    let plan = plan_restore(&r.dest_dir, None).unwrap(); // all identical
    write(&src.join("a.sav"), "edited after preview");
    assert!(matches!(execute_restore(&plan, &dest, true, &mut noop), Err(mf_core::Error::Blocked(_))));
    assert_eq!(read(&src.join("a.sav")), "edited after preview");
}

#[test]
fn tampered_manifest_cannot_escape_or_hit_system_folders() {
    let (t, src, dest) = fixture();
    let r = do_backup(&src, &dest);
    let manifest_path = r.dest_dir.join("manifest.json");
    let original = read(&manifest_path);

    // path traversal in rel
    fs::write(&manifest_path, original.replace("0/a.sav", "../../a.sav")).unwrap();
    assert!(plan_restore(&r.dest_dir, Some(&t.path().join("out"))).is_err());

    // original path pointing into a protected folder
    let sys = if cfg!(windows) { r"C:\\Windows\\evil.sav" } else { "/etc/evil.sav" };
    // The manifest stores the resolved path. On Windows a temp dir can be a short 8.3 name
    // (RUNNER~1) that resolves to a long one, so build the search text the same way.
    let resolved = mf_core::safety::canonical(&src.join("a.sav")).unwrap();
    let first = resolved.to_string_lossy().replace('\\', "\\\\");
    assert!(original.contains(&first), "test setup: manifest does not contain the resolved source path");
    fs::write(&manifest_path, original.replace(&first, sys)).unwrap();
    assert!(matches!(plan_restore(&r.dest_dir, None), Err(mf_core::Error::Blocked(_))));

    // not a backup at all
    assert!(plan_restore(t.path(), None).is_err());
}
