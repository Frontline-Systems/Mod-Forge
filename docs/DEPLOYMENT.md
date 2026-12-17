# Deploying the Save Cloud

Nothing is deployed. The service was run and tested locally only.

## Run locally
```
cd services/save-cloud
cargo test
SAVECLOUD_WORKER_TOKEN=<24+ chars> SAVECLOUD_ENABLE_TEST_OPS=1 cargo run --bin save-cloud-api
SAVECLOUD_WORKER_TOKEN=<same> cargo run --bin save-cloud-worker
```
Then set `http://127.0.0.1:8787` as the address in Save Studio → Settings.

## Environment
`SAVECLOUD_BIND` (default 127.0.0.1:8787), `SAVECLOUD_DATA_DIR`, `SAVECLOUD_TOKEN_SECRET` (32+ chars), `SAVECLOUD_WORKER_TOKEN`, `SAVECLOUD_ADMIN_TOKEN`, `SAVECLOUD_MAX_UPLOAD_BYTES`, `SAVECLOUD_RETENTION_SECS`, `SAVECLOUD_RATE_PER_MINUTE`, `SAVECLOUD_ENABLE_TEST_OPS` (leave off in production).

## Requirements
One small Linux host, a persistent disk for the SQLite file and blobs, a TLS-terminating reverse proxy, process supervision, log shipping, and a backup of the data directory. SQLite is a single-node choice; moving to Postgres is needed before running more than one API instance.

## Hosting options (to compare before choosing; no prices stated because they change and were not checked)
| Option | Fits | Watch out for |
|---|---|---|
| Single VPS (any provider) + Caddy/nginx + systemd | Simplest, cheapest, full control, persistent disk | You patch and back it up yourself |
| Container platform (Fly.io, Render, Railway style) | Easy deploys and TLS | Persistent volume support and region limits differ; check SQLite on volume rules |
| Managed containers on a big cloud (ECS/Cloud Run/Azure Containers) | Scales, managed TLS | Stateless by design, so needs Postgres and object storage first |
| Home/office server behind a tunnel | Free for the alpha | Uptime and exposure risk; not for a public status page |
Recommendation for the alpha: a single VPS. Decision is the project owner's, per Phase 3 decision 4.


## Decision: single-VPS Alpha (project owner, 17 Dec)
Initial Alpha deployment is one VPS. Keep it provider-independent: everything is configuration plus a container or a systemd unit, so moving host means copying `/data` and the env file. The provider is **not yet chosen**; review the comparison above first.

Reference files in `services/save-cloud/deploy/` (**untested**: not built or run here): `Dockerfile`, `docker-compose.yml` (API + Caddy for automatic TLS), `Caddyfile`, `env.example`, `savecloud.service` (systemd alternative).

### Steps once a provider is picked
1. Small Linux VPS, a domain pointing at it, ports 80/443 open, SSH keys only, firewall on, automatic security updates.
2. Copy `env.example` to `.env`; generate three secrets with `openssl rand -hex 32`. Leave `SAVECLOUD_ENABLE_TEST_OPS` unset.
3. Set the domain in `Caddyfile`; `docker compose up -d`.
4. Verify: `curl https://<domain>/api/v1/status` returns `overall: operational` and `ps5_save_processing: capability_unavailable`.
5. Back up the data volume (nightly copy off the host). Test a restore.
6. In ModForge, set the address in Save Studio → Settings and check it shows Operational.
7. Only then set `data-api` on the website widget. Until verified, the widget keeps showing "Coming Soon".

### Scaling path
SQLite plus local disk limits this to one API instance. Before adding more: move to Postgres and object storage, put the queue claim in SQL (already atomic), and run workers on separate hosts via the worker API.
