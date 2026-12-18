use super::synthetic::{build_encrypted, build_open, Node};
use super::*;
use std::io::Cursor;

fn open_bytes(b: &[u8]) -> Result<Option<Opened>> { open(&mut Cursor::new(b.to_vec()), b.len() as u64) }
fn readable(b: &[u8]) -> Archive { match open_bytes(b).unwrap().unwrap() { Opened::Readable { archive } => archive, o => panic!("not readable: {o:?}") } }

fn sample() -> Vec<u8> {
    build_open(&[
        Node::Dir("common", vec![Node::File("readme.txt", b"hello\nworld\n"), Node::Dir("data", vec![Node::File("handling.meta", b"<meta/>"), Node::File("blob.bin", &[0, 1, 2, 3, 250, 251])])]),
        Node::File("top.dat", b"TOP"),
        Node::Packed("zipped.dat", b"xxxxxxxx", 100),
        Node::Resource("car.ydr", b"RSC7...."),
    ])
}

#[test]
fn reads_a_synthetic_open_archive_and_builds_the_tree() {
    let a = readable(&sample());
    assert_eq!(a.header.version, "RPF7");
    assert_eq!(a.header.encryption, Encryption::Open);
    assert_eq!(a.errors(), 0, "{:?}", a.problems);
    let readme = a.find("common/readme.txt").unwrap();
    assert_eq!((readme.size, readme.kind, readme.supported), (12, EntryKind::Binary, true));
    assert_eq!(a.find("COMMON/Data/handling.meta").unwrap().path, "common/data/handling.meta", "paths are matched case-insensitively");
    assert_eq!(a.children(0).iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["common", "top.dat", "zipped.dat", "car.ydr"]);
    let z = a.find("zipped.dat").unwrap();
    assert!(z.compressed && !z.supported && z.reason.as_ref().unwrap().contains("compressed"));
    let r = a.find("car.ydr").unwrap();
    assert!(r.kind == EntryKind::Resource && !r.supported);
}

#[test]
fn extracts_stored_files_with_a_checksum_and_refuses_the_rest() {
    let bytes = sample();
    let a = readable(&bytes);
    let mut out = Vec::new();
    let e = a.find("common/data/blob.bin").unwrap().index;
    let (h, n) = extract(&mut Cursor::new(&bytes), &a, e, &mut out).unwrap();
    assert_eq!((out.as_slice(), n), (&[0u8, 1, 2, 3, 250, 251][..], 6));
    assert_eq!(h, blake3::hash(&out).to_hex().to_string());
    for p in ["zipped.dat", "car.ydr", "common"] {
        let i = a.find(p).unwrap().index;
        assert!(extract(&mut Cursor::new(&bytes), &a, i, &mut Vec::new()).is_err(), "{p}");
    }
    assert!(extract(&mut Cursor::new(&bytes), &a, 999, &mut Vec::new()).is_err());
}

#[test]
fn previews_text_hex_and_unavailable() {
    let bytes = sample();
    let a = readable(&bytes);
    match preview(&mut Cursor::new(&bytes), &a, a.find("common/readme.txt").unwrap().index).unwrap() { Preview::Text { text, truncated } => assert!(text.starts_with("hello") && !truncated), p => panic!("{p:?}") }
    match preview(&mut Cursor::new(&bytes), &a, a.find("common/data/blob.bin").unwrap().index).unwrap() { Preview::Hex { dump, .. } => assert!(dump.contains("00 01 02 03 fa fb")), p => panic!("{p:?}") }
    assert!(matches!(preview(&mut Cursor::new(&bytes), &a, a.find("car.ydr").unwrap().index).unwrap(), Preview::Unavailable { .. }));
}

#[test]
fn encrypted_archives_are_reported_locked_and_nothing_is_read_or_guessed() {
    for (word, name) in [(0x0FFF_FFF9u32, "AES"), (0x0FEF_FFFF, "NG")] {
        match open_bytes(&build_encrypted(word)).unwrap().unwrap() {
            Opened::Locked { header, reason } => { assert_eq!(header.version, "RPF7"); assert!(reason.contains(name) && reason.contains("does not extract")); }
            o => panic!("{o:?}"),
        }
    }
    match open_bytes(&build_encrypted(0x1234_5678)).unwrap().unwrap() { Opened::Locked { reason, .. } => assert!(reason.contains("Unrecognised")), o => panic!("{o:?}") }
    // Other versions are recognised but not read.
    let mut v8 = build_open(&[Node::File("a", b"a")]);
    v8[0] = b'8';
    match open_bytes(&v8).unwrap().unwrap() { Opened::Locked { header, reason } => { assert_eq!(header.version, "RPF8"); assert!(reason.contains("not implemented")); } o => panic!("{o:?}") }
}

#[test]
fn non_archives_and_tiny_files_are_not_archives() {
    assert!(open_bytes(b"PK\x03\x04 not an rpf at all.....").unwrap().is_none());
    assert!(open_bytes(b"tiny").unwrap().is_none());
    assert!(open_bytes(&[]).unwrap().is_none());
}

