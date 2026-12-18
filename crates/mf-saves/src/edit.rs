//! Shared save edit engine (format-agnostic).
//!
//! The engine knows nothing about any game. A game supplies an [`EditFormat`] that validates the file's
//! structure and applies one named change to the bytes. Until a format has been validated against
//! real, authorised sample files, no game registers one, so nothing in ModForge can write a real save.
//!
//! Pipeline (every step must pass, in order):
//! stage → validate → diff → verified backup → write a *temporary* sibling file → verify it →
//! check the original did not change → atomic replace → re-verify the result → recover on failure.
//! The original is never opened for writing; "Save As" writes a new file and refuses to overwrite.

use mf_backup::{execute, plan_backup, Kind};
use mf_core::{Error, Result};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// A single requested change. `field` and `value` are interpreted only by the game's format.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub field: String,
    pub value: String,
}

/// What a game must provide before ModForge may write to its saves.
pub trait EditFormat {
    /// Stable id, e.g. a validated adapter id. Shown in the audit trail.
    fn id(&self) -> &str;
    /// Structural check of the *whole file*. Must fail on anything it does not fully understand.
    fn validate(&self, data: &[u8]) -> Result<()>;
    /// Apply one change to `data` (which is a working copy). Return an error to reject the change.
    fn apply(&self, data: &mut Vec<u8>, change: &Change) -> Result<()>;
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffSummary {
    pub changed_bytes: u64,
    pub first_difference: Option<u64>,
    pub length_before: u64,
    pub length_after: u64,
    pub changes: Vec<Change>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveOutcome {
    pub backup_id: String,
    pub backup_dir: PathBuf,
    pub written: PathBuf,
    pub blake3_before: String,
    pub blake3_after: String,
    pub diff: DiffSummary,
}

/// Names of game processes that make writing a save unsafe. Matching is by file name, case-insensitive.
pub const GAME_PROCESSES: &[&str] = &["gta5.exe", "playgtav.exe", "gta5_enhanced.exe", "rdr2.exe", "playrdr2.exe"];

pub fn running_game_in(process_names: &[String]) -> Option<String> {
    process_names.iter().find(|p| GAME_PROCESSES.contains(&p.to_ascii_lowercase().as_str())).cloned()
}

fn hash(data: &[u8]) -> String {
    blake3::hash(data).to_hex().to_string()
}

fn read(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| Error::Io { context: format!("Could not read {}", path.display()), source: e })
}

/// An editing session over one file. Holds only memory until [`EditSession::save_in_place`] / `save_as`.
pub struct EditSession<'f> {
    fmt: &'f dyn EditFormat,
    path: PathBuf,
    original: Vec<u8>,
    original_hash: String,
    working: Vec<u8>,
    applied: Vec<Change>,
    undo: Vec<(Vec<u8>, Vec<Change>)>,
    redo: Vec<(Vec<u8>, Vec<Change>)>,
}

impl<'f> EditSession<'f> {
    /// Load and validate the file. A file the format does not fully understand cannot be opened for editing.
    pub fn open(fmt: &'f dyn EditFormat, path: &Path) -> Result<Self> {
        let original = read(path)?;
        fmt.validate(&original).map_err(|e| Error::Blocked(format!("This file failed validation, so it cannot be edited: {e}")))?;
        Ok(Self { fmt, path: path.to_path_buf(), original_hash: hash(&original), working: original.clone(), original, applied: vec![], undo: vec![], redo: vec![] })
    }

    pub fn pending(&self) -> &[Change] { &self.applied }
    pub fn has_pending(&self) -> bool { !self.applied.is_empty() }
    pub fn can_undo(&self) -> bool { !self.undo.is_empty() }
    pub fn can_redo(&self) -> bool { !self.redo.is_empty() }
    pub fn working(&self) -> &[u8] { &self.working }

    /// Stage a change in memory. The file on disk is untouched. The result must still validate.
    pub fn stage(&mut self, change: Change) -> Result<()> {
        let mut next = self.working.clone();
        self.fmt.apply(&mut next, &change)?;
        self.fmt.validate(&next).map_err(|e| Error::Invalid(format!("That change would leave the file invalid, so it was rejected: {e}")))?;
        self.undo.push((std::mem::replace(&mut self.working, next), self.applied.clone()));
        self.applied.push(change);
        self.redo.clear();
        Ok(())
    }

