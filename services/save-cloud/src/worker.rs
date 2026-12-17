//! Reference worker. It only runs operations on a fixed allowlist, and the only one is the
//! pipeline-test `echo`, which hashes its input. There is deliberately no PS5 operation.
use serde_json::{json, Value};
use std::time::Duration;

const ALLOWED: &[&str] = &["echo"];

#[tokio::main]
async fn main() {
    let base = std::env::var("SAVECLOUD_URL").unwrap_or_else(|_| "http://127.0.0.1:8787".into());
    let token = std::env::var("SAVECLOUD_WORKER_TOKEN").unwrap_or_else(|_| { eprintln!("SAVECLOUD_WORKER_TOKEN is required"); std::process::exit(2) });
    let id = std::env::var("SAVECLOUD_WORKER_ID").unwrap_or_else(|_| format!("worker-{}", std::process::id()));
    let http = reqwest::Client::builder().timeout(Duration::from_secs(30)).build().expect("http client");
    let body = json!({ "workerId": id, "operations": ALLOWED });
    loop {
        match http.post(format!("{base}/api/v1/worker/claim")).bearer_auth(&token).json(&body).send().await {
            Ok(r) if r.status().is_success() => {
                let v: Value = r.json().await.unwrap_or(Value::Null);
                if let Some(job) = v.get("job").filter(|j| !j.is_null()) {
                    run(&http, &base, &token, &id, job).await;
                    continue;
                }
            }
            Ok(r) => eprintln!("claim refused: HTTP {}", r.status()),
            Err(e) => eprintln!("claim failed: {e}"),
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}

async fn run(http: &reqwest::Client, base: &str, token: &str, wid: &str, job: &Value) {
    let jid = job["id"].as_str().unwrap_or_default();
    let op = job["operation"].as_str().unwrap_or_default();
    let (outcome, payload) = if !ALLOWED.contains(&op) {
        ("fail", json!({ "error": "Operation not allowed on this worker" }))
    } else {
        let input = match http.get(format!("{base}/api/v1/worker/jobs/{jid}/input")).bearer_auth(token).header("x-worker-id", wid).send().await {
            Ok(r) => r.bytes().await.map(|b| b.to_vec()).unwrap_or_default(),
            Err(_) => Vec::new(),
        };
        ("complete", json!({ "result": { "bytes": input.len(), "blake3": blake3::hash(&input).to_hex().to_string() } }))
    };
    let _ = http.post(format!("{base}/api/v1/worker/jobs/{jid}/{outcome}")).bearer_auth(token).header("x-worker-id", wid).json(&payload).send().await;
}
