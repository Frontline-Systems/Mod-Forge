# Save Cloud security notes

- **Auth:** ed25519 challenge-response; nonces single-use and burned even on failure; HMAC tokens, 15 min. No passwords stored.
- **Isolation:** job ids are random; another client's job is indistinguishable from a missing one.
- **Limits:** per-IP rate limits (general and stricter for auth), JSON body 64 KiB, uploads default 8 MiB, 10 active jobs per client, result 64 KiB.
- **Workers:** separate secret; allow-listed operations only; a worker can only touch jobs it holds a lease on.
- **Data:** inputs are deleted on completion/cancel; finished jobs deleted after 24 h; the audit log never stores tokens, keys or save contents. Tests assert this for the admin summary.
- **Errors:** internals are logged, never returned.
- **Secrets:** read from environment, minimum lengths enforced; a missing token secret means a random per-start key, with a warning.
- **Not done yet:** TLS (terminate at the reverse proxy), per-client quotas on total storage, secret rotation tooling, external penetration test, backups of the service database. Behind a proxy the rate limiter sees the proxy's address unless forwarded-IP handling is added.
- **Console safety:** the service never holds console keys and has no PS5 operation.

## Mod packages (Phase 4)
Imported packages are untrusted. Paths, sizes, entry counts and expansion ratios are validated before and during extraction into a private staging folder, links and encrypted entries are refused, files are never executed, and writes only happen under the selected game's `mods` folder after an explicit confirmation. Metadata in `modforge.json` is shown as declared by the author and can only add restrictions. See `MOD_INSTALLER.md`.