    pub fn undo(&mut self) -> bool {
        match self.undo.pop() {
            Some((data, applied)) => {
                self.redo.push((std::mem::replace(&mut self.working, data), std::mem::replace(&mut self.applied, applied)));
                true
            }
            None => false,
        }
    }

    pub fn redo(&mut self) -> bool {
        match self.redo.pop() {
            Some((data, applied)) => {
                self.undo.push((std::mem::replace(&mut self.working, data), std::mem::replace(&mut self.applied, applied)));
                true
            }
            None => false,
        }
    }

    /// Throw away every staged change.
    pub fn discard(&mut self) {
        self.working = self.original.clone();
        self.applied.clear();
        self.undo.clear();
        self.redo.clear();
    }

    pub fn diff(&self) -> DiffSummary {
        let (a, b) = (&self.original, &self.working);
        let common = a.len().min(b.len());
        let mut changed = (a.len().max(b.len()) - common) as u64;
        let mut first = if a.len() != b.len() { Some(common as u64) } else { None };
        for i in 0..common {
            if a[i] != b[i] {
                changed += 1;
                if first.is_none_or(|f| (i as u64) < f) { first = Some(i as u64); }
            }
        }
        DiffSummary { changed_bytes: changed, first_difference: first, length_before: a.len() as u64, length_after: b.len() as u64, changes: self.applied.clone() }
    }

    /// True if the file on disk is no longer what was loaded (the game or another tool wrote to it).
    pub fn changed_on_disk(&self) -> Result<bool> {
        Ok(hash(&read(&self.path)?) != self.original_hash)
    }

