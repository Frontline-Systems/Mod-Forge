use axum::{body::Body, http::{Request, StatusCode}, Router};
use ed25519_dalek::{Signer, SigningKey};
use http_body_util::BodyExt;
use save_cloud::{router, AppState, Config};
use serde_json::{json, Value};
use tower::ServiceExt;

const WORKER: &str = "worker-secret-worker-secret-1234";
const ADMIN: &str = "admin-secret-admin-secret-123456";

struct T { st: AppState, app: Router, _d: tempfile::TempDir }

fn setup(f: impl FnOnce(&mut Config)) -> T {
    let d = tempfile::tempdir().unwrap();
    let mut c = Config::for_dir(d.path());
    c.worker_token = WORKER.into();
    c.admin_token = ADMIN.into();
    f(&mut c);
    let st = AppState::new(c).unwrap();
    T { app: router(st.clone()), st, _d: d }
}
fn app_default() -> T { setup(|c| c.enable_test_ops = true) }

async fn send(t: &T, method: &str, uri: &str, bearer: Option<&str>, extra: &[(&str, &str)], body: Option<Value>, raw: Option<Vec<u8>>) -> (StatusCode, Value, Vec<u8>) {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(tk) = bearer { b = b.header("authorization", format!("Bearer {tk}")); }
    for (k, v) in extra { b = b.header(*k, *v); }
    let req = if let Some(j) = body { b.header("content-type", "application/json").body(Body::from(j.to_string())).unwrap() }
        else if let Some(r) = raw { b.body(Body::from(r)).unwrap() } else { b.body(Body::empty()).unwrap() };
    let r = t.app.clone().oneshot(req).await.unwrap();
    let s = r.status();
    let bytes = r.into_body().collect().await.unwrap().to_bytes().to_vec();
    (s, serde_json::from_slice(&bytes).unwrap_or(Value::Null), bytes)
}
async fn get(t: &T, uri: &str, tk: Option<&str>) -> (StatusCode, Value) { let (s, v, _) = send(t, "GET", uri, tk, &[], None, None).await; (s, v) }
async fn post(t: &T, uri: &str, tk: Option<&str>, b: Value) -> (StatusCode, Value) { let (s, v, _) = send(t, "POST", uri, tk, &[], Some(b), None).await; (s, v) }

