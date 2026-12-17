use crate::{config::Config, db, error::{ApiError, ApiResult}, security};
use axum::{
    body::Bytes,
    extract::{ConnectInfo, DefaultBodyLimit, Path, Request, State},
    http::{HeaderMap, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{atomic::{AtomicI64, Ordering}, Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

pub struct Inner {
    pub cfg: Config,
    pub db: Mutex<Connection>,
    limiter: Mutex<HashMap<String, (i64, u32)>>,
    /// Test-only clock skew. Always 0 in production.
    skew: AtomicI64,
}
#[derive(Clone)]
pub struct AppState(pub Arc<Inner>);

impl AppState {
    pub fn new(cfg: Config) -> Result<Self, String> {
        std::fs::create_dir_all(&cfg.blob_dir).map_err(|e| e.to_string())?;
        let conn = db::open(&cfg.db_path).map_err(|e| e.to_string())?;
        Ok(Self(Arc::new(Inner { cfg, db: Mutex::new(conn), limiter: Mutex::new(HashMap::new()), skew: AtomicI64::new(0) })))
    }
    pub fn now(&self) -> i64 {
        SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) + self.0.skew.load(Ordering::Relaxed)
    }
    #[doc(hidden)]
    pub fn advance_clock(&self, secs: i64) { self.0.skew.fetch_add(secs, Ordering::Relaxed); }
    fn conn(&self) -> std::sync::MutexGuard<'_, Connection> { self.0.db.lock().unwrap_or_else(|e| e.into_inner()) }
    fn blob(&self, id: &str) -> std::path::PathBuf { self.0.cfg.blob_dir.join(format!("{id}.in")) }
}

fn valid_id(id: &str) -> bool { !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') }

// ---------- rate limiting ----------
async fn rate_limit(State(st): State<AppState>, req: Request, next: Next) -> Response {
    let ip = req.extensions().get::<ConnectInfo<SocketAddr>>().map(|c| c.0.ip().to_string()).unwrap_or_else(|| "local".into());
    let auth = req.uri().path().starts_with("/api/v1/auth") || req.uri().path().starts_with("/api/v1/clients");
    let (key, limit) = if auth { (format!("auth:{ip}"), st.0.cfg.auth_rate_per_minute) } else { (format!("gen:{ip}"), st.0.cfg.rate_per_minute) };
    let minute = st.now() / 60;
    let over = {
        let mut m = st.0.limiter.lock().unwrap_or_else(|e| e.into_inner());
        if m.len() > 10_000 { m.retain(|_, v| v.0 == minute); }
        let e = m.entry(key).or_insert((minute, 0));
        if e.0 != minute { *e = (minute, 0); }
        e.1 += 1;
        e.1 > limit
    };
    if over {
        let mut r = ApiError::new(StatusCode::TOO_MANY_REQUESTS, "rate_limited", "Too many requests. Slow down and retry shortly.").into_response();
        r.headers_mut().insert("retry-after", "30".parse().unwrap());
        return r;
    }
    next.run(req).await
}

// ---------- auth helpers ----------
fn bearer(h: &HeaderMap) -> Option<&str> {
    h.get("authorization")?.to_str().ok()?.strip_prefix("Bearer ")
}
fn client_of(st: &AppState, h: &HeaderMap) -> ApiResult<String> {
    let t = bearer(h).ok_or_else(|| ApiError::unauthorized("Missing bearer token"))?;
    let id = security::verify_token(&st.0.cfg.token_secret, t, st.now()).ok_or_else(|| ApiError::unauthorized("Invalid or expired token"))?;
    Ok(id)
}
fn require_secret(h: &HeaderMap, expected: &str, what: &str) -> ApiResult<()> {
    let ok = bearer(h).map(|t| security::ct_eq(t, expected)).unwrap_or(false);
    if ok { Ok(()) } else { Err(ApiError::unauthorized(format!("{what} credentials required"))) }
}

// ---------- public ----------
async fn health() -> Json<Value> { Json(json!({ "ok": true })) }
async fn version(State(st): State<AppState>) -> Json<Value> { Json(json!({ "name": "ModForge Save Cloud", "version": st.0.cfg.version })) }

async fn capabilities(State(st): State<AppState>) -> Json<Value> {
    let mut ops = vec![];
    if st.0.cfg.enable_test_ops {
        ops.push(json!({ "id": "echo", "state": "operational", "note": "Pipeline test operation. Not a save capability." }));
    }
    ops.push(json!({ "id": "ps5_save_process", "state": "capability_unavailable",
        "note": "No PS5 save processing capability is installed. Jobs for it are refused." }));
    Json(json!({ "operations": ops, "retentionSecs": st.0.cfg.retention_secs, "maxUploadBytes": st.0.cfg.max_upload_bytes }))
}

/// Computed from live state on every call. Nothing here is hardcoded to "operational".
pub fn compute_status(st: &AppState) -> Value {
    let now = st.now();
    let c = st.conn();
    let db_ok = c.query_row("SELECT 1", [], |r| r.get::<_, i64>(0)).is_ok();
    let online: i64 = c.query_row("SELECT COUNT(*) FROM workers WHERE last_heartbeat >= ?1", [now - st.0.cfg.worker_online_secs], |r| r.get(0)).unwrap_or(0);
    let total: i64 = c.query_row("SELECT COUNT(*) FROM workers", [], |r| r.get(0)).unwrap_or(0);
    let oldest: Option<i64> = c.query_row("SELECT MIN(created_at) FROM jobs WHERE state='queued'", [], |r| r.get(0)).unwrap_or(None);
    let backlog_age = oldest.map(|t| now - t).unwrap_or(0);
    let queued: i64 = c.query_row("SELECT COUNT(*) FROM jobs WHERE state='queued'", [], |r| r.get(0)).unwrap_or(0);
    let running: i64 = c.query_row("SELECT COUNT(*) FROM jobs WHERE state='running'", [], |r| r.get(0)).unwrap_or(0);
    let maintenance = db::meta_get(&c, "maintenance").as_deref() == Some("1");
    drop(c);

    let queue = if !db_ok { "offline" } else if oldest.is_some() && online == 0 { "degraded" } else if backlog_age > 300 { "degraded" } else { "operational" };
    let workers = if online > 0 { "operational" } else if total > 0 { "offline" } else { "not_configured" };
    let overall = if !db_ok { "offline" } else if maintenance { "maintenance" } else if queue == "degraded" { "degraded" } else { "operational" };
    let mut capabilities = serde_json::Map::new();
    capabilities.insert("ps5_save_processing".into(), json!("capability_unavailable"));
    if st.0.cfg.enable_test_ops {
        capabilities.insert("echo".into(), json!(if online > 0 { "operational" } else { "offline" }));
    }
    json!({
        "updatedAtUnix": now,
        "updatedAt": null,
        "overall": overall,
        "components": { "api": "operational", "database": if db_ok { "operational" } else { "offline" }, "queue": queue, "workers": workers },
        "capabilities": capabilities,
        "incidents": if maintenance { json!([{ "title": "Scheduled maintenance" }]) } else { json!([]) },
        "workers": { "online": online, "total": total },
        "capacity": { "queued": queued, "running": running, "oldestQueuedAgeSecs": backlog_age, "maxActiveJobsPerClient": st.0.cfg.max_active_jobs_per_client, "maxUploadBytes": st.0.cfg.max_upload_bytes },
    })
}
async fn status(State(st): State<AppState>) -> impl IntoResponse {
    ([("cache-control", "no-store"), ("access-control-allow-origin", "*")], Json(compute_status(&st)))
}

// ---------- auth ----------
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RegisterReq { public_key: String }

async fn register(State(st): State<AppState>, Json(r): Json<RegisterReq>) -> ApiResult<Json<Value>> {
    let key = r.public_key.to_ascii_lowercase();
    let raw = hex::decode(&key).map_err(|_| ApiError::bad("bad_key", "publicKey must be 64 hex characters"))?;
    let arr = <[u8; 32]>::try_from(raw).map_err(|_| ApiError::bad("bad_key", "publicKey must be 32 bytes"))?;
    ed25519_dalek::VerifyingKey::from_bytes(&arr).map_err(|_| ApiError::bad("bad_key", "Not a valid ed25519 public key"))?;
    let now = st.now();
    let c = st.conn();
    if let Ok(id) = c.query_row("SELECT id FROM clients WHERE pubkey=?1", [&key], |r| r.get::<_, String>(0)) {
        return Ok(Json(json!({ "clientId": id })));
    }
    let id = security::random_hex(16);
    c.execute("INSERT INTO clients(id, pubkey, created_at) VALUES (?1,?2,?3)", params![id, key, now])?;
    db::audit(&c, now, &id, "client.register", "");
    Ok(Json(json!({ "clientId": id })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChallengeReq { client_id: String }

async fn challenge(State(st): State<AppState>, Json(r): Json<ChallengeReq>) -> ApiResult<Json<Value>> {
    if !valid_id(&r.client_id) { return Err(ApiError::bad("bad_client", "Invalid client id")); }
    let now = st.now();
    let c = st.conn();
    let exists: i64 = c.query_row("SELECT COUNT(*) FROM clients WHERE id=?1", [&r.client_id], |r| r.get(0))?;
    if exists == 0 { return Err(ApiError::unauthorized("Unknown client")); }
    c.execute("DELETE FROM nonces WHERE expires_at < ?1", [now])?;
    let nonce = security::random_hex(32);
    c.execute("INSERT INTO nonces(nonce, client_id, expires_at) VALUES (?1,?2,?3)", params![nonce, r.client_id, now + st.0.cfg.nonce_ttl_secs])?;
    Ok(Json(json!({ "nonce": nonce, "expiresInSecs": st.0.cfg.nonce_ttl_secs, "message": format!("modforge-save-cloud-auth-v1:{nonce}") })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TokenReq { client_id: String, nonce: String, signature: String }

async fn token(State(st): State<AppState>, Json(r): Json<TokenReq>) -> ApiResult<Json<Value>> {
    let now = st.now();
    let c = st.conn();
    // A nonce is single-use: it is consumed before the signature is checked, so a failed attempt cannot be retried.
    let row: Option<(String, i64)> = c
        .query_row("SELECT client_id, expires_at FROM nonces WHERE nonce=?1", [&r.nonce], |x| Ok((x.get(0)?, x.get(1)?)))
        .ok();
    c.execute("DELETE FROM nonces WHERE nonce=?1", [&r.nonce])?;
    let fail = || ApiError::unauthorized("Authentication failed");
    let (owner, exp) = row.ok_or_else(fail)?;
    if owner != r.client_id || exp < now { return Err(fail()); }
    let pubkey: String = c.query_row("SELECT pubkey FROM clients WHERE id=?1", [&r.client_id], |x| x.get(0)).map_err(|_| fail())?;
    if !security::verify_signature(&pubkey, &security::challenge_message(&r.nonce), &r.signature) {
        db::audit(&c, now, &r.client_id, "auth.failed", "bad signature");
        return Err(fail());
    }
    c.execute("UPDATE clients SET last_seen=?1 WHERE id=?2", params![now, r.client_id])?;
    let ttl = st.0.cfg.token_ttl_secs;
    Ok(Json(json!({ "accessToken": security::issue_token(&st.0.cfg.token_secret, &r.client_id, now, ttl), "expiresInSecs": ttl, "tokenType": "Bearer" })))
}

// ---------- jobs ----------
#[derive(Deserialize)]
struct NewJob { operation: String, game: Option<String>, platform: Option<String> }

async fn create_job(State(st): State<AppState>, h: HeaderMap, Json(r): Json<NewJob>) -> ApiResult<(StatusCode, Json<Value>)> {
    let client = client_of(&st, &h)?;
    let now = st.now();
    {
        let c = st.conn();
        if db::meta_get(&c, "maintenance").as_deref() == Some("1") {
            return Err(ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "maintenance", "The service is in maintenance."));
        }
    }
    match r.operation.as_str() {
        "ps5_save_process" => return Err(ApiError::new(StatusCode::NOT_IMPLEMENTED, "capability_unavailable",
            "PS5 save processing is not available on this service. No job was created.")),
        "echo" if st.0.cfg.enable_test_ops => {}
        _ => return Err(ApiError::bad("unknown_operation", "That operation is not offered")),
    }
    for f in [&r.game, &r.platform].into_iter().flatten() {
        if f.len() > 40 || !f.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            return Err(ApiError::bad("bad_field", "game and platform may only contain letters, digits, - and _"));
        }
    }
    let c = st.conn();
    if db::active_job_count(&c, &client)? >= st.0.cfg.max_active_jobs_per_client {
        return Err(ApiError::new(StatusCode::TOO_MANY_REQUESTS, "too_many_jobs", "Too many active jobs. Wait for some to finish or cancel them."));
    }
    let id = security::random_hex(16);
    c.execute("INSERT INTO jobs(id, client_id, operation, game, platform, state, created_at, updated_at) VALUES (?1,?2,?3,?4,?5,'queued',?6,?6)",
        params![id, client, r.operation, r.game, r.platform, now])?;
    db::audit(&c, now, &client, "job.create", &format!("{} {}", id, r.operation));
    let job = db::get_job(&c, &id)?.ok_or_else(ApiError::not_found)?;
    Ok((StatusCode::CREATED, Json(json!(job))))
}

fn owned_job(st: &AppState, c: &Connection, client: &str, id: &str) -> ApiResult<db::Job> {
    let _ = st;
    if !valid_id(id) { return Err(ApiError::not_found()); }
    match db::get_job(c, id)? {
        // Another client's job looks exactly like a missing one.
        Some(j) if j.client_id == client => Ok(j),
        _ => Err(ApiError::not_found()),
    }
}

async fn list_jobs(State(st): State<AppState>, h: HeaderMap) -> ApiResult<Json<Value>> {
    let client = client_of(&st, &h)?;
    let c = st.conn();
    Ok(Json(json!({ "jobs": db::list_jobs(&c, &client)? })))
}
async fn get_job(State(st): State<AppState>, h: HeaderMap, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    let client = client_of(&st, &h)?;
    let c = st.conn();
    Ok(Json(json!(owned_job(&st, &c, &client, &id)?)))
}

async fn upload_input(State(st): State<AppState>, h: HeaderMap, Path(id): Path<String>, body: Bytes) -> ApiResult<Json<Value>> {
    let client = client_of(&st, &h)?;
    if body.is_empty() { return Err(ApiError::bad("empty", "The upload was empty")); }
    let now = st.now();
    let c = st.conn();
    let job = owned_job(&st, &c, &client, &id)?;
    if job.state != "queued" || job.input_blake3.is_some() {
        return Err(ApiError::conflict("input_not_accepted", "Input can only be added once, to a queued job"));
    }
    let hash = blake3::hash(&body).to_hex().to_string();
    std::fs::write(st.blob(&id), &body)?;
    c.execute("UPDATE jobs SET input_blake3=?1, input_size=?2, updated_at=?3 WHERE id=?4", params![hash, body.len() as i64, now, id])?;
    db::audit(&c, now, &client, "job.input", &format!("{id} {} bytes", body.len()));
    Ok(Json(json!(db::get_job(&c, &id)?)))
}

fn remove_blob(st: &AppState, id: &str) { let _ = std::fs::remove_file(st.blob(id)); }

async fn cancel_job(State(st): State<AppState>, h: HeaderMap, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    let client = client_of(&st, &h)?;
    let now = st.now();
    let c = st.conn();
    let job = owned_job(&st, &c, &client, &id)?;
    if !matches!(job.state.as_str(), "queued" | "running") { return Err(ApiError::conflict("not_cancellable", "That job has already finished")); }
    c.execute("UPDATE jobs SET state='cancelled', updated_at=?1, lease_expires=NULL WHERE id=?2", params![now, id])?;
    remove_blob(&st, &id);
    db::audit(&c, now, &client, "job.cancel", &id);
    Ok(Json(json!(db::get_job(&c, &id)?)))
}
async fn delete_job(State(st): State<AppState>, h: HeaderMap, Path(id): Path<String>) -> ApiResult<StatusCode> {
    let client = client_of(&st, &h)?;
    let now = st.now();
    let c = st.conn();
    let job = owned_job(&st, &c, &client, &id)?;
    if job.state == "running" { return Err(ApiError::conflict("job_running", "Cancel a running job before deleting it")); }
    c.execute("DELETE FROM jobs WHERE id=?1", [&id])?;
    remove_blob(&st, &id);
    db::audit(&c, now, &client, "job.delete", &id);
    Ok(StatusCode::NO_CONTENT)
}

// ---------- workers ----------
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorkerReq { worker_id: String, #[serde(default)] operations: Vec<String> }

fn worker_auth(st: &AppState, h: &HeaderMap) -> ApiResult<()> {
    if st.0.cfg.worker_token.is_empty() { return Err(ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "workers_disabled", "The worker API is not enabled")); }
    require_secret(h, &st.0.cfg.worker_token, "Worker")
}
fn allowed_ops(st: &AppState, ops: &[String]) -> Vec<String> {
    ops.iter().filter(|o| o.as_str() == "echo" && st.0.cfg.enable_test_ops).cloned().collect()
}
fn beat(st: &AppState, c: &Connection, w: &WorkerReq) -> ApiResult<Vec<String>> {
    if w.worker_id.is_empty() || w.worker_id.len() > 64 || !w.worker_id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        return Err(ApiError::bad("bad_worker", "Invalid worker id"));
    }
    let ops = allowed_ops(st, &w.operations);
    c.execute("INSERT INTO workers(id, operations, last_heartbeat) VALUES (?1,?2,?3) ON CONFLICT(id) DO UPDATE SET operations=excluded.operations, last_heartbeat=excluded.last_heartbeat",
        params![w.worker_id, ops.join(","), st.now()])?;
    Ok(ops)
}
/// Requeue jobs whose worker stopped renewing its lease; fail them after too many attempts.
pub fn sweep_leases(st: &AppState) -> ApiResult<()> {
    let now = st.now();
    let c = st.conn();
    c.execute("UPDATE jobs SET state='failed', error='Worker did not finish in time', updated_at=?1, lease_expires=NULL WHERE state='running' AND lease_expires < ?1 AND attempts >= ?2", params![now, st.0.cfg.max_attempts])?;
    c.execute("UPDATE jobs SET state='queued', worker_id=NULL, lease_expires=NULL, updated_at=?1 WHERE state='running' AND lease_expires < ?1", [now])?;
    Ok(())
}
/// Delete finished jobs (and any leftover input) past the retention period.
pub fn sweep_retention(st: &AppState) -> ApiResult<usize> {
    let now = st.now();
    let c = st.conn();
    let cutoff = now - st.0.cfg.retention_secs;
    let ids: Vec<String> = {
        let mut s = c.prepare("SELECT id FROM jobs WHERE state IN ('succeeded','failed','cancelled') AND updated_at < ?1")?;
        let v = s.query_map([cutoff], |r| r.get(0))?.collect::<Result<_, _>>()?;
        v
    };
    for id in &ids { remove_blob(st, id); }
    c.execute("DELETE FROM jobs WHERE state IN ('succeeded','failed','cancelled') AND updated_at < ?1", [cutoff])?;
    c.execute("DELETE FROM nonces WHERE expires_at < ?1", [now])?;
    if !ids.is_empty() { db::audit(&c, now, "system", "retention.sweep", &format!("{} jobs", ids.len())); }
    Ok(ids.len())
}
pub fn sweep(st: &AppState) { let _ = sweep_leases(st); let _ = sweep_retention(st); }

async fn worker_heartbeat(State(st): State<AppState>, h: HeaderMap, Json(w): Json<WorkerReq>) -> ApiResult<Json<Value>> {
    worker_auth(&st, &h)?;
    let c = st.conn();
    let ops = beat(&st, &c, &w)?;
    Ok(Json(json!({ "ok": true, "operations": ops })))
}
async fn worker_claim(State(st): State<AppState>, h: HeaderMap, Json(w): Json<WorkerReq>) -> ApiResult<Json<Value>> {
    worker_auth(&st, &h)?;
    sweep_leases(&st)?;
    let now = st.now();
    let c = st.conn();
    let ops = beat(&st, &c, &w)?;
    if ops.is_empty() { return Ok(Json(json!({ "job": null }))); }
    let marks = ops.iter().map(|_| "?").collect::<Vec<_>>().join(",");
    let sql = format!("SELECT id FROM jobs WHERE state='queued' AND operation IN ({marks}) ORDER BY created_at LIMIT 1");
    let id: Option<String> = c.query_row(&sql, rusqlite::params_from_iter(ops.iter()), |r| r.get(0)).ok();
    let Some(id) = id else { return Ok(Json(json!({ "job": null }))) };
    // The state='queued' guard makes the claim atomic even if two workers race (the connection is also serialised).
    let n = c.execute("UPDATE jobs SET state='running', worker_id=?1, lease_expires=?2, attempts=attempts+1, updated_at=?3 WHERE id=?4 AND state='queued'",
        params![w.worker_id, now + st.0.cfg.lease_secs, now, id])?;
    if n == 0 { return Ok(Json(json!({ "job": null }))); }
    db::audit(&c, now, &w.worker_id, "job.claim", &id);
    Ok(Json(json!({ "job": db::get_job(&c, &id)? })))
}
fn claimed_by(c: &Connection, id: &str, worker: &str) -> ApiResult<db::Job> {
    if !valid_id(id) { return Err(ApiError::not_found()); }
    let j = db::get_job(c, id)?.ok_or_else(ApiError::not_found)?;
    if j.state != "running" || j.worker_id.as_deref() != Some(worker) {
        return Err(ApiError::conflict("not_your_job", "That job is not running on this worker"));
    }
    Ok(j)
}
fn worker_id_of(h: &HeaderMap) -> ApiResult<String> {
    h.get("x-worker-id").and_then(|v| v.to_str().ok()).filter(|s| !s.is_empty() && s.len() <= 64).map(String::from).ok_or_else(|| ApiError::bad("bad_worker", "x-worker-id header required"))
}
async fn worker_input(State(st): State<AppState>, h: HeaderMap, Path(id): Path<String>) -> ApiResult<Response> {
    worker_auth(&st, &h)?;
    let w = worker_id_of(&h)?;
    { let c = st.conn(); claimed_by(&c, &id, &w)?; }
    match std::fs::read(st.blob(&id)) {
        Ok(b) => Ok(b.into_response()),
        Err(_) => Ok(StatusCode::NO_CONTENT.into_response()),
    }
}
#[derive(Deserialize)]
struct Finish { #[serde(default)] result: Option<Value>, #[serde(default)] error: Option<String> }

async fn worker_finish(State(st): State<AppState>, h: HeaderMap, Path((id, outcome)): Path<(String, String)>, Json(f): Json<Finish>) -> ApiResult<Json<Value>> {
    worker_auth(&st, &h)?;
    let w = worker_id_of(&h)?;
    let now = st.now();
    let c = st.conn();
    claimed_by(&c, &id, &w)?;
    let (state, result, error) = match outcome.as_str() {
        "complete" => {
            let r = f.result.map(|v| v.to_string()).unwrap_or_else(|| "null".into());
            if r.len() > 64 * 1024 { return Err(ApiError::bad("result_too_large", "Result exceeds 64 KiB")); }
            ("succeeded", Some(r), None)
        }
        "fail" => ("failed", None, Some(f.error.unwrap_or_else(|| "Failed".into()).chars().take(500).collect::<String>())),
        _ => return Err(ApiError::not_found()),
    };
    c.execute("UPDATE jobs SET state=?1, result=?2, error=?3, updated_at=?4, lease_expires=NULL WHERE id=?5", params![state, result, error, now, id])?;
    remove_blob(&st, &id);
    db::audit(&c, now, &w, &format!("job.{outcome}"), &id);
    Ok(Json(json!(db::get_job(&c, &id)?)))
}

// ---------- admin ----------
async fn admin_summary(State(st): State<AppState>, h: HeaderMap) -> ApiResult<Json<Value>> {
    if st.0.cfg.admin_token.is_empty() { return Err(ApiError::not_found()); }
    require_secret(&h, &st.0.cfg.admin_token, "Admin")?;
    let c = st.conn();
    let mut counts = serde_json::Map::new();
    let mut s = c.prepare("SELECT state, COUNT(*) FROM jobs GROUP BY state")?;
    for r in s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))? { let (k, v) = r?; counts.insert(k, json!(v)); }
    let clients: i64 = c.query_row("SELECT COUNT(*) FROM clients", [], |r| r.get(0))?;
    let mut s2 = c.prepare("SELECT at, actor, action, detail FROM audit ORDER BY id DESC LIMIT 25")?;
    let audit: Vec<Value> = s2.query_map([], |r| Ok(json!({ "at": r.get::<_, i64>(0)?, "actor": r.get::<_, String>(1)?, "action": r.get::<_, String>(2)?, "detail": r.get::<_, String>(3)? })))?.filter_map(Result::ok).collect();
    drop(s); drop(s2); drop(c);
    Ok(Json(json!({ "jobs": counts, "clients": clients, "recentAudit": audit, "status": compute_status(&st) })))
}
#[derive(Deserialize)]
struct Maint { enabled: bool }
async fn admin_maintenance(State(st): State<AppState>, h: HeaderMap, Json(m): Json<Maint>) -> ApiResult<Json<Value>> {
    if st.0.cfg.admin_token.is_empty() { return Err(ApiError::not_found()); }
    require_secret(&h, &st.0.cfg.admin_token, "Admin")?;
    let now = st.now();
    let c = st.conn();
    db::meta_set(&c, "maintenance", if m.enabled { "1" } else { "0" })?;
    db::audit(&c, now, "admin", "maintenance", if m.enabled { "on" } else { "off" });
    Ok(Json(json!({ "maintenance": m.enabled })))
}

pub fn router(st: AppState) -> Router {
    let upload_limit = st.0.cfg.max_upload_bytes;
    Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/version", get(version))
        .route("/api/v1/status", get(status))
        .route("/api/v1/processing/capabilities", get(capabilities))
        .route("/api/v1/clients/register", post(register))
        .route("/api/v1/auth/challenge", post(challenge))
        .route("/api/v1/auth/token", post(token))
        .route("/api/v1/jobs", post(create_job).get(list_jobs))
        .route("/api/v1/jobs/:id", get(get_job).delete(delete_job))
        .route("/api/v1/jobs/:id/cancel", post(cancel_job))
        .route("/api/v1/jobs/:id/input", put(upload_input).layer(DefaultBodyLimit::max(upload_limit)))
        .route("/api/v1/worker/heartbeat", post(worker_heartbeat))
        .route("/api/v1/worker/claim", post(worker_claim))
        .route("/api/v1/worker/jobs/:id/input", get(worker_input))
        .route("/api/v1/worker/jobs/:id/:outcome", post(worker_finish))
        .route("/api/v1/admin/summary", get(admin_summary))
        .route("/api/v1/admin/maintenance", post(admin_maintenance))
        .layer(DefaultBodyLimit::max(64 * 1024))
        .layer(middleware::from_fn_with_state(st.clone(), rate_limit))
        .with_state(st)
}
