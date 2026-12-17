# Save Cloud API reference (v1)

Base: `http(s)://host/api/v1`. Errors: `{"error":{"code","message"}}`. Times are Unix seconds.

## Public
| Method | Path | Notes |
|---|---|---|
| GET | `/health` | `{ok:true}` |
| GET | `/version` | name, version |
| GET | `/status` | Computed live. `overall`, `components`, `capabilities`, `incidents`, `workers`, `updatedAtUnix`. CORS open, `no-store` |
| GET | `/processing/capabilities` | Operations and their state. `ps5_save_process` is always `capability_unavailable` |

## Auth (ed25519 challenge-response; no passwords)
1. `POST /clients/register {publicKey: hex32}` → `{clientId}` (idempotent per key)
2. `POST /auth/challenge {clientId}` → `{nonce, expiresInSecs, message}` (60 s, single use)
3. Sign `message` with the private key. `POST /auth/token {clientId, nonce, signature: hex64}` → `{accessToken, expiresInSecs: 900}`
Send `Authorization: Bearer <token>`. Tokens are HMAC-signed and expire after 15 minutes.

## Jobs (user token)
| Method | Path | Notes |
|---|---|---|
| POST | `/jobs {operation, game?, platform?}` | 201. `ps5_save_process` → 501 `capability_unavailable` (no job created). Unknown op → 400. Max 10 active per client |
| GET | `/jobs`, `/jobs/{id}` | Owner only; other clients get 404 |
| PUT | `/jobs/{id}/input` | Raw body, once, queued jobs only, size-limited (413 over limit) |
| POST | `/jobs/{id}/cancel` | queued or running |
| DELETE | `/jobs/{id}` | Not while running |
Job states: queued, running, succeeded, failed, cancelled.

## Worker (shared secret `SAVECLOUD_WORKER_TOKEN`, header `x-worker-id`)
`POST /worker/heartbeat`, `POST /worker/claim {workerId, operations[]}`, `GET /worker/jobs/{id}/input`, `POST /worker/jobs/{id}/complete|fail`. Leases last 120 s; expired leases requeue, then fail after 3 attempts. Input is deleted when a job finishes.

## Admin (`SAVECLOUD_ADMIN_TOKEN`; 404 when unset)
`GET /admin/summary` (job counts, recent audit, status), `POST /admin/maintenance {enabled}`.

## Status semantics
`operational` only if the database answers, no queue backlog is stuck, and maintenance is off. No workers and nothing queued is still `operational` (nothing is waiting); queued work with no worker is `degraded`.