struct Client { id: String, key: SigningKey }
async fn register(t: &T, seed: u8) -> Client {
    let key = SigningKey::from_bytes(&[seed; 32]);
    let (s, v) = post(t, "/api/v1/clients/register", None, json!({ "publicKey": hex::encode(key.verifying_key().to_bytes()) })).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    Client { id: v["clientId"].as_str().unwrap().into(), key }
}
async fn login(t: &T, c: &Client) -> String {
    let (s, v) = post(t, "/api/v1/auth/challenge", None, json!({ "clientId": c.id })).await;
    assert_eq!(s, StatusCode::OK);
    let nonce = v["nonce"].as_str().unwrap().to_string();
    let sig = c.key.sign(&save_cloud::security::challenge_message(&nonce));
    let (s, v) = post(t, "/api/v1/auth/token", None, json!({ "clientId": c.id, "nonce": nonce, "signature": hex::encode(sig.to_bytes()) })).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    v["accessToken"].as_str().unwrap().into()
}
async fn user(t: &T, seed: u8) -> (Client, String) { let c = register(t, seed).await; let tk = login(t, &c).await; (c, tk) }
async fn new_echo(t: &T, tk: &str) -> String {
    let (s, v) = post(t, "/api/v1/jobs", Some(tk), json!({ "operation": "echo" })).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    v["id"].as_str().unwrap().into()
}
fn w(extra: &str) -> Vec<(&'static str, String)> { vec![("x-worker-id", extra.to_string())] }

#[tokio::test]
async fn health_and_version() {
    let t = app_default();
    assert_eq!(get(&t, "/api/v1/health", None).await.1["ok"], true);
    assert_eq!(get(&t, "/api/v1/version", None).await.1["name"], "ModForge Save Cloud");
}

#[tokio::test]
async fn auth_flow_and_rejections() {
    let t = app_default();
    let (c, tk) = user(&t, 1).await;
    assert_eq!(get(&t, "/api/v1/jobs", Some(&tk)).await.0, StatusCode::OK);
    assert_eq!(get(&t, "/api/v1/jobs", None).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(get(&t, "/api/v1/jobs", Some("garbage.token")).await.0, StatusCode::UNAUTHORIZED);
    // tampered token
    let mut bad = tk.clone(); bad.push('x');
    assert_eq!(get(&t, "/api/v1/jobs", Some(&bad)).await.0, StatusCode::UNAUTHORIZED);
    // wrong key signs
    let (_, v) = post(&t, "/api/v1/auth/challenge", None, json!({ "clientId": c.id })).await;
    let nonce = v["nonce"].as_str().unwrap();
    let other = SigningKey::from_bytes(&[9; 32]);
    let sig = other.sign(&save_cloud::security::challenge_message(nonce));
    let (s, _) = post(&t, "/api/v1/auth/token", None, json!({ "clientId": c.id, "nonce": nonce, "signature": hex::encode(sig.to_bytes()) })).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    // that nonce is now burned, even for the right key
    let good = c.key.sign(&save_cloud::security::challenge_message(nonce));
    let (s, _) = post(&t, "/api/v1/auth/token", None, json!({ "clientId": c.id, "nonce": nonce, "signature": hex::encode(good.to_bytes()) })).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    // unknown client
    assert_eq!(post(&t, "/api/v1/auth/challenge", None, json!({ "clientId": "ab".repeat(16) })).await.0, StatusCode::UNAUTHORIZED);
    // bad public key
    assert_eq!(post(&t, "/api/v1/clients/register", None, json!({ "publicKey": "zz" })).await.0, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn nonce_replay_and_expiry() {
    let t = app_default();
    let c = register(&t, 2).await;
    let (_, v) = post(&t, "/api/v1/auth/challenge", None, json!({ "clientId": c.id })).await;
    let nonce = v["nonce"].as_str().unwrap().to_string();
    let sig = hex::encode(c.key.sign(&save_cloud::security::challenge_message(&nonce)).to_bytes());
    t.st.advance_clock(120);
    assert_eq!(post(&t, "/api/v1/auth/token", None, json!({ "clientId": c.id, "nonce": nonce, "signature": sig })).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn token_expires() {
    let t = app_default();
    let (_, tk) = user(&t, 3).await;
    t.st.advance_clock(15 * 60 + 5);
    assert_eq!(get(&t, "/api/v1/jobs", Some(&tk)).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn ps5_processing_is_refused_and_reported_unavailable() {
    let t = app_default();
    let (_, tk) = user(&t, 4).await;
    let (s, v) = post(&t, "/api/v1/jobs", Some(&tk), json!({ "operation": "ps5_save_process", "game": "gta6-ps5", "platform": "ps5" })).await;
    assert_eq!(s, StatusCode::NOT_IMPLEMENTED);
    assert_eq!(v["error"]["code"], "capability_unavailable");
    assert_eq!(get(&t, "/api/v1/jobs", Some(&tk)).await.1["jobs"].as_array().unwrap().len(), 0, "no job may be created");
    let caps = get(&t, "/api/v1/processing/capabilities", None).await.1;
    assert!(caps["operations"].as_array().unwrap().iter().any(|o| o["id"] == "ps5_save_process" && o["state"] == "capability_unavailable"));
    assert_eq!(get(&t, "/api/v1/status", None).await.1["capabilities"]["ps5_save_processing"], "capability_unavailable");
}

#[tokio::test]
async fn unknown_operation_and_test_ops_gate() {
    let t = app_default();
    let (_, tk) = user(&t, 5).await;
    assert_eq!(post(&t, "/api/v1/jobs", Some(&tk), json!({ "operation": "rm -rf" })).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(post(&t, "/api/v1/jobs", Some(&tk), json!({ "operation": "echo", "game": "../x" })).await.0, StatusCode::BAD_REQUEST);
    let off = setup(|_| {});
    let (_, tk2) = user(&off, 5).await;
    assert_eq!(post(&off, "/api/v1/jobs", Some(&tk2), json!({ "operation": "echo" })).await.0, StatusCode::BAD_REQUEST, "echo is off unless enabled");
}

#[tokio::test]
async fn job_lifecycle_with_worker() {
    let t = app_default();
    let (_, tk) = user(&t, 6).await;
    let id = new_echo(&t, &tk).await;
    let (s, v, _) = send(&t, "PUT", &format!("/api/v1/jobs/{id}/input"), Some(&tk), &[], None, Some(b"hello".to_vec())).await;
    assert_eq!(s, StatusCode::OK); assert_eq!(v["inputSize"], 5);
    // second upload refused
    assert_eq!(send(&t, "PUT", &format!("/api/v1/jobs/{id}/input"), Some(&tk), &[], None, Some(b"again".to_vec())).await.0, StatusCode::CONFLICT);
    // worker claims
    let (s, v) = post(&t, "/api/v1/worker/claim", Some(WORKER), json!({ "workerId": "w1", "operations": ["echo"] })).await;
    assert_eq!(s, StatusCode::OK); assert_eq!(v["job"]["id"], id.as_str()); assert_eq!(v["job"]["state"], "running");
    // nothing else to claim
    assert!(post(&t, "/api/v1/worker/claim", Some(WORKER), json!({ "workerId": "w2", "operations": ["echo"] })).await.1["job"].is_null());
    // input is readable only by the claiming worker
    let h = w("w1");
    let (s, _, body) = send(&t, "GET", &format!("/api/v1/worker/jobs/{id}/input"), Some(WORKER), &[("x-worker-id", &h[0].1)], None, None).await;
    assert_eq!(s, StatusCode::OK); assert_eq!(body, b"hello");
    assert_eq!(send(&t, "GET", &format!("/api/v1/worker/jobs/{id}/input"), Some(WORKER), &[("x-worker-id", "w2")], None, None).await.0, StatusCode::CONFLICT);
    // complete
    let (s, _, _) = send(&t, "POST", &format!("/api/v1/worker/jobs/{id}/complete"), Some(WORKER), &[("x-worker-id", "w1")], Some(json!({ "result": { "bytes": 5 } })), None).await;
    assert_eq!(s, StatusCode::OK);
    let j = get(&t, &format!("/api/v1/jobs/{id}"), Some(&tk)).await.1;
    assert_eq!(j["state"], "succeeded"); assert_eq!(j["result"]["bytes"], 5);
    // input is gone once the job has finished
    assert!(!t._d.path().join("blobs").join(format!("{id}.in")).exists());
    assert_eq!(send(&t, "DELETE", &format!("/api/v1/jobs/{id}"), Some(&tk), &[], None, None).await.0, StatusCode::NO_CONTENT);
    assert_eq!(get(&t, &format!("/api/v1/jobs/{id}"), Some(&tk)).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn jobs_are_private_to_their_owner() {
    let t = app_default();
    let (_, a) = user(&t, 7).await;
    let (_, b) = user(&t, 8).await;
    let id = new_echo(&t, &a).await;
    assert_eq!(get(&t, &format!("/api/v1/jobs/{id}"), Some(&b)).await.0, StatusCode::NOT_FOUND);
    assert_eq!(post(&t, &format!("/api/v1/jobs/{id}/cancel"), Some(&b), json!({})).await.0, StatusCode::NOT_FOUND);
    assert_eq!(send(&t, "DELETE", &format!("/api/v1/jobs/{id}"), Some(&b), &[], None, None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(send(&t, "PUT", &format!("/api/v1/jobs/{id}/input"), Some(&b), &[], None, Some(b"x".to_vec())).await.0, StatusCode::NOT_FOUND);
    assert_eq!(get(&t, "/api/v1/jobs", Some(&b)).await.1["jobs"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn upload_limit_enforced() {
    let t = setup(|c| { c.enable_test_ops = true; c.max_upload_bytes = 1024; });
    let (_, tk) = user(&t, 9).await;
    let id = new_echo(&t, &tk).await;
    assert_eq!(send(&t, "PUT", &format!("/api/v1/jobs/{id}/input"), Some(&tk), &[], None, Some(vec![0u8; 2048])).await.0, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(send(&t, "PUT", &format!("/api/v1/jobs/{id}/input"), Some(&tk), &[], None, Some(vec![])).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(send(&t, "PUT", &format!("/api/v1/jobs/{id}/input"), Some(&tk), &[], None, Some(vec![1u8; 1024])).await.0, StatusCode::OK);
}

#[tokio::test]
async fn cancel_and_active_job_cap() {
    let t = setup(|c| { c.enable_test_ops = true; c.max_active_jobs_per_client = 2; });
    let (_, tk) = user(&t, 10).await;
    let a = new_echo(&t, &tk).await; new_echo(&t, &tk).await;
    assert_eq!(post(&t, "/api/v1/jobs", Some(&tk), json!({ "operation": "echo" })).await.0, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(post(&t, &format!("/api/v1/jobs/{a}/cancel"), Some(&tk), json!({})).await.1["state"], "cancelled");
    assert_eq!(post(&t, &format!("/api/v1/jobs/{a}/cancel"), Some(&tk), json!({})).await.0, StatusCode::CONFLICT);
    assert_eq!(post(&t, "/api/v1/jobs", Some(&tk), json!({ "operation": "echo" })).await.0, StatusCode::CREATED);
}

#[tokio::test]
async fn cancelled_running_job_cannot_be_completed_by_worker() {
    let t = app_default();
    let (_, tk) = user(&t, 11).await;
    let id = new_echo(&t, &tk).await;
    post(&t, "/api/v1/worker/claim", Some(WORKER), json!({ "workerId": "w1", "operations": ["echo"] })).await;
    post(&t, &format!("/api/v1/jobs/{id}/cancel"), Some(&tk), json!({})).await;
    let (s, _, _) = send(&t, "POST", &format!("/api/v1/worker/jobs/{id}/complete"), Some(WORKER), &[("x-worker-id", "w1")], Some(json!({ "result": 1 })), None).await;
    assert_eq!(s, StatusCode::CONFLICT);
    assert_eq!(get(&t, &format!("/api/v1/jobs/{id}"), Some(&tk)).await.1["state"], "cancelled");
}

#[tokio::test]
async fn worker_api_requires_its_own_secret() {
    let t = app_default();
    let (_, tk) = user(&t, 12).await;
    let b = json!({ "workerId": "w1", "operations": ["echo"] });
    assert_eq!(post(&t, "/api/v1/worker/claim", None, b.clone()).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(post(&t, "/api/v1/worker/claim", Some(&tk), b.clone()).await.0, StatusCode::UNAUTHORIZED, "a user token is not a worker token");
    assert_eq!(post(&t, "/api/v1/worker/claim", Some("wrong-wrong-wrong-wrong-wrong"), b.clone()).await.0, StatusCode::UNAUTHORIZED);
    let off = setup(|c| c.worker_token = String::new());
    assert_eq!(post(&off, "/api/v1/worker/claim", Some(""), b).await.0, StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn worker_cannot_claim_operations_it_does_not_declare_or_the_server_does_not_allow() {
    let t = app_default();
    let (_, tk) = user(&t, 13).await;
    new_echo(&t, &tk).await;
    assert!(post(&t, "/api/v1/worker/claim", Some(WORKER), json!({ "workerId": "w1", "operations": ["ps5_save_process"] })).await.1["job"].is_null());
    assert!(post(&t, "/api/v1/worker/claim", Some(WORKER), json!({ "workerId": "w1", "operations": [] })).await.1["job"].is_null());
}

#[tokio::test]
async fn lease_expiry_requeues_then_fails() {
    let t = setup(|c| { c.enable_test_ops = true; c.lease_secs = 10; c.max_attempts = 2; });
    let (_, tk) = user(&t, 14).await;
    let id = new_echo(&t, &tk).await;
    let claim = json!({ "workerId": "w1", "operations": ["echo"] });
    assert_eq!(post(&t, "/api/v1/worker/claim", Some(WORKER), claim.clone()).await.1["job"]["attempts"], 1);
    t.st.advance_clock(20);
    save_cloud::routes::sweep_leases(&t.st).unwrap();
    assert_eq!(get(&t, &format!("/api/v1/jobs/{id}"), Some(&tk)).await.1["state"], "queued");
    assert_eq!(post(&t, "/api/v1/worker/claim", Some(WORKER), claim).await.1["job"]["attempts"], 2);
    t.st.advance_clock(20);
    save_cloud::routes::sweep_leases(&t.st).unwrap();
    let j = get(&t, &format!("/api/v1/jobs/{id}"), Some(&tk)).await.1;
    assert_eq!(j["state"], "failed");
}

#[tokio::test]
async fn retention_removes_old_finished_jobs_only() {
    let t = setup(|c| { c.enable_test_ops = true; c.retention_secs = 100; });
    let (_, tk) = user(&t, 15).await;
    let done = new_echo(&t, &tk).await;
    let waiting = new_echo(&t, &tk).await;
    post(&t, &format!("/api/v1/jobs/{done}/cancel"), Some(&tk), json!({})).await;
    t.st.advance_clock(200);
    assert_eq!(save_cloud::routes::sweep_retention(&t.st).unwrap(), 1);
    // re-login: the token is short-lived
    let (_, tk) = (0, login(&t, &register(&t, 15).await).await);
    assert_eq!(get(&t, &format!("/api/v1/jobs/{done}"), Some(&tk)).await.0, StatusCode::NOT_FOUND);
    assert_eq!(get(&t, &format!("/api/v1/jobs/{waiting}"), Some(&tk)).await.0, StatusCode::OK, "queued jobs are not retention-deleted");
}

#[tokio::test]
async fn status_is_computed_not_hardcoded() {
    let t = app_default();
    let s = get(&t, "/api/v1/status", None).await.1;
    assert_eq!(s["overall"], "operational");
    assert_eq!(s["components"]["workers"], "not_configured");
    assert_eq!(s["workers"]["online"], 0);
    assert!(s["updatedAtUnix"].as_i64().unwrap() > 1_600_000_000);
    // a queued job and no worker => degraded
    let (_, tk) = user(&t, 16).await;
    new_echo(&t, &tk).await;
    let s = get(&t, "/api/v1/status", None).await.1;
    assert_eq!(s["overall"], "degraded"); assert_eq!(s["components"]["queue"], "degraded");
    // worker appears => operational
    post(&t, "/api/v1/worker/heartbeat", Some(WORKER), json!({ "workerId": "w1", "operations": ["echo"] })).await;
    let s = get(&t, "/api/v1/status", None).await.1;
    assert_eq!(s["overall"], "operational"); assert_eq!(s["workers"]["online"], 1); assert_eq!(s["capabilities"]["echo"], "operational");
    // worker goes silent => offline again
    t.st.advance_clock(60);
    let s = get(&t, "/api/v1/status", None).await.1;
    assert_eq!(s["workers"]["online"], 0); assert_eq!(s["components"]["workers"], "offline"); assert_eq!(s["capabilities"]["echo"], "offline");
}

#[tokio::test]
async fn maintenance_mode_via_admin() {
    let t = app_default();
    let (_, tk) = user(&t, 17).await;
    assert_eq!(post(&t, "/api/v1/admin/maintenance", Some(&tk), json!({ "enabled": true })).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(post(&t, "/api/v1/admin/maintenance", Some(ADMIN), json!({ "enabled": true })).await.0, StatusCode::OK);
    assert_eq!(get(&t, "/api/v1/status", None).await.1["overall"], "maintenance");
    assert_eq!(post(&t, "/api/v1/jobs", Some(&tk), json!({ "operation": "echo" })).await.0, StatusCode::SERVICE_UNAVAILABLE);
    post(&t, "/api/v1/admin/maintenance", Some(ADMIN), json!({ "enabled": false })).await;
    assert_eq!(get(&t, "/api/v1/status", None).await.1["overall"], "operational");
}

#[tokio::test]
async fn admin_disabled_without_token_and_summary_has_no_secrets() {
    let off = setup(|c| c.admin_token = String::new());
    assert_eq!(get(&off, "/api/v1/admin/summary", Some("")).await.0, StatusCode::NOT_FOUND);
    let t = app_default();
    let (c, tk) = user(&t, 18).await;
    new_echo(&t, &tk).await;
    assert_eq!(get(&t, "/api/v1/admin/summary", Some(&tk)).await.0, StatusCode::UNAUTHORIZED);
    let (s, _, raw) = send(&t, "GET", "/api/v1/admin/summary", Some(ADMIN), &[], None, None).await;
    assert_eq!(s, StatusCode::OK);
    let text = String::from_utf8(raw).unwrap();
    assert!(text.contains("job.create"));
    assert!(!text.contains(&tk) && !text.contains(WORKER) && !text.contains(ADMIN));
    let _ = c;
}

#[tokio::test]
async fn rate_limit_returns_429() {
    let t = setup(|c| { c.rate_per_minute = 5; c.auth_rate_per_minute = 3; });
    for _ in 0..5 { assert_eq!(get(&t, "/api/v1/health", None).await.0, StatusCode::OK); }
    assert_eq!(get(&t, "/api/v1/health", None).await.0, StatusCode::TOO_MANY_REQUESTS);
    let t = setup(|c| c.auth_rate_per_minute = 3);
    for _ in 0..3 { post(&t, "/api/v1/auth/challenge", None, json!({ "clientId": "ab".repeat(16) })).await; }
    assert_eq!(post(&t, "/api/v1/auth/challenge", None, json!({ "clientId": "ab".repeat(16) })).await.0, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn oversized_json_and_errors_hide_internals() {
    let t = app_default();
    let big = json!({ "publicKey": "a".repeat(100_000) });
    assert_eq!(post(&t, "/api/v1/clients/register", None, big).await.0, StatusCode::PAYLOAD_TOO_LARGE);
    let (s, v) = get(&t, "/api/v1/jobs/..%2F..%2Fetc%2Fpasswd", Some(&login(&t, &register(&t, 19).await).await)).await;
    assert_eq!(s, StatusCode::NOT_FOUND); assert_eq!(v["error"]["code"], "not_found");
}
