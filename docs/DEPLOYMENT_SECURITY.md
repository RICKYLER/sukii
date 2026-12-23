# Production deployment security verification

This checklist records deployment controls that cannot be proven by repository tests alone. Do not mark a control verified until its live provider configuration and a safe runtime check have been reviewed. Never paste secret values, customer data, or private addresses into this document or CI logs.

## Application startup gates

- Release builds require an explicit `APP_ORIGIN`.
- The configured origin must be HTTPS, contain only scheme/host/optional port, and have no credentials, path, query, or fragment.
- Release builds require `COOKIE_SECURE=true`; insecure cookies are accepted only for localhost debug development.
- `TRUSTED_PROXY_IPS` accepts exact IP addresses only. The application ignores forwarded client IP headers unless the TCP peer matches this allowlist.
- `suki-api` does not execute schema DDL at startup; release builds reject startup if `MIGRATION_DATABASE_URL` is present in the runtime environment, and startup fails if `_sqlx_migrations` is missing, pending, or failed.
- `BIND_ADDR` defaults to loopback (`127.0.0.1:8080`); non-loopback or wildcard bindings (`0.0.0.0`, `::`) fail startup unless `ALLOW_NON_LOOPBACK_BIND=true` is explicitly configured for an isolated container/ingress boundary.
- Keep the API listener inaccessible from the public internet except through the intended ingress.

## Verify at the hosting provider before production traffic

- [ ] Public traffic reaches the service only over HTTPS; HTTP is redirected to HTTPS or rejected.
- [ ] TLS certificates are valid and renewed automatically.
- [ ] The ingress-to-API hop uses a private network or authenticated/encrypted transport appropriate to the provider topology. Do not assume public TLS termination encrypts an internal hop.
- [ ] The ingress overwrites `X-Real-IP`; it never appends or trusts a client-supplied value.
- [ ] `TRUSTED_PROXY_IPS` contains only the actual source IPs observed by the API. Revalidate after infrastructure changes; do not use broad ranges or guessed addresses.
- [ ] The API service is not directly reachable around the ingress (verified via `crates/suki-backend/scripts/check-ingress-exposure.sh` or the `Post-deployment smoke checks` workflow).
- [ ] MariaDB has no public listener; only the API and a separately controlled migration/backup path can connect.
- [ ] Runtime DB credentials (`DATABASE_URL`) are separate from migration credentials (`MIGRATION_DATABASE_URL`), hold only `SELECT, INSERT, UPDATE, DELETE`, and are verified via `suki-migrate --verify-runtime`. Migration credentials are absent from the long-running API environment.
- [ ] `DATABASE_URL`, `SUKI_INTEGRITY_KEY`, `DATA_ENCRYPTION_KEY`, `SESSION_SIGNING_KEY`, `COOKIE_SECURE`, and `APP_ORIGIN` are injected through the hosting provider's secret/configuration facility. Secret values are not committed or printed.
- [ ] Production `APP_ORIGIN` exactly matches the browser-facing HTTPS origin.
- [ ] Ingress limits request size, request rate, and WebSocket connections; application-local limits are not treated as distributed protection.
- [ ] Health checks, service logs, database health, and backup failures are monitored without logging credentials or private customer data.

## Safe verification evidence

Record only non-secret evidence: provider setting names, review date, reviewer, sanitized TLS/HTTP test results, observed proxy peer IPs (if policy permits), and database network/access policy references. Keep screenshots or provider exports in the organization's restricted operational records, not in public repository issues.

## Current status

Repository startup validation and unit tests can prove the application rejects unsafe release origin/cookie configuration. They cannot prove live TLS, ingress routing, private database networking, secret-store permissions, or provider-side access policies. Those remain deployment verification tasks until reviewed against the actual production environment.
