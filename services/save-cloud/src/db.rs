use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS clients (id TEXT PRIMARY KEY, pubkey TEXT NOT NULL UNIQUE, created_at INTEGER NOT NULL, last_seen INTEGER);
CREATE TABLE IF NOT EXISTS nonces (nonce TEXT PRIMARY KEY, client_id TEXT NOT NULL, expires_at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS jobs (
  id TEXT PRIMARY KEY, client_id TEXT NOT NULL, operation TEXT NOT NULL, game TEXT, platform TEXT,
  state TEXT NOT NULL, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL,
  input_blake3 TEXT, input_size INTEGER, result TEXT, error TEXT,
  worker_id TEXT, lease_expires INTEGER, attempts INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS jobs_state ON jobs(state, created_at);
CREATE INDEX IF NOT EXISTS jobs_client ON jobs(client_id);
CREATE TABLE IF NOT EXISTS workers (id TEXT PRIMARY KEY, operations TEXT NOT NULL, last_heartbeat INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS audit (id INTEGER PRIMARY KEY AUTOINCREMENT, at INTEGER NOT NULL, actor TEXT NOT NULL, action TEXT NOT NULL, detail TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
"#;

pub fn open(path: &std::path::Path) -> rusqlite::Result<Connection> {
    let c = Connection::open(path)?;
    c.pragma_update(None, "journal_mode", "WAL")?;
    c.pragma_update(None, "foreign_keys", "ON")?;
    c.execute_batch(SCHEMA)?;
    Ok(c)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    pub operation: String,
    pub game: Option<String>,
    pub platform: Option<String>,
    pub state: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub input_size: Option<i64>,
    pub input_blake3: Option<String>,
    pub result: Option<serde_json::Value>,
    pub error: Option<String>,
    pub attempts: i64,
    #[serde(skip)]
    pub client_id: String,
    #[serde(skip)]
    pub worker_id: Option<String>,
}

const JOB_COLS: &str = "id, operation, game, platform, state, created_at, updated_at, input_size, input_blake3, result, error, attempts, client_id, worker_id";

fn job_row(r: &rusqlite::Row) -> rusqlite::Result<Job> {
    let result: Option<String> = r.get(9)?;
    Ok(Job {
        id: r.get(0)?, operation: r.get(1)?, game: r.get(2)?, platform: r.get(3)?, state: r.get(4)?,
        created_at: r.get(5)?, updated_at: r.get(6)?, input_size: r.get(7)?, input_blake3: r.get(8)?,
        result: result.and_then(|s| serde_json::from_str(&s).ok()), error: r.get(10)?, attempts: r.get(11)?,
        client_id: r.get(12)?, worker_id: r.get(13)?,
    })
}

pub fn get_job(c: &Connection, id: &str) -> rusqlite::Result<Option<Job>> {
    c.query_row(&format!("SELECT {JOB_COLS} FROM jobs WHERE id=?1"), [id], job_row).optional()
}
pub fn list_jobs(c: &Connection, client: &str) -> rusqlite::Result<Vec<Job>> {
    let mut s = c.prepare(&format!("SELECT {JOB_COLS} FROM jobs WHERE client_id=?1 ORDER BY created_at DESC LIMIT 100"))?;
    let v = s.query_map([client], job_row)?.collect();
    v
}
pub fn active_job_count(c: &Connection, client: &str) -> rusqlite::Result<i64> {
    c.query_row("SELECT COUNT(*) FROM jobs WHERE client_id=?1 AND state IN ('queued','running')", [client], |r| r.get(0))
}
pub fn audit(c: &Connection, now: i64, actor: &str, action: &str, detail: &str) {
    // Audit is best-effort and never records secrets, tokens or save contents.
    let _ = c.execute("INSERT INTO audit(at, actor, action, detail) VALUES (?1,?2,?3,?4)", params![now, actor, action, detail]);
}
pub fn meta_get(c: &Connection, k: &str) -> Option<String> {
    c.query_row("SELECT value FROM meta WHERE key=?1", [k], |r| r.get(0)).optional().ok().flatten()
}
pub fn meta_set(c: &Connection, k: &str, v: &str) -> rusqlite::Result<()> {
    c.execute("INSERT INTO meta(key,value) VALUES (?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![k, v]).map(|_| ())
}
