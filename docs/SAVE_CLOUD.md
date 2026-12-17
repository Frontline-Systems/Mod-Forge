# ModForge Save Cloud — architecture plan (Stage 3.1)

Status: **plan only. Nothing here is built or deployed.** Status values shown below are *design examples*, never live values.

## 1. Goals and non-goals

Goals: an independently deployable backend (API, auth, queue, workers, monitoring, storage) that the desktop app and the website both use, with real measured status.
Non-goals for Phase 3: full cloud sync, accounts or payments, PS5 decryption (not feasible, see PS5_COMPATIBILITY.md). The service ships with the PS5 processing capability reported as **Capability unavailable**.

Local PC operations never call the cloud and never wait on its queue.

## 2. Components

```
 Desktop app (Rust commands) ──HTTPS──┐
 Website status block ────────HTTPS───┼──►  API  ──► Postgres (jobs, workers, audit, status)
                                      │      │
 Worker(s) ◄──HTTPS poll/heartbeat────┘      └──► Object storage (temporary job files, encrypted at rest)
```

| Component | Responsibility |
|---|---|
| **API** | Validate requests, authenticate, create/read/cancel jobs, publish capabilities and status, audit-log everything. Stateless; scale by adding instances. |
| **Auth** | Issues short-lived access tokens to installs and to workers. Separate keys for each. |
| **Queue** | A table in the database with `FOR UPDATE SKIP LOCKED` claiming. No external broker needed at this scale; the interface allows swapping one in later. |
| **Workers** | Separate binaries/containers. Register, declare capabilities, heartbeat, claim a job, run only allowlisted operations, report results. |
| **Monitoring** | Computes status from real heartbeats, queue depth and job outcomes. |
| **Storage** | Temporary job inputs and outputs with enforced expiry. |

Recommended stack (Joe to confirm): **Rust** (`axum`, `tokio`, `sqlx`) with **PostgreSQL** and Docker Compose on a single Linux host to start. Reasons: the desktop crates can share the request/response types, workers can be small static binaries, one language to maintain. The **contract is OpenAPI first** (`docs/API_REFERENCE.md` and an `openapi.yaml`), so any component can be rewritten in another language without changing the app.

Repository layout (adapted to the existing repo): `services/save-cloud/{api,worker,common}` as a second Cargo workspace or as additional members; shared request types in a small `mf-cloud-types` crate used by both the desktop and the service.

## 3. API contract (proposed, to be finalised in Stage 3.5)

All paths under `/api/v1`. JSON. Versioned; breaking changes go to `/api/v2`.

| Method and path | Purpose | Auth |
|---|---|---|
| `GET /health` | Liveness only | none |
| `GET /status` | Public service status (section 6) | none |
| `GET /version` | API and minimum client version | none |
| `POST /auth/register` | Install registers a public key | rate-limited |
| `POST /auth/token` | Exchange a signed challenge for a short-lived token (15 min) | install key |
| `GET /processing/capabilities` | What this deployment can actually do | token |
| `POST /jobs` | Create a job (metadata plus upload slot) | token |
| `PUT /jobs/{id}/input` | Upload the input (size and type limits) | token |
| `GET /jobs/{id}` | Status and result | token, owner only |
| `POST /jobs/{id}/cancel` | Cancel if not yet processing | token, owner only |
| `DELETE /jobs/{id}` | Delete job data now | token, owner only |
| `POST /workers/register`, `/workers/heartbeat`, `/workers/claim`, `/workers/{id}/jobs/{jobId}/complete` and `.../fail` | Worker protocol | worker credential |

Principles: validate every field (size, type, enums, lengths); reject unknown operations with `400`; return generic errors with an incident id and never stack traces; no secrets in responses or logs.

## 4. Job lifecycle

States (from the brief): `submitted → validating → queued → processing → completed | failed | cancelled`.

- A job names an **operation** and a **provider**. If no worker advertises that operation, `POST /jobs` is refused with a `capability_unavailable` error, **before** the user uploads anything. This is how PS5 processing is represented honestly.
- The queue is transparent: the API reports real position and the real count of workers that can take the job. No artificial delay and no waiting room.
- A worker that misses its heartbeat window releases its claimed jobs back to `queued`; after N attempts a job becomes `failed` with a reason.
- Concurrency equals the number of available worker slots. Adding workers adds capacity without any desktop release.
- Cancellation is allowed until `processing`; later cancels are a request that the worker honours at the next safe point.

## 5. Workers

Each worker has: unique id, secret (stored hashed server-side), version, declared capabilities, heartbeat (default every 15 s; "offline" after 3 misses), graceful shutdown (stop claiming, finish or release).