    /// Write the edits back to the original path, with every safeguard. `running` is the list of
    /// running process names; a running game blocks the write.
    pub fn save_in_place(&self, backup_root: &Path, running: &[String]) -> Result<SaveOutcome> {
        if !self.has_pending() { return Err(Error::Invalid("There are no changes to save.".into())); }
        if let Some(p) = running_game_in(running) {
            return Err(Error::Blocked(format!("{p} is running. Close the game before saving changes to its save files.")));
        }
        self.fmt.validate(&self.working)?;
        if self.changed_on_disk()? {
            return Err(Error::Blocked("The save file changed on disk after it was loaded. Reload it before saving so nothing newer is overwritten.".into()));
        }
        // 1. mandatory verified backup of the untouched original
        let label = format!("pre-edit-{}", self.path.file_name().and_then(|n| n.to_str()).unwrap_or("save"));
        let plan = plan_backup(std::slice::from_ref(&self.path), backup_root, &label, Kind::Backup)?;
        let res = execute(&plan, &mut |_| {})?;
        if !res.verified {
            return Err(Error::Verification("The safety backup could not be verified, so nothing was written.".into()));
        }
        // 2. write to a temporary sibling, never to the original
        let tmp = sibling_tmp(&self.path);
        let write_result = (|| -> Result<()> {
            std::fs::write(&tmp, &self.working).map_err(|e| Error::Io { context: format!("Could not write {}", tmp.display()), source: e })?;
            let back = read(&tmp)?;
            if hash(&back) != hash(&self.working) {
                return Err(Error::Verification("The temporary file did not match what was staged.".into()));
            }
            self.fmt.validate(&back)?;
            // 3. last check, then atomic replace
            if self.changed_on_disk()? {
                return Err(Error::Blocked("The save file changed while saving. Nothing was replaced.".into()));
            }
            std::fs::rename(&tmp, &self.path).map_err(|e| Error::Io { context: format!("Could not replace {}", self.path.display()), source: e })?;
            Ok(())
        })();
        if let Err(e) = write_result {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
        // 4. verify the result; if it is wrong, put the verified original back
        let after = read(&self.path)?;
        if hash(&after) != hash(&self.working) || self.fmt.validate(&after).is_err() {
            let _ = std::fs::write(&self.path, &self.original);
            return Err(Error::Verification("The saved file failed verification and the original was put back. Your backup is intact.".into()));
        }
        Ok(SaveOutcome { backup_id: res.id, backup_dir: res.dest_dir, written: self.path.clone(), blake3_before: self.original_hash.clone(), blake3_after: hash(&after), diff: self.diff() })
    }

    /// Write the edited copy to a *new* file. Never overwrites an existing file and never touches the original.
    pub fn save_as(&self, dest: &Path) -> Result<PathBuf> {
        if !self.has_pending() { return Err(Error::Invalid("There are no changes to save.".into())); }
        if dest.exists() { return Err(Error::Blocked(format!("{} already exists. Choose a new name; ModForge never overwrites a file with Save As.", dest.display()))); }
        if same_file(dest, &self.path) { return Err(Error::Blocked("Save As cannot write over the original save.".into())); }
        self.fmt.validate(&self.working)?;
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(dest)
            .map_err(|e| Error::Io { context: format!("Could not create {}", dest.display()), source: e })?;
        std::io::Write::write_all(&mut f, &self.working).map_err(|e| Error::Io { context: format!("Could not write {}", dest.display()), source: e })?;
        drop(f);
        if hash(&read(dest)?) != hash(&self.working) {
            let _ = std::fs::remove_file(dest);
            return Err(Error::Verification("The new file did not match what was staged and was removed.".into()));
        }
        Ok(dest.to_path_buf())
    }
}

fn sibling_tmp(path: &Path) -> PathBuf {
    let mut n = path.file_name().map(|s| s.to_os_string()).unwrap_or_default();
    n.push(".modforge-tmp");
    path.with_file_name(n)
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up file format used only to test the engine: "SYNTH1" + u32 value (LE) + 16 filler bytes + 1 checksum byte.
    /// It has nothing to do with any real game.
    struct Synth;
    impl EditFormat for Synth {
        fn id(&self) -> &str { "synthetic-test" }
        fn validate(&self, d: &[u8]) -> Result<()> {
            if d.len() != 27 || &d[..6] != b"SYNTH1" { return Err(Error::Invalid("bad header or length".into())); }
            let sum = d[..26].iter().fold(0u8, |a, b| a.wrapping_add(*b));
            if d[26] != sum { return Err(Error::Invalid("bad checksum".into())); }
            Ok(())
        }
        fn apply(&self, d: &mut Vec<u8>, c: &Change) -> Result<()> {
            if c.field != "value" { return Err(Error::Invalid(format!("unknown field {}", c.field))); }
            let v: u32 = c.value.parse().map_err(|_| Error::Invalid("not a number".into()))?;
            if v > 1000 { return Err(Error::Invalid("out of range".into())); }
            d[6..10].copy_from_slice(&v.to_le_bytes());
            let s = d[..26].iter().fold(0u8, |a, b| a.wrapping_add(*b));
            d[26] = s;
            Ok(())
        }
    }
    /// Same, but forgets to fix the checksum: a buggy format must be caught before anything is written.
    struct Buggy;
    impl EditFormat for Buggy {
        fn id(&self) -> &str { "buggy" }
        fn validate(&self, d: &[u8]) -> Result<()> { Synth.validate(d) }
        fn apply(&self, d: &mut Vec<u8>, c: &Change) -> Result<()> { d[6] = c.value.parse().unwrap_or(0); Ok(()) }
    }

    fn sample() -> Vec<u8> {
        let mut d = b"SYNTH1".to_vec();
        d.extend_from_slice(&5u32.to_le_bytes());
        d.extend_from_slice(&[7u8; 16]);
        let s = d.iter().fold(0u8, |a, b| a.wrapping_add(*b));
        d.push(s);
        d
    }
    fn setup() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("SAVE0000");
        std::fs::write(&f, sample()).unwrap();
        let b = t.path().join("backups");
        (t, f, b)
    }
    fn ch(v: &str) -> Change { Change { field: "value".into(), value: v.into() } }

