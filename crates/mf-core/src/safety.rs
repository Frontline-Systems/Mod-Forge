//! Path validation shared by every service that touches the filesystem.
use crate::{Error, IoContext, Result};
use std::path::{Component, Path, PathBuf};

/// The path must be absolute and free of `.`/`..` components and NUL bytes.
pub fn require_clean_absolute(p: &Path, what: &str) -> Result<()> {
    if p.as_os_str().is_empty() {
        return Err(Error::Invalid(format!("{what} is empty")));
    }
    if p.to_string_lossy().contains('\0') {
        return Err(Error::Invalid(format!("{what} contains an invalid character")));
    }
    if !p.is_absolute() {
        return Err(Error::Invalid(format!("{what} must be an absolute path")));
    }
    if p.components().any(|c| matches!(c, Component::ParentDir | Component::CurDir)) {
        return Err(Error::Invalid(format!("{what} must not contain '.' or '..' segments")));
    }
    Ok(())
}

fn strip_verbatim(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy().into_owned();
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        let b = rest.as_bytes();
        if b.len() >= 2 && b[1] == b':' {
            return PathBuf::from(rest);
        }
    }
    p
}

/// Canonicalise (resolving symlinks) and drop the Windows `\\?\` prefix.
pub fn canonical(p: &Path) -> Result<PathBuf> {
    std::fs::canonicalize(p)
        .map(strip_verbatim)
        .ctx(|| format!("Could not resolve {}", p.display()))
}

/// Why a path must never be written to by ModForge, if it must not.
/// This guards backup destinations and restore targets.
pub fn protected_write_reason(p: &Path) -> Option<String> {
    if p.parent().is_none() {
        return Some("it is the root of a drive".into());
    }
    if cfg!(windows) {
        let root = std::env::var("SYSTEMROOT").unwrap_or_else(|_| r"C:\Windows".into()).to_lowercase();
        let lower = p.to_string_lossy().to_lowercase().replace('/', "\\");
        let root = root.trim_end_matches('\\');
        if lower == root || lower.starts_with(&format!("{root}\\")) {
            return Some("it is inside the Windows system folder".into());
        }
    } else {
        for dir in ["/bin", "/boot", "/dev", "/etc", "/lib", "/proc", "/sbin", "/sys", "/usr"] {
            if p.starts_with(dir) {
                return Some("it is inside a system folder".into());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_relative_and_parent() {
        assert!(require_clean_absolute(Path::new("relative/x"), "p").is_err());
        let abs = if cfg!(windows) { r"C:\a\..\b" } else { "/a/../b" };
        assert!(require_clean_absolute(Path::new(abs), "p").is_err());
        let ok = if cfg!(windows) { r"C:\a\b" } else { "/a/b" };
        assert!(require_clean_absolute(Path::new(ok), "p").is_ok());
    }
    #[test]
    fn protects_roots_and_system() {
        let root = if cfg!(windows) { r"C:\" } else { "/" };
        assert!(protected_write_reason(Path::new(root)).is_some());
        let sys = if cfg!(windows) { r"C:\Windows\System32" } else { "/etc/x" };
        assert!(protected_write_reason(Path::new(sys)).is_some());
    }
}
