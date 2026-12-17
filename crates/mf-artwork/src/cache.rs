use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Entry {
    pub sha: String,
    pub ext: String,
    pub provider: String,
    pub url: String,
    pub fetched_at: u64,
    /// Picked by the user from the alternatives. Automatic refreshes never replace these.
    pub chosen: bool,
}

#[derive(Serialize, Deserialize, Default)]
struct Index {
    games: BTreeMap<String, BTreeMap<String, Entry>>,
    /// "game|kind|provider" -> when the provider last said it has none. Avoids asking again for a day.
    misses: BTreeMap<String, u64>,
    /// provider -> unix time before which it must not be called (rate limited).
    blocked: BTreeMap<String, u64>,
}

const MISS_TTL: u64 = 24 * 3600;

/// Images are stored once by content hash, so the same picture is never kept twice.
pub struct Cache {
    dir: PathBuf,
    idx: Mutex<Index>,
}

impl Cache {
    pub fn open(dir: &Path) -> std::io::Result<Cache> {
        std::fs::create_dir_all(dir.join("blobs"))?;
        let idx = std::fs::read(dir.join("index.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Ok(Cache { dir: dir.to_path_buf(), idx: Mutex::new(idx) })
    }

    fn save(&self, idx: &Index) {
        let tmp = self.dir.join("index.json.tmp");
        if let Ok(b) = serde_json::to_vec(idx) {
            if std::fs::write(&tmp, b).is_ok() {
                let _ = std::fs::rename(&tmp, self.dir.join("index.json"));
            }
        }
    }

    fn blob(&self, e: &Entry) -> PathBuf {
        self.dir.join("blobs").join(format!("{}.{}", e.sha, e.ext))
    }

    pub fn get(&self, game: &str, kind: &str) -> Option<(PathBuf, Entry)> {
        let idx = self.idx.lock().ok()?;
        let e = idx.games.get(game)?.get(kind)?.clone();
        let p = self.blob(&e);
        p.is_file().then_some((p, e))
    }

    pub fn put(&self, game: &str, kind: &str, bytes: &[u8], ext: &str, provider: &str, url: &str, now: u64, chosen: bool) -> std::io::Result<Entry> {
        let e = Entry { sha: blake3::hash(bytes).to_hex().to_string(), ext: ext.into(), provider: provider.into(), url: url.into(), fetched_at: now, chosen };
        let p = self.blob(&e);
        if !p.is_file() {
            let tmp = p.with_extension("part");
            std::fs::write(&tmp, bytes)?;
            std::fs::rename(&tmp, &p)?;
        }
        let mut idx = self.idx.lock().map_err(|_| std::io::Error::other("cache lock"))?;
        idx.games.entry(game.into()).or_default().insert(kind.into(), e.clone());
        self.save(&idx);
        Ok(e)
    }

    pub fn missed(&self, key: &str, now: u64) -> bool {
        self.idx.lock().map(|i| i.misses.get(key).is_some_and(|t| now < t + MISS_TTL)).unwrap_or(false)
    }
    pub fn set_miss(&self, key: &str, now: u64) {
        if let Ok(mut i) = self.idx.lock() {
            i.misses.insert(key.into(), now);
            self.save(&i);
        }
    }
    pub fn blocked(&self, provider: &str, now: u64) -> bool {
        self.idx.lock().map(|i| i.blocked.get(provider).is_some_and(|t| now < *t)).unwrap_or(false)
    }
    pub fn set_blocked(&self, provider: &str, until: u64) {
        if let Ok(mut i) = self.idx.lock() {
            i.blocked.insert(provider.into(), until);
            self.save(&i);
        }
    }

    /// Forget automatic artwork for a game (or one kind) and its "none found" notes. User-chosen
    /// artwork is dropped too: this is the "restore default" action.
    pub fn reset_game(&self, game: &str) {
        if let Ok(mut i) = self.idx.lock() {
            i.games.remove(game);
            let prefix = format!("{game}|");
            i.misses.retain(|k, _| !k.starts_with(&prefix));
            self.save(&i);
        }
        self.gc();
    }

    pub fn clear_all(&self) {
        if let Ok(mut i) = self.idx.lock() {
            *i = Index::default();
            self.save(&i);
        }
        self.gc();
    }

    /// Delete image files no entry points at.
    pub fn gc(&self) {
        let keep: std::collections::HashSet<PathBuf> = match self.idx.lock() {
            Ok(i) => i.games.values().flat_map(|m| m.values()).map(|e| self.blob(e)).collect(),
            Err(_) => return,
        };
        if let Ok(rd) = std::fs::read_dir(self.dir.join("blobs")) {
            for f in rd.flatten() {
                if !keep.contains(&f.path()) {
                    let _ = std::fs::remove_file(f.path());
                }
            }
        }
    }

    pub fn size_bytes(&self) -> u64 {
        std::fs::read_dir(self.dir.join("blobs")).map(|rd| rd.flatten().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum()).unwrap_or(0)
    }

    pub fn entry_count(&self) -> usize {
        self.idx.lock().map(|i| i.games.values().map(|m| m.len()).sum()).unwrap_or(0)
    }
}