Isolation: workers run in a container with no inbound network, read-only root filesystem, a private temp directory, CPU, memory and time limits, a non-root user and the default seccomp profile. Workers execute **only** built-in operations selected by name from an allowlist. There is no path from uploaded content to a shell, a script or an arbitrary command. Inputs are validated for size and type before they reach any parser, and parsers are fuzz-tested.

## 6. Public status and monitoring

`GET /api/v1/status` returns a document computed from real data. **Example only (not live):**

```json
{
  "updatedAt": "2026-01-01T12:00:00Z",
  "overall": "operational",
  "components": {
    "api": "operational",
    "auth": "operational",
    "processingEngine": "operational",
    "workers": "operational",
    "queue": "operational"
  },
  "capabilities": { "ps5Processing": "capability_unavailable" },
  "incidents": []
}
```

Allowed states: `operational`, `degraded`, `offline`, `maintenance`, `not_configured`, `capability_unavailable`.

Rules: no value is hardcoded. `workers` comes from heartbeats; `queue` from depth and oldest-job age; `capabilities` from worker declarations; `updatedAt` is the time of the last successful health check. A public status shows counts only when Joe decides they are safe to publish; no hostnames, IPs or worker names are ever public. If the service cannot be reached, the desktop app shows **Not configured** or **Offline**, never a stale "Operational".

Website: a status block fetches the same `/status` JSON (CORS enabled for the public status route only). If the service is not deployed, it shows **ModForge Save Cloud — Coming Soon** and no numbers.

Admin monitoring: a protected `/admin` view (separate credentials, not exposed by the public API) for registered/online/offline/busy/available workers, active/completed/failed jobs, throughput and worker versions, all from measured data.

## 7. Security

- TLS only. Tokens are short-lived (15 minutes); installs authenticate with a key pair, workers with separate credentials. No PlayStation or Rockstar account passwords are ever requested or stored.
- Rate limits per install and per address; request-size limits at the proxy and in the API.
- Upload limits: maximum size per job and per install, content-type and magic-number checks, malformed-file handling that fails the job rather than the worker.
- Secrets in environment or a secret store, never in the repository, logs, API responses or the desktop frontend. Logs redact tokens and file contents.
- Audit log: who created, read, cancelled or deleted what, and when (append-only table).
- **Retention:** job data is deleted when the job finishes plus a short window (design default 24 hours, configurable), or immediately on `DELETE`. Nothing is kept without a documented reason and the user's consent, and consent is recorded per upload. A scheduled sweeper enforces expiry and writes its own audit entries. Secure deletion removes database rows and storage objects and overwrites the encryption key for that job's objects.
- Dependency and container scanning in CI.

## 8. Desktop integration

- New Rust module `cloud` in `src-tauri` calls the API with `reqwest`; the webview only calls narrow Tauri commands and never sees tokens.
- Save Studio shows the API status panel from `/status` and the job list from `save_jobs` (local mirror, refreshed from the API).
- If the API URL is not configured, the panel shows **Not configured**. Nothing is ever reported as operational unless a real response said so.

## 9. Deployment

Docker Compose: `api`, `worker` (scale with `--scale`), `postgres`, `proxy` (TLS termination, rate limiting). Environment-driven config. Health checks and restarts. Backups of the database. A `DEPLOYMENT.md` and `SECURITY.md` will be written in Stage 3.5. The service runs on any Linux host, independent of ModForge Desktop and of any other Joe project.

## 10. Test plan (maps to the brief's list)

Health and status computed from heartbeats; authentication (valid, expired, forged, replayed); invalid-request rejection (oversize, wrong type, unknown operation); job create/status/cancel; queue claiming under concurrency (no job claimed twice); worker registration, bad credentials, heartbeat loss and reassignment, graceful shutdown; completion and failure paths; upload validation; retention and deletion (data really gone); secrets never present in logs or responses; `capability_unavailable` for PS5 operations.

## 11. Build order (Stage 3.5 and 3.6)

1. OpenAPI document and shared types.
2. API with `/health`, `/version`, `/status`, auth and capabilities; Docker image; tests.
3. Jobs table, queue claiming, worker protocol and a **test-only** echo operation used by tests to prove the whole pipeline without any real save processing.
4. Admin monitoring and the status computation.
5. Desktop `cloud` module and the status panels.

## 12. Open decisions

Hosting location; the public contact and incident process; whether counts of workers are published; the consent wording for uploads; whether an external provider is ever enabled (see PS5_COMPATIBILITY.md section 6).


## Implementation status (Stage 3.5-3.9)
Built in `services/save-cloud` (separate Cargo workspace): API, auth, job queue, worker protocol, reference worker (test-only `echo`), retention and lease sweepers, audit log, rate limits, maintenance mode, live status. 20 integration tests. See API_REFERENCE.md, SECURITY.md, DEPLOYMENT.md. Desktop reads `/v1/status` only; `website/modforge-status.js` is the drop-in website widget ("Coming Soon" when no address is set).
