//! A shareable detection report. It describes what ModForge saw, so wrong assumptions can be corrected.
//! It never contains save contents, and the Windows user name is removed from paths.
use crate::service::inspect;
use mf_core::Result;
use mf_db::Db;

/// Replace the user-name segment of `...\Users\<name>\...` so a report can be shared safely.
pub fn redact_path(p: &str) -> String {
    let norm = p.replace('/', "\\");
    let lower = norm.to_ascii_lowercase();
    if let Some(i) = lower.find("\\users\\") {
        let start = i + "\\users\\".len();
        let end = norm[start..].find('\\').map(|e| start + e).unwrap_or(norm.len());
        return format!("{}<user>{}", &norm[..start], &norm[end..]);
    }
    norm
}

pub fn build(db: &Db, app_version: &str, now_iso: &str) -> Result<String> {
    let saves = db.list_saves()?;
    let mut out = String::new();
    out.push_str(&format!("ModForge Save Studio detection report\nModForge {app_version} - generated {now_iso}\n"));
    out.push_str("Contains file metadata only. No save contents. Windows user name removed from paths.\n");
    out.push_str(&format!("Saves tracked: {}\n\n", saves.len()));
    for s in &saves {
        out.push_str(&format!("== {} ==\n", s.name));
        out.push_str(&format!("platform: {}\ngame (as detected/assigned): {}\norigin: {}\nsize: {} bytes\nblake3: {}\npath: {}\n", s.platform, s.game_id, s.origin, s.size, s.blake3, redact_path(&s.path)));
        out.push_str(&format!("identified: {}\n", s.identified));
        if !s.note.is_empty() { out.push_str(&format!("note: {}\n", s.note)); }
        if s.missing { out.push_str("on disk: NO (missing)\n"); }
        match inspect(db, &s.id) {
            Ok((_, i)) => {
                out.push_str(&format!("adapter: {} / reason: {}\n", i.adapter_id, i.reason));
                for sec in &i.sections {
                    out.push_str(&format!("  [{}] {} = {} ({:?}){}\n", sec.group, sec.label, sec.value.clone().unwrap_or_else(|| "-".into()), sec.status,
                        sec.note.as_ref().map(|n| format!(" - {n}")).unwrap_or_default()));
                }
            }
            Err(e) => out.push_str(&format!("inspect failed: {e}\n")),
        }
        out.push('\n');
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn redacts_user_names() {
        assert_eq!(redact_path(r"C:\Users\Joe\Documents\Rockstar Games\GTA V\Profiles\ABC\SGTA50000"), r"C:\Users\<user>\Documents\Rockstar Games\GTA V\Profiles\ABC\SGTA50000");
        assert_eq!(redact_path("c:/users/Joe Bloggs/x"), r"c:\users\<user>\x");
        assert_eq!(redact_path(r"D:\Games\save"), r"D:\Games\save");
        assert_eq!(redact_path(r"C:\Users\Joe"), r"C:\Users\<user>");
    }
}
