//! Side-by-side comparison of a game file with its original. Reads only.
//!
//! "Original" means a copy ModForge itself holds: the safety backup taken before ModForge replaced the file, or else the newest
//! backup the user made that contains this file. If ModForge has no such copy it says so; it never guesses what the stock file was.
use crate::explorer::{norm_key, resolve};
use mf_backup::util::{hash_file, safe_join};
use mf_backup::{Manifest, DATA_DIR};
use mf_core::{Error, Result};
use mf_db::Db;
use serde::Serialize;
use std::path::{Path, PathBuf};

const MAX_TEXT_BYTES: u64 = 1024 * 1024;
const MAX_DIFF_CELLS: usize = 4_000_000;
const CONTEXT: usize = 3;
const MAX_DIFF_LINES: usize = 3000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Side {
    pub exists: bool,
    pub size: u64,
    pub blake3: String,
    pub modified: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffLine {
    /// "same", "add" (only in the current file), "del" (only in the original) or "gap" (unchanged lines hidden; `text` says how many).
    pub kind: &'static str,
    pub left: Option<u32>,
    pub right: Option<u32>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    pub rel: String,
    pub current: Side,
    pub original: Option<Side>,
    /// Plain-language description of where the original came from.
    pub original_source: String,
    pub managed_by: Option<String>,
    /// What ModForge recorded when it wrote this file, and whether the file still matches.
    pub recorded_blake3: Option<String>,
    pub matches_recorded: Option<bool>,
    /// "identical", "modified", "missing", "added-by-mod" or "no-original".
    pub verdict: &'static str,
    pub summary: String,
    pub diff: Option<Vec<DiffLine>>,
    pub diff_note: Option<String>,
}

fn side_of(p: &Path) -> Side {
    match std::fs::symlink_metadata(p) {
        Ok(m) if m.is_file() => {
            let (h, s) = hash_file(p).unwrap_or_default();
            let modified = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64);
            Side { exists: true, size: s, blake3: h, modified }
        }
        _ => Side { exists: false, size: 0, blake3: String::new(), modified: None },
    }
}

/// Where ModForge holds an original copy of `path`: (file in a backup, size, hash, description).
fn find_original(db: &Db, path: &str, replaced_backup: Option<&str>) -> Result<Option<(PathBuf, u64, String, String)>> {
    let key = norm_key(path);
    let lookup = |bid: &str| -> Option<(PathBuf, u64, String, String, String)> {
        let rec = db.get_backup(bid).ok()?;
        let dir = PathBuf::from(&rec.dest_path);
        let m = Manifest::read(&dir).ok()?;
        let e = m.entries.iter().find(|e| norm_key(&e.original) == key)?;
        let file = safe_join(&dir.join(DATA_DIR), &e.rel).ok()?;
        file.is_file().then(|| (file, e.size, e.blake3.clone(), rec.kind.clone(), rec.created_at.clone()))
    };
    if let Some(bid) = replaced_backup {
        if let Some((f, s, h, _, at)) = lookup(bid) {
            return Ok(Some((f, s, h, format!("The safety backup ModForge took before it replaced this file ({at})."))));
        }
    }
    let mut backups = db.list_backups()?;
    backups.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    for b in backups {
        if let Some((f, s, h, kind, at)) = lookup(&b.id) {
            let what = if kind == "safety" { "a safety backup" } else { "a backup you made" };
            return Ok(Some((f, s, h, format!("The newest backup that contains this file: {what} from {at}."))));
        }
    }
    Ok(None)
}

fn read_text(p: &Path) -> Option<Vec<String>> {
    let md = std::fs::metadata(p).ok()?;
    if md.len() > MAX_TEXT_BYTES { return None; }
    let b = std::fs::read(p).ok()?;
    if b.iter().take(8192).any(|c| *c == 0) { return None; }
    let s = String::from_utf8(b).ok()?;
    Some(s.lines().map(|l| l.to_string()).collect())
}