    #[test]
    fn staging_touches_memory_only_and_diff_is_reported() {
        let (_t, f, _b) = setup();
        let mut s = EditSession::open(&Synth, &f).unwrap();
        s.stage(ch("9")).unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), sample(), "disk untouched");
        let d = s.diff();
        assert!(d.changed_bytes >= 1 && d.first_difference == Some(6) && d.length_before == d.length_after);
        assert_eq!(s.pending().len(), 1);
    }

    #[test]
    fn invalid_file_cannot_be_opened_and_bad_changes_are_rejected() {
        let (_t, f, _b) = setup();
        let bad = f.with_file_name("bad");
        std::fs::write(&bad, b"nope").unwrap();
        assert!(matches!(EditSession::open(&Synth, &bad), Err(Error::Blocked(_))));
        let mut s = EditSession::open(&Synth, &f).unwrap();
        assert!(s.stage(ch("5000")).is_err());
        assert!(s.stage(Change { field: "x".into(), value: "1".into() }).is_err());
        assert!(!s.has_pending());
        let mut b = EditSession::open(&Buggy, &f).unwrap();
        assert!(b.stage(ch("9")).is_err(), "a change that breaks the checksum is rejected before any write");
    }

    #[test]
    fn undo_redo_discard() {
        let (_t, f, _b) = setup();
        let mut s = EditSession::open(&Synth, &f).unwrap();
        s.stage(ch("1")).unwrap();
        s.stage(ch("2")).unwrap();
        let two = s.working().to_vec();
        assert!(s.undo());
        assert_eq!(s.pending().len(), 1);
        assert!(s.redo());
        assert_eq!(s.working(), &two[..]);
        assert!(s.undo() && s.undo() && !s.undo());
        assert_eq!(s.working(), &sample()[..]);
        s.stage(ch("3")).unwrap();
        assert!(!s.can_redo(), "a new change clears redo");
        s.discard();
        assert!(!s.has_pending() && !s.can_undo());
    }

    #[test]
    fn save_in_place_backs_up_first_verifies_and_replaces() {
        let (_t, f, b) = setup();
        let mut s = EditSession::open(&Synth, &f).unwrap();
        s.stage(ch("42")).unwrap();
        let out = s.save_in_place(&b, &[]).unwrap();
        let now = std::fs::read(&f).unwrap();
        assert_eq!(&now[6..10], &42u32.to_le_bytes());
        Synth.validate(&now).unwrap();
        assert_ne!(out.blake3_before, out.blake3_after);
        assert!(!sibling_tmp(&f).exists(), "no temp file left behind");
        // the backup holds the untouched original
        let mut found = false;
        for e in walkdir::WalkDir::new(&out.backup_dir) { let e = e.unwrap(); if e.file_name() == "SAVE0000" { assert_eq!(std::fs::read(e.path()).unwrap(), sample()); found = true; } }
        assert!(found, "original is in the backup");
    }

    #[test]
    fn blocked_while_game_running_and_when_file_changed_on_disk() {
        let (_t, f, b) = setup();
        let mut s = EditSession::open(&Synth, &f).unwrap();
        s.stage(ch("42")).unwrap();
        assert!(matches!(s.save_in_place(&b, &["GTA5.exe".into()]), Err(Error::Blocked(_))));
        assert_eq!(std::fs::read(&f).unwrap(), sample());
        assert!(!b.exists(), "no backup or write attempted while the game runs");
        let mut other = sample(); other[8] = 99; let sum = other[..26].iter().fold(0u8, |a, x| a.wrapping_add(*x)); other[26] = sum;
        std::fs::write(&f, &other).unwrap();
        assert!(s.changed_on_disk().unwrap());
        assert!(matches!(s.save_in_place(&b, &["notepad.exe".into()]), Err(Error::Blocked(_))));
        assert_eq!(std::fs::read(&f).unwrap(), other, "newer file was not overwritten");
    }

    #[test]
    fn save_as_never_overwrites() {
        let (t, f, _b) = setup();
        let mut s = EditSession::open(&Synth, &f).unwrap();
        assert!(s.save_as(&t.path().join("copy")).is_err(), "no changes yet");
        s.stage(ch("7")).unwrap();
        assert!(s.save_as(&f).is_err(), "cannot overwrite the original");
        let copy = t.path().join("copy");
        s.save_as(&copy).unwrap();
        assert!(s.save_as(&copy).is_err(), "cannot overwrite an existing file");
        assert_eq!(std::fs::read(&f).unwrap(), sample());
        Synth.validate(&std::fs::read(&copy).unwrap()).unwrap();
    }

    #[test]
    fn game_process_detection() {
        assert_eq!(running_game_in(&["chrome.exe".into(), "RDR2.exe".into()]).as_deref(), Some("RDR2.exe"));
        assert!(running_game_in(&["chrome.exe".into()]).is_none());
    }
}
