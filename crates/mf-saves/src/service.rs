//! Save Studio operations. Originals are only ever read. ModForge writes exactly three kinds of
//! files: copies it makes on import (its own folder), exports to a folder the user chose, and
//! backups made by the shared backup engine.
use crate::adapters::{self, SaveAdapter, MAX_SAVE_BYTES};
use crate::compare::{self, Comparison};
use crate::model::*;
use crate::pc;
use mf_core::{ids, safety, time, Error, Result};
use mf_db::{Db, SaveRecord};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanFolder {
    pub game_id: String,
    pub game_name: String,
    pub path: String,
    pub exists: bool,
    pub found: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub folders: Vec<ScanFolder>,
    pub new_saves: usize,
    pub updated: usize,
    pub now_missing: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Exported {
    pub dest: String,
    pub size: u64,
    pub blake3: String,
    pub exported_at: String,
}

fn name_of(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn record_for(adapter: &dyn SaveAdapter, path: &Path, origin: &str, imported_from: Option<&str>) -> Result<SaveRecord> {
    let meta = std::fs::metadata(path).map_err(|e| Error::Io { context: format!("Could not read {}", path.display()), source: e })?;
    let insp = adapter.inspect(path)?;
    let (hash, size) = mf_backup::util::hash_file(path)?;
    Ok(SaveRecord {
        id: ids::new_id(),
        platform: adapter.platform().as_str().into(),
        game_id: adapter.game_id().into(),
        adapter_id: adapter.id().into(),
        name: name_of(path),
        path: path.to_string_lossy().into_owned(),
        origin: origin.into(),
        imported_from: imported_from.map(str::to_string),
        size: size as i64,
        blake3: hash,
        modified: mf_backup::util::modified_unix(&meta),
        identified: insp.identified.as_str().into(),
        note: insp.reason,
        missing: false,
        first_seen_at: String::new(),
        last_seen_at: String::new(),
    })
}

/// Look in the default folders (and one extra folder the user chose) and record what is there.
/// Read-only: nothing is copied or changed.
pub fn scan(db: &Db, documents: Option<&Path>, extra: Option<(&str, &Path)>) -> Result<ScanReport> {
    scan_filtered(db, documents, extra, None)
}

/// Like [`scan`], but the default folders of only one game are looked at when `only` is set.
pub fn scan_filtered(db: &Db, documents: Option<&Path>, extra: Option<(&str, &Path)>, only: Option<&str>) -> Result<ScanReport> {
    let mut targets: Vec<(String, String, PathBuf, bool)> = Vec::new();
    if let Some(d) = documents {
        for c in pc::candidates(d) {
            if only.map(|g| g == c.game_id).unwrap_or(true) {
                targets.push((c.game_id, c.name, c.path, c.exists));
            }
        }
    }
    if let Some((game, dir)) = extra {
        safety::require_clean_absolute(dir, "The folder")?;
        let def = pc::GAMES.iter().find(|g| g.game_id == game).ok_or_else(|| Error::Invalid("Choose a supported game for that folder".into()))?;
        if !dir.is_dir() {
            return Err(Error::Invalid("That folder does not exist".into()));
        }
        targets.push((def.game_id.into(), def.name.into(), dir.to_path_buf(), true));
    }
    let (mut folders, mut new_saves, mut updated) = (Vec::new(), 0, 0);
    for (game_id, name, path, exists) in targets {
        let mut found = 0;
        if exists {
            let adapter = adapters::pc_for_game(&game_id).ok_or_else(|| Error::Invalid("Unknown game".into()))?;
            for f in pc::find_saves(&game_id, &path)? {
                let rec = record_for(adapter.as_ref(), &f, "scan", None)?;
                let (_, is_new) = db.upsert_save(&rec)?;
                if is_new { new_saves += 1 } else { updated += 1 }
                found += 1;
            }
        }
        folders.push(ScanFolder { game_id, game_name: name, path: path.to_string_lossy().into_owned(), exists, found });
    }
    let mut now_missing = 0;
    for s in db.list_saves()? {
        let gone = !Path::new(&s.path).is_file();
        if gone != s.missing {
            db.set_save_missing(&s.id, gone)?;
        }
        if gone { now_missing += 1 }
    }
    db.add_save_event(None, "scan", &format!("Scan: {new_saves} new, {updated} already known, {now_missing} missing"))?;
    Ok(ScanReport { folders, new_saves, updated, now_missing })
}

/// Copy a save file into ModForge's own imports folder and record it. The original is untouched.
pub fn import(db: &Db, imports_root: &Path, src: &Path, platform: Platform, game_id: Option<&str>) -> Result<SaveRecord> {
    safety::require_clean_absolute(src, "The save file")?;
    let meta = std::fs::symlink_metadata(src).map_err(|e| Error::Io { context: format!("Could not read {}", src.display()), source: e })?;
    if !meta.is_file() {
        return Err(Error::Invalid("Choose a single save file (not a folder or a shortcut)".into()));
    }
    if meta.len() == 0 || meta.len() > MAX_SAVE_BYTES {
        return Err(Error::Invalid("That file is empty or larger than the 256 MiB limit for saves".into()));
    }
    let adapter: Box<dyn SaveAdapter> = match platform {
        Platform::Pc => {
            let g = game_id.ok_or_else(|| Error::Invalid("Choose which game and edition this save is for".into()))?;
            let a = adapters::pc_for_game(g).ok_or_else(|| Error::Invalid("Unknown PC game".into()))?;
            let insp = a.inspect(src)?;
            if insp.identified == Identified::NoMatch {
                return Err(Error::Invalid(format!("That file is not a {} save. {}", a.game_name(), insp.reason)));
            }
            a
        }
        Platform::Ps5 => adapters::ps5_for(src),
    };
    let id = ids::new_id();
    let dir = imports_root.join(&id);
    std::fs::create_dir_all(&dir).map_err(|e| Error::Io { context: "Could not create the imports folder".into(), source: e })?;
    let dest = dir.join(name_of(src));
    let done = (|| -> Result<()> {
        let (h, _, _) = mf_backup::util::copy_hashed(src, &dest)?;
        let (check, _) = mf_backup::util::hash_file(&dest)?;
        if check != h {
            return Err(Error::Verification("The imported copy did not match the original".into()));
        }
        Ok(())
    })();
    if let Err(e) = done {
        let _ = std::fs::remove_dir_all(&dir); // our own incomplete import
        return Err(e);
    }
    let mut rec = record_for(adapter.as_ref(), &dest, "import", Some(&src.to_string_lossy()))?;
    rec.id = id;
    let (rec, _) = db.upsert_save(&rec)?;
    db.add_save_event(Some(&rec.id), "import", &format!("Imported {} ({})", rec.name, adapter.game_name()))?;
    Ok(rec)
}

/// Write a copy to a folder the user chose. Never overwrites, never writes into the game's own save area.
pub fn export(db: &Db, id: &str, dest_dir: &Path, blocked: &[PathBuf]) -> Result<Exported> {
    let rec = db.get_save(id)?;
    let src = PathBuf::from(&rec.path);
    if !src.is_file() {
        return Err(Error::NotFound("That save file is no longer there".into()));
    }
    safety::require_clean_absolute(dest_dir, "The export folder")?;
    if let Some(why) = safety::protected_write_reason(dest_dir) {
        return Err(Error::Blocked(format!("You cannot export there because {why}")));
    }
    if !dest_dir.is_dir() {
        return Err(Error::Invalid("The export folder does not exist".into()));
    }
    let target = mf_backup::util::resolve_future(dest_dir);
    for b in blocked {
        if target.starts_with(mf_backup::util::resolve_future(b)) {
            return Err(Error::Blocked("Export outside the game's save folders. Writing there could replace a real save.".into()));
        }
    }
    let dest = dest_dir.join(&rec.name);
    if dest.exists() {
        return Err(Error::Blocked(format!("{} already exists there. Nothing was overwritten.", dest.display())));
    }
    let (hash, size, _) = mf_backup::util::copy_hashed(&src, &dest)?;
    let (check, _) = mf_backup::util::hash_file(&dest)?;
    if check != hash {
        let _ = std::fs::remove_file(&dest); // our own incomplete export
        return Err(Error::Verification("The exported copy did not match the original and was removed".into()));
    }
    db.add_save_event(Some(id), "export", &format!("Exported {}", rec.name))?;
    Ok(Exported { dest: dest.to_string_lossy().into_owned(), size, blake3: hash, exported_at: time::now_iso() })
}

fn adapter_of(rec: &SaveRecord) -> Result<Box<dyn SaveAdapter>> {
    adapters::by_id(&rec.adapter_id).ok_or_else(|| Error::Invalid("This save was recorded by a newer ModForge".into()))
}

/// Re-read the file now and refresh the record. Reports a missing file instead of showing stale data.
pub fn inspect(db: &Db, id: &str) -> Result<(SaveRecord, Inspection)> {
    let rec = db.get_save(id)?;
    let path = PathBuf::from(&rec.path);
    if !path.is_file() {
        db.set_save_missing(id, true)?;
        return Err(Error::NotFound("That save file is no longer where ModForge found it".into()));
    }
    let adapter = adapter_of(&rec)?;
    let fresh = record_for(adapter.as_ref(), &path, &rec.origin, rec.imported_from.as_deref())?;
    let (rec, _) = db.upsert_save(&SaveRecord { id: rec.id.clone(), ..fresh })?;
    let insp = adapter.inspect(&path)?;
    Ok((rec, insp))
}

pub fn compare_saved(db: &Db, a: &str, b: &str) -> Result<Comparison> {
    let (ra, rb) = (db.get_save(a)?, db.get_save(b)?);
    if ra.id == rb.id {
        return Err(Error::Invalid("Choose two different saves".into()));
    }
    if ra.adapter_id != rb.adapter_id {
        return Err(Error::Invalid(format!(
            "These saves are from different games, editions or platforms ({} and {}). ModForge does not treat different formats as equivalent.",
            ra.adapter_id, rb.adapter_id
        )));
    }
    let adapter = adapter_of(&ra)?;
    compare::compare(adapter.as_ref(), Path::new(&ra.path), Path::new(&rb.path))
}

/// Forget a save. A scanned save's file is never touched. An imported save's copy is ModForge's own and is deleted.
pub fn remove(db: &Db, imports_root: &Path, id: &str) -> Result<()> {
    let rec = db.get_save(id)?;
    if rec.origin == "import" {
        let dir = imports_root.join(&rec.id);
        let root = safety::canonical(imports_root)?;
        if dir.is_dir() && safety::canonical(&dir)?.starts_with(&root) && safety::canonical(&dir)? != root {
            std::fs::remove_dir_all(&dir).map_err(|e| Error::Io { context: "Could not delete the imported copy".into(), source: e })?;
        }
    }
    db.delete_save(id)?;
    db.add_save_event(None, "remove", &format!("Removed {} from Save Studio", rec.name))?;
    Ok(())
}

/// A bounded, read-only window onto a save file for the hex viewer.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HexView {
    pub offset: u64,
    pub file_size: u64,
    pub rows: Vec<HexRow>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HexRow {
    pub offset: u64,
    pub hex: String,
    pub ascii: String,
}

pub const HEX_MAX_BYTES: usize = 4096;

pub fn hex_view(db: &Db, id: &str, offset: u64, length: usize) -> Result<HexView> {
    use std::io::{Read, Seek, SeekFrom};
    let rec = db.get_save(id)?;
    let path = PathBuf::from(&rec.path);
    let meta = std::fs::metadata(&path).map_err(|_| Error::NotFound("That save file is no longer there".into()))?;
    if !meta.is_file() {
        return Err(Error::Invalid("Save Studio only reads files".into()));
    }
    let length = length.clamp(16, HEX_MAX_BYTES);
    let size = meta.len();
    let offset = offset.min(size.saturating_sub(1)) / 16 * 16;
    let mut f = std::fs::File::open(&path).map_err(|e| Error::Io { context: "Could not open the save".into(), source: e })?;
    f.seek(SeekFrom::Start(offset)).map_err(|e| Error::Io { context: "Could not read the save".into(), source: e })?;
    let mut buf = vec![0u8; length.min((size - offset) as usize)];
    f.read_exact(&mut buf).map_err(|e| Error::Io { context: "Could not read the save".into(), source: e })?;
    let rows = buf
        .chunks(16)
        .enumerate()
        .map(|(i, c)| HexRow {
            offset: offset + (i * 16) as u64,
            hex: c.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" "),
            ascii: c.iter().map(|&b| if (0x20..0x7f).contains(&b) { b as char } else { '.' }).collect(),
        })
        .collect();
    Ok(HexView { offset, file_size: size, rows })
}

/// A second, independent copy of a save inside ModForge's own imports folder. The game's folder is never written.
pub fn duplicate(db: &Db, imports_root: &Path, id: &str) -> Result<SaveRecord> {
    let rec = db.get_save(id)?;
    let platform = if rec.platform == "ps5" { Platform::Ps5 } else { Platform::Pc };
    let src = PathBuf::from(&rec.path);
    if !src.is_file() {
        return Err(Error::NotFound("That save file is no longer there".into()));
    }
    let new = import(db, imports_root, &src, platform, Some(&rec.game_id))?;
    db.add_save_event(Some(&new.id), "import", &format!("Duplicated {} into ModForge's own folder", rec.name))?;
    Ok(new)
}

/// Compare a save with the copy of it held in one of its backups (single-file backups only).
pub fn compare_with_backup(db: &Db, save_id: &str, backup_dir: &Path) -> Result<Comparison> {
    let rec = db.get_save(save_id)?;
    let m = mf_backup::Manifest::read(backup_dir)?;
    let entry = m.entries.iter().find(|e| e.original.eq_ignore_ascii_case(&rec.path)).or_else(|| (m.entries.len() == 1).then(|| &m.entries[0]))
        .ok_or_else(|| Error::NotFound("This backup does not hold a copy of that save".into()))?;
    let file = backup_dir.join(mf_backup::DATA_DIR).join(entry.rel.replace('/', std::path::MAIN_SEPARATOR_STR));
    if !file.is_file() {
        return Err(Error::NotFound("The backup's copy of the save is missing".into()));
    }
    let adapter = adapter_of(&rec)?;
    compare::compare(adapter.as_ref(), Path::new(&rec.path), &file)
}