/// Line diff (original = left, current = right). Unchanged runs longer than the context are collapsed into one "gap" row.
pub fn diff_lines(left: &[String], right: &[String]) -> Result<Vec<DiffLine>> {
    let pre = left.iter().zip(right).take_while(|(a, b)| a == b).count();
    let suf = left[pre..].iter().rev().zip(right[pre..].iter().rev()).take_while(|(a, b)| a == b).count();
    let (l, r) = (&left[pre..left.len() - suf], &right[pre..right.len() - suf]);
    if l.len().saturating_mul(r.len()) > MAX_DIFF_CELLS {
        return Err(Error::Blocked("The two versions differ too much to line them up here. Compare the checksums, or export both copies.".into()));
    }
    let (n, m) = (l.len(), r.len());
    let w = m + 1;
    let mut t = vec![0u32; (n + 1) * w];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            t[i * w + j] = if l[i] == r[j] { t[(i + 1) * w + j + 1] + 1 } else { t[(i + 1) * w + j].max(t[i * w + j + 1]) };
        }
    }
    let mut ops: Vec<DiffLine> = Vec::new();
    for i in 0..pre { ops.push(DiffLine { kind: "same", left: Some(i as u32 + 1), right: Some(i as u32 + 1), text: left[i].clone() }); }
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && l[i] == r[j] {
            ops.push(DiffLine { kind: "same", left: Some((pre + i) as u32 + 1), right: Some((pre + j) as u32 + 1), text: l[i].clone() });
            i += 1; j += 1;
        } else if i < n && (j == m || t[(i + 1) * w + j] >= t[i * w + j + 1]) {
            ops.push(DiffLine { kind: "del", left: Some((pre + i) as u32 + 1), right: None, text: l[i].clone() });
            i += 1;
        } else {
            ops.push(DiffLine { kind: "add", left: None, right: Some((pre + j) as u32 + 1), text: r[j].clone() });
            j += 1;
        }
    }
    for k in 0..suf {
        let (a, b) = (left.len() - suf + k, right.len() - suf + k);
        ops.push(DiffLine { kind: "same", left: Some(a as u32 + 1), right: Some(b as u32 + 1), text: left[a].clone() });
    }
    // Collapse unchanged runs.
    let changed: Vec<bool> = ops.iter().map(|o| o.kind != "same").collect();
    let near = |idx: usize| -> bool { (idx.saturating_sub(CONTEXT)..=(idx + CONTEXT).min(ops.len() - 1)).any(|k| changed[k]) };
    let mut out: Vec<DiffLine> = Vec::new();
    let mut hidden = 0usize;
    for (idx, op) in ops.iter().enumerate() {
        if op.kind == "same" && !near(idx) { hidden += 1; continue; }
        if hidden > 0 { out.push(DiffLine { kind: "gap", left: None, right: None, text: format!("{hidden} unchanged line(s)") }); hidden = 0; }
        if out.len() >= MAX_DIFF_LINES { out.push(DiffLine { kind: "gap", left: None, right: None, text: "Only the first changes are shown".into() }); return Ok(out); }
        out.push(op.clone());
    }
    if hidden > 0 { out.push(DiffLine { kind: "gap", left: None, right: None, text: format!("{hidden} unchanged line(s)") }); }
    Ok(out)
}

pub fn compare(db: &Db, root: &Path, rel: &str) -> Result<Comparison> {
    let path = resolve(root, rel)?;
    let path_s = path.to_string_lossy().into_owned();
    let current = side_of(&path);
    let managed = db.managed_by_path(&path_s)?;
    let managed_by = managed.as_ref().map(|m| if m.owner_kind == "mod" { "A mod installed by ModForge".to_string() } else { "ModForge mods folder".to_string() });
    let (recorded, matches_recorded) = match &managed {
        Some(m) if m.state == "done" => (Some(m.blake3.clone()), Some(current.exists && current.blake3 == m.blake3)),
        _ => (None, None),
    };
    let found = find_original(db, &path_s, managed.as_ref().and_then(|m| m.replaced_backup_id.as_deref()))?;
    let mut cmp = Comparison {
        rel: rel.to_string(), current: current.clone(), original: None, original_source: String::new(), managed_by, recorded_blake3: recorded,
        matches_recorded, verdict: "no-original", summary: String::new(), diff: None, diff_note: None,
    };
    let Some((orig_file, osize, ohash, source)) = found else {
        if managed.as_ref().map(|m| m.replaced_backup_id.is_none()).unwrap_or(false) {
            cmp.verdict = "added-by-mod";
            cmp.summary = "ModForge created this file; nothing was here before, so there is no original to compare with.".into();
        } else {
            cmp.summary = "ModForge has no saved copy of the original of this file, so it cannot show what changed. Back the file up before changing it to be able to compare later.".into();
        }
        return Ok(cmp);
    };
    cmp.original = Some(Side { exists: true, size: osize, blake3: ohash.clone(), modified: None });
    cmp.original_source = source;
    if !current.exists {
        cmp.verdict = "missing";
        cmp.summary = "The file is not in the game folder now. The original copy is still held by ModForge and can be restored.".into();
        return Ok(cmp);
    }
    if current.blake3 == ohash {
        cmp.verdict = "identical";
        cmp.summary = "The file is identical to the original.".into();
        return Ok(cmp);
    }
    cmp.verdict = "modified";
    cmp.summary = format!("The file differs from the original ({} bytes now, {} bytes originally).", current.size, osize);
    match (read_text(&orig_file), read_text(&path)) {
        (Some(l), Some(r)) => match diff_lines(&l, &r) {
            Ok(d) => cmp.diff = Some(d),
            Err(e) => cmp.diff_note = Some(e.to_string()),
        },
        _ => cmp.diff_note = Some("This is not a small text file, so only the checksums and sizes are compared. ModForge does not decode game asset formats.".into()),
    }
    Ok(cmp)
}