#[test]
fn malformed_archives_fail_cleanly() {
    let good = sample();
    // Truncated mid-table and mid-data.
    assert!(open_bytes(&good[..40]).is_err());
    let a = readable(&good);
    let cut = &good[..good.len() - 1500];
    let a2 = readable(cut);
    assert!(a2.errors() > 0, "data beyond the end of the file is reported");
    assert!(a.errors() == 0);
    // Absurd counts.
    let mut huge = good.clone();
    huge[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(open_bytes(&huge).unwrap_err().to_string().contains("more than"));
    let mut zero = good.clone();
    zero[4..8].copy_from_slice(&0u32.to_le_bytes());
    assert!(open_bytes(&zero).is_err());
    let mut names = good.clone();
    names[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(open_bytes(&names).is_err());
    // Root is not a directory.
    let mut noroot = good.clone();
    noroot[16 + 4..16 + 8].copy_from_slice(&1u32.to_le_bytes());
    assert!(open_bytes(&noroot).is_err());
}

#[test]
fn directory_cycles_bad_ranges_and_bad_names_are_reported_not_followed() {
    let good = build_open(&[Node::Dir("d", vec![Node::File("f", b"1")])]);
    // Entry 1 is "d" (children 2..3). Point it back at entry 0..2 so it lists the root and itself.
    let mut cyc = good.clone();
    cyc[16 + 16 + 8..16 + 16 + 12].copy_from_slice(&0u32.to_le_bytes());
    cyc[16 + 16 + 12..16 + 16 + 16].copy_from_slice(&2u32.to_le_bytes());
    let a = readable(&cyc);
    assert!(a.problems.iter().any(|p| p.severity == "error" && p.message.contains("more than one folder")), "{:?}", a.problems);
    // A directory range past the end of the table.
    let mut range = good.clone();
    range[16 + 16 + 12..16 + 16 + 16].copy_from_slice(&50u32.to_le_bytes());
    assert!(readable(&range).problems.iter().any(|p| p.message.contains("only has")));
    // A name that tries to escape.
    let evil = build_open(&[Node::File("..", b"x"), Node::File("a/b", b"y"), Node::File("c:d", b"z")]);
    let a = readable(&evil);
    assert_eq!(a.problems.iter().filter(|p| p.message.contains("not safe")).count(), 3, "{:?}", a.problems);
    // Duplicate names are a warning only.
    let dup = readable(&build_open(&[Node::File("x", b"1"), Node::File("X", b"2")]));
    assert!(dup.problems.iter().any(|p| p.severity == "warn" && p.message.contains("also named")));
    assert_eq!(dup.errors(), 0);
}

#[test]
fn validation_flags_overlapping_and_out_of_range_file_data() {
    let mut b = build_open(&[Node::File("a", b"aaaa"), Node::File("b", b"bbbb")]);
    // Make b start where a starts (copy a's offset into b's entry).
    let (ea, eb) = (16 + 16, 16 + 16 * 2);
    let off = [b[ea + 5], b[ea + 6], b[ea + 7]];
    b[eb + 5..eb + 8].copy_from_slice(&off);
    b[ea + 2..ea + 5].copy_from_slice(&[4, 0, 0]);
    b[eb + 2..eb + 5].copy_from_slice(&[4, 0, 0]);
    let a = readable(&b);
    assert!(a.problems.iter().any(|p| p.message.contains("overlaps")), "{:?}", a.problems);
    // An offset far beyond the file.
    let mut far = build_open(&[Node::File("a", b"aaaa")]);
    far[16 + 16 + 5..16 + 16 + 8].copy_from_slice(&[0xF0, 0xFF, 0x7F]);
    let a = readable(&far);
    assert!(a.errors() > 0 && !a.find("a").unwrap().supported, "{:?} {:?}", a.problems, a.find("a"));
    assert!(extract(&mut Cursor::new(&far), &a, a.find("a").unwrap().index, &mut Vec::new()).is_err());
}

#[test]
fn every_truncation_and_single_byte_corruption_is_handled_without_panicking() {
    let good = sample();
    for len in 0..good.len().min(1200) { let _ = open_bytes(&good[..len]); }
    for i in 0..good.len().min(1200) {
        let mut b = good.clone();
        b[i] ^= 0xFF;
        if let Ok(Some(Opened::Readable { archive })) = open_bytes(&b) {
            for e in 0..archive.entries.len() { let _ = extract(&mut Cursor::new(&b), &archive, e, &mut Vec::new()); let _ = preview(&mut Cursor::new(&b), &archive, e); }
        }
    }
}

#[test]
fn stage_table_marks_unbuilt_stages_unavailable() {
    let s = stages();
    assert_eq!(s.len(), 8);
    assert!(s.iter().filter(|x| x.1 == "unavailable").count() == 3 && s.iter().all(|x| ["implemented", "experimental", "unavailable"].contains(&x.1)));
}

#[test]
fn reading_and_extracting_from_a_real_file_never_changes_the_archive() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("test.rpf");
    std::fs::write(&p, sample()).unwrap();
    let before = blake3::hash(&std::fs::read(&p).unwrap());
    let mtime = std::fs::metadata(&p).unwrap().modified().unwrap();
    let len = std::fs::metadata(&p).unwrap().len();
    let mut f = std::fs::File::open(&p).unwrap();
    let Some(Opened::Readable { archive }) = open(&mut f, len).unwrap() else { panic!() };
    let i = archive.find("common/readme.txt").unwrap().index;
    assert_eq!(archive.safe_path(i).unwrap(), ["common", "readme.txt"]);
    let mut out = std::fs::File::create(t.path().join("out.txt")).unwrap();
    extract(&mut f, &archive, i, &mut out).unwrap();
    assert_eq!(std::fs::read_to_string(t.path().join("out.txt")).unwrap(), "hello\nworld\n");
    assert_eq!(blake3::hash(&std::fs::read(&p).unwrap()), before);
    assert_eq!(std::fs::metadata(&p).unwrap().modified().unwrap(), mtime);
    // The root has no extractable path.
    assert!(archive.safe_path(0).is_none());
}
