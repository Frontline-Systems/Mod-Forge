use mf_core::{Error, IoContext, Result};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const BUF: usize = 1024 * 1024;

pub fn modified_unix(meta: &std::fs::Metadata) -> Option<i64> {
    meta.modified().ok()?.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs() as i64)
}

/// Hash a file without loading it into memory.
pub fn hash_file(path: &Path) -> Result<(String, u64)> {
    let mut f = File::open(path).ctx(|| format!("Could not read {}", path.display()))?;
    let mut h = blake3::Hasher::new();
    let mut buf = vec![0u8; BUF];
    let mut total = 0u64;
    loop {
        let n = f.read(&mut buf).ctx(|| format!("Could not read {}", path.display()))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        total += n as u64;
    }
    Ok((h.finalize().to_hex().to_string(), total))
}

/// Copy `src` to a brand-new `dst`, hashing the bytes that were read. Fails if
/// `dst` already exists, so it can never overwrite anything.
pub fn copy_hashed(src: &Path, dst: &Path) -> Result<(String, u64, Option<i64>)> {
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent).ctx(|| format!("Could not create {}", parent.display()))?;
    }
    let mut input = File::open(src).ctx(|| format!("Could not read {}", src.display()))?;
    let meta = input.metadata().ctx(|| format!("Could not read {}", src.display()))?;
    let mut out = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dst)
        .ctx(|| format!("Could not create {}", dst.display()))?;
    let mut h = blake3::Hasher::new();
    let mut buf = vec![0u8; BUF];
    let mut total = 0u64;
    loop {
        let n = input.read(&mut buf).ctx(|| format!("Could not read {}", src.display()))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        out.write_all(&buf[..n]).ctx(|| format!("Could not write {}", dst.display()))?;
        total += n as u64;
    }
    out.sync_all().ctx(|| format!("Could not flush {}", dst.display()))?;
    if let Ok(m) = meta.modified() {
        let _ = out.set_modified(m); // best effort
    }
    Ok((h.finalize().to_hex().to_string(), total, modified_unix(&meta)))
}

/// Turn a manifest `rel` into a path under `base`, refusing anything that could
/// escape it (`..`, absolute paths, drive letters, backslashes).
pub fn safe_join(base: &Path, rel: &str) -> Result<PathBuf> {
    if rel.is_empty() {
        return Err(Error::Invalid("The backup contains an empty file path".into()));
    }
    let mut p = base.to_path_buf();
    for seg in rel.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." || seg.contains(['\\', ':', '\0']) {
            return Err(Error::Blocked(format!("The backup contains an unsafe path ({rel:?}) and was not used")));
        }
        p.push(seg);
    }
    Ok(p)
}

/// Canonicalise the nearest existing ancestor and re-append the rest, so a
/// folder that does not exist yet can still be compared with real paths.
pub fn resolve_future(path: &Path) -> PathBuf {
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    let mut cur = path.to_path_buf();
    loop {
        if cur.exists() {
            let mut base = mf_core::safety::canonical(&cur).unwrap_or(cur);
            for seg in rest.iter().rev() {
                base.push(seg);
            }
            return base;
        }
        match (cur.file_name().map(|s| s.to_os_string()), cur.parent().map(|p| p.to_path_buf())) {
            (Some(name), Some(parent)) => {
                rest.push(name);
                cur = parent;
            }
            _ => return path.to_path_buf(),
        }
    }
}
