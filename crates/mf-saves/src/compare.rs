//! File-level comparison of two saves of the same adapter. Encrypted data is compared byte for byte
//! only; ModForge never claims to know which game values changed.
use crate::adapters::SaveAdapter;
use crate::model::*;
use mf_core::{Error, IoContext, Result};
use serde::Serialize;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldDiff {
    pub label: String,
    pub a: Option<String>,
    pub b: Option<String>,
    pub changed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PayloadDiff {
    pub offset: u64,
    pub compared_bytes: u64,
    pub differing_bytes: u64,
    pub first_difference: Option<u64>,
    pub length_a: u64,
    pub length_b: u64,
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    pub adapter_id: String,
    pub game_name: String,
    pub identical: bool,
    pub size_a: u64,
    pub size_b: u64,
    pub hash_a: String,
    pub hash_b: String,
    pub header: Vec<FieldDiff>,
    pub payload: PayloadDiff,
    pub unreadable: Vec<String>,
}

pub fn compare(adapter: &dyn SaveAdapter, a: &Path, b: &Path) -> Result<Comparison> {
    let ia = adapter.inspect(a)?;
    let ib = adapter.inspect(b)?;
    if ia.identified == Identified::NoMatch || ib.identified == Identified::NoMatch {
        return Err(Error::Invalid("One of these files does not match this game's save format, so they cannot be compared.".into()));
    }
    let (hash_a, size_a) = mf_backup::util::hash_file(a)?;
    let (hash_b, size_b) = mf_backup::util::hash_file(b)?;

    let find = |i: &Inspection, label: &str| i.sections.iter().find(|s| s.group == "header" && s.label == label).and_then(|s| s.value.clone());
    let labels: Vec<String> = ia.sections.iter().filter(|s| s.group == "header").map(|s| s.label.clone()).collect();
    let header: Vec<FieldDiff> = labels
        .into_iter()
        .map(|l| {
            let (x, y) = (find(&ia, &l), find(&ib, &l));
            FieldDiff { changed: x != y, label: l, a: x, b: y }
        })
        .collect();

    // Payload starts after the header when the adapter reads one; otherwise the whole file is compared.
    let has_header = !header.is_empty();
    let offset: u64 = if has_header { 0x108 } else { 0 };
    let (differing, compared, first) = diff_bytes(a, b, offset)?;
    let la = size_a.saturating_sub(offset);
    let lb = size_b.saturating_sub(offset);
    let extra = la.abs_diff(lb);
    let note = if has_header {
        "The game data is encrypted. Only a byte-by-byte difference can be shown, not which game values changed."
    } else {
        "This format's header is not validated, so the whole file was compared byte by byte."
    };
    let mut unreadable = Vec::new();
    unreadable.push(if has_header { "Encrypted game data: cannot be compared field by field".into() } else { "File contents: no validated reader, cannot be compared field by field".to_string() });

    Ok(Comparison {
        adapter_id: adapter.id().into(),
        game_name: adapter.game_name().into(),
        identical: hash_a == hash_b,
        size_a, size_b, hash_a, hash_b, header,
        payload: PayloadDiff { offset, compared_bytes: compared, differing_bytes: differing + extra, first_difference: first, length_a: la, length_b: lb, note: note.into() },
        unreadable,
    })
}

fn diff_bytes(a: &Path, b: &Path, offset: u64) -> Result<(u64, u64, Option<u64>)> {
    let open = |p: &Path| -> Result<BufReader<std::fs::File>> {
        let mut f = std::fs::File::open(p).ctx(|| format!("Could not open {}", p.display()))?;
        f.seek(SeekFrom::Start(offset)).ctx(|| "Could not read the file".into())?;
        Ok(BufReader::new(f))
    };
    let (mut ra, mut rb) = (open(a)?, open(b)?);
    let (mut ba, mut bb) = (vec![0u8; 64 * 1024], vec![0u8; 64 * 1024]);
    let (mut differing, mut compared, mut first, mut pos) = (0u64, 0u64, None, 0u64);
    loop {
        let na = read_full(&mut ra, &mut ba)?;
        let nb = read_full(&mut rb, &mut bb)?;
        let n = na.min(nb);
        for i in 0..n {
            if ba[i] != bb[i] {
                differing += 1;
                first.get_or_insert(offset + pos + i as u64);
            }
        }
        compared += n as u64;
        pos += n as u64;
        if na < ba.len() || nb < bb.len() {
            break;
        }
    }
    Ok((differing, compared, first))
}

fn read_full(r: &mut impl Read, buf: &mut [u8]) -> Result<usize> {
    let mut got = 0;
    while got < buf.len() {
        let n = r.read(&mut buf[got..]).ctx(|| "Could not read the file".into())?;
        if n == 0 { break; }
        got += n;
    }
    Ok(got)
}
