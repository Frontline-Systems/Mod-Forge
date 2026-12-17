use std::path::Path;

/// Free bytes on the drive that holds `path` (or its nearest existing parent).
/// `None` when it cannot be determined; callers then skip the check and say so.
pub fn available(path: &Path) -> Option<u64> {
    let mut cur = path;
    loop {
        if cur.exists() {
            return fs4::available_space(cur).ok();
        }
        cur = cur.parent()?;
    }
}
