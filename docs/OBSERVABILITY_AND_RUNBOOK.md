# Suki Observability and Operations Runbook

> [!IMPORTANT]
> This repository provides instrumentation, readiness/liveness probes, structured logging, and a Prometheus exposition surface in `suki-backend`. Production monitoring is **not** active until your deployment configures an external Prometheus/agent scraper, alert routing (PagerDuty, Slack, email, Opsgenie, etc.), dashboarding, and uptime probing against `/api/health/ready`.

## 1. Service-Level Indicators (SLIs)

Suki tracks five core operational SLIs using in-process atomics, lock-free latency histograms, and SQLx pool counters:

| SLI | Signal / Metric | Measurement |
| --- | --- | --- |
| **API availability** | `suki_http_requests_total{method,route,status_class}` + `GET /api/health/ready` | Proportion of requests not returning `5xx` and passing dependency readiness probes. |
| **Request latency** | `suki_http_request_duration_seconds{method,route}` | Histogram across buckets `[5ms, 10ms, 25ms, 50ms, 100ms, 250ms, 500ms, 1s, 2.5s, 5s, 10s, +Inf]`. |
| **Error rate** | `suki_http_errors_total{route,category}` | Bounded error counts by category (`validation`, `auth`, `forbidden`, `not_found`, `conflict`, `rate_limited`, `dependency_unavailable`, `internal`). |
| **DB pool saturation & wait** | `suki_db_pool_connections{state}` (`active`, `idle`, `max`), `suki_db_acquire_duration_seconds`, `suki_db_acquire_errors_total`, `suki_db_errors_total{op}` | Active vs. max pool utilization, transaction/connection acquire time, and failed acquires or DB errors (`begin_tx`, `query`, `unique_violation`, `acquire`, `health_check`). |
| **Critical order & payment ops** | `suki_order_operations_total{operation,outcome}` | Outcome counters (`ok`, `conflict`, `validation`, `dependency_error`, `internal`) for `checkout`, `payment_submit`, `payment_verify`, `reconcile`, `cancel`, `adjustment_decide`, `substitution_decide`, `cash_collection`, `vendor_settlement`, `refund_process`, and `integrity_check`. |

Additional runtime telemetry covers:
- **External providers** (`suki_external_calls_total{provider,outcome}`, `suki_external_call_duration_seconds{provider}`): `google_routes`, `r2_public`, `r2_private`, `resend_email`, `google_oauth`; outcomes `ok`, `http_error`, `timeout`, `network_error`, `decode_error`.
- **Workers & async jobs** (`suki_worker_runs_total{job,outcome}`, `suki_worker_duration_seconds{job}`): `argon2_hash`, `argon2_verify`, `image_sanitize`, `ws_heartbeat`, `ws_broadcast_lag`; outcomes `ok`, `rejected`, `failed`.
- **WebSockets** (`suki_ws_active_connections{channel}`): `order_chat`, `tracking`, `app_events`.

---

## 2. Health Semantics: Liveness vs. Readiness

| Endpoint | Purpose | Checks Performed | Status Codes |
| --- | --- | --- | --- |
| `GET /api/health/live` | Process liveness | Confirms the Tokio/Axum HTTP event loop responds without touching MariaDB or storage. | Always `200 OK` (`{"status":"ok"}`) while the process can serve HTTP. |
| `GET /api/health/ready` (and `GET /api/health` alias) | Service readiness | Fails closed (`503`) if any required dependency fails:<br>1. **MariaDB** (`SELECT 1` with 2 s timeout)<br>2. **Rate limiter** (`RateLimits::is_healthy()` mutex poison check)<br>3. **Media storage** (when R2 is not configured, verifies `SUKI_MEDIA_DIR` is writable/creatable; when R2 is configured, verifies `SUKI_MEDIA_DIR` is readable or absent so legacy local reads fall back cleanly to R2 without `500` errors) | `200 OK` or `503 Service Unavailable` with JSON body `{"status":"ok"\|"unavailable","checks":{"database":"ok"\|"error","rate_limiter":"ok"\|"error","media_storage":"ok"\|"error"}}`. |

Operators and ingress controllers should:
- Point **process restart supervisors** or container `HEALTHCHECK` / liveness checks at `/api/health/live` (unless full dependency restart recovery is desired).
- Point **load balancers, smoke checks, and external uptime monitors** at `/api/health/ready` (or `/api/health`) so unhealthy instances are drained before receiving customer traffic.
- Note that `/api/health/ready` returns only static status strings (`"ok"` / `"error"`) and never includes DSNs, file paths, or error strings.

---

## 3. Structured Logs, Correlation IDs, and Redaction

### Configuration
- `RUST_LOG`: standard `EnvFilter` directive (defaults to `suki_api=info`).
- `SUKI_LOG_FORMAT`: `pretty` (default human-readable console format) or `json` (one JSON object per line with `timestamp`, `level`, `target`, `message`, and `fields`).

### Correlation IDs (`X-Request-Id`)
- The outer `http_telemetry` middleware accepts an incoming `X-Request-Id` header if it is `8..=64` ASCII alphanumeric, `-`, or `_` characters; otherwise it generates a fresh UUID v4.
- The validated or generated ID is attached to the `http_request` tracing span, included in completion logs (`request_id`, `method`, `route`, `status`, `latency_ms`, and `error_category` on `4xx`/`5xx`), and echoed on the HTTP `X-Request-Id` response header so mobile/web error reports correlate directly to backend logs.

### Cardinality & Data Privacy Guardrails
- **Bounded metric labels**: HTTP route labels come from Axum's matched route template (`MatchedPath`). Unmatched paths collapse to `"unmatched"`, and if the tracked `(method, route)` table reaches `128` entries, new entries collapse to `"other"`. No user IDs, order IDs, IP addresses, or request IDs ever appear as Prometheus labels.
- **No sensitive data in logs or metrics**: `observability::redact_sensitive` scrubs:
  - Session cookies and query/header secrets (`suki_session=`, `suki_refresh=`, `token=`, `code=`, `state=`, `secret=`, `password=`, `api_key=`, `Bearer ...`)
  - Private object keys (`private/...`)
  - Customer email addresses and Philippine mobile numbers (`09...`, `+639...`)
  - Decimal coordinates with 4+ fractional digits (e.g., courier/customer GPS `lat`/`lng`)
- Password reset (`forgot_password`), R2 uploads, OAuth token exchanges, and SQL errors never log raw reset links, GCash reference numbers, contact info, or coordinates.

---

## 4. Inspecting Telemetry and Local Development Behavior

### Admin Metrics Endpoint (`GET /api/admin/metrics`)
- Requires an authenticated admin session (`401` if unauthenticated, `403` for non-admin users).
- Returns Prometheus text (`text/plain; version=0.0.4`) by default, or a compact JSON snapshot (`http`, `db_pool`, `order_ops`, `external_calls`, `worker_runs`, `ws_active`) when `Accept: application/json` is sent.

```bash
# JSON snapshot using an admin cookie jar
curl -s -b admin.cookies -H "Accept: application/json" http://127.0.0.1:8080/api/admin/metrics | jq .

# Prometheus exposition text
curl -s -b admin.cookies http://127.0.0.1:8080/api/admin/metrics
```

### Dedicated Scraper Listener (`METRICS_BIND_ADDR`, Optional)
- When `METRICS_BIND_ADDR` is set (e.g. `127.0.0.1:9090`), `suki-api` binds a separate internal Axum server serving `GET /metrics` with no authentication middleware for local Prometheus / Grafana Alloy / Vector scraping.
- Startup **refuses non-loopback addresses** unless `SUKI_METRICS_ALLOW_NON_LOOPBACK=true` is explicitly set (only use that when a private VPC firewall/security group isolates the port from the public internet).

### Local Development Without Exporters or Scrapers
- By default, `METRICS_BIND_ADDR` is unset and `SUKI_LOG_FORMAT` defaults to `pretty`.
- `suki-api` does **not** require Prometheus, OpenTelemetry collectors, Grafana, or external log shippers to run locally or in tests:
  - All counters and histograms live in memory with zero background network calls.
  - If an exporter or scraper is stopped or absent, API requests continue normally with zero retries or blocking I/O.
  - Developers can still inspect live local metrics anytime via `GET /api/admin/metrics` (with JSON or Prometheus format) or by temporarily running with `METRICS_BIND_ADDR=127.0.0.1:9090` and `SUKI_LOG_FORMAT=json`.

---

## 5. Alert Thresholds & Incident Runbooks

Configure these alerts once your Prometheus scraper and alert manager are connected. Until then, treat these thresholds as manual inspection targets via `/api/admin/metrics` and `journalctl -u suki-api`.

### Alert 1: Sustained API 5xx Errors or Readiness Failure
- **Signal**:
  - Availability / uptime probe fails `GET /api/health/ready` (`503`) for 2 consecutive checks, OR
  - `sum(rate(suki_http_requests_total{status_class="5xx"}[5m])) / clamp_min(sum(rate(suki_http_requests_total[5m])), 1) > 0.02` for 5 minutes (page) / `> 0.005` for 10 minutes (ticket).
- **Likely Causes**: MariaDB unreachable, poisoned rate-limiter mutex, disk full on `SUKI_MEDIA_DIR`, unhandled `500` regression in a route handler, or `dependency_unavailable` spike from R2/Google Routes.
- **Response Runbook**:
  1. Probe `GET /api/health/live` and `GET /api/health/ready` to separate process crash from dependency failure and check which entry in `checks` is `"error"`.
  2. Inspect `suki_http_errors_total{route,category}` from `/api/admin/metrics` to isolate the failing route and whether errors are `internal` vs. `dependency_unavailable`.
  3. Filter JSON/systemd logs for `"level":"ERROR"` and correlate offending responses by `request_id`.
  4. If `checks.rate_limiter == "error"`, restart the `suki-api` systemd service cleanly; if `checks.media_storage == "error"`, check disk space (`df -h`) and permissions on `SUKI_MEDIA_DIR`.

### Alert 2: Database Pool Exhaustion or Acquire Failures
- **Signal**:
  - `suki_db_pool_connections{state="active"} / suki_db_pool_connections{state="max"} > 0.85` for 5 minutes, OR
  - `increase(suki_db_acquire_errors_total[5m]) > 0`, OR
  - p95 of `suki_db_acquire_duration_seconds` exceeds `0.25s`.
- **Likely Causes**: Slow unindexed queries, long-held database transactions waiting on external calls, MariaDB lock contention, or MariaDB `max_connections` limit reached.
- **Response Runbook**:
  1. Inspect `suki_db_errors_total{op}` (`acquire`, `begin_tx`, `query`, `health_check`) and `suki_db_pool_connections`.
  2. On the DB host, check MariaDB active threads and lock waits (`SHOW FULL PROCESSLIST;`, `SHOW ENGINE INNODB STATUS\G`).
  3. Correlate slow/failing HTTP routes via `suki_http_request_duration_seconds` and check logs around the slow `request_id`s.
  4. Mitigate by resolving blocking DB queries or raising MariaDB/pool capacity after confirming healthy DB CPU/memory headroom.

### Alert 3: Failed Background / Blocking Workers or WebSocket Lag
- **Signal**:
  - `increase(suki_worker_runs_total{job="image_sanitize",outcome="failed"}[10m]) > 0` or elevated `outcome="rejected"`, OR
  - `increase(suki_worker_runs_total{job=~"argon2_.*",outcome="failed"}[5m]) > 0`, OR
  - `increase(suki_worker_runs_total{job="ws_broadcast_lag"}[5m]) > 5`, OR
  - Scheduled maintenance failures from systemd/cron (`backup.sh`, `prune.sql`).
- **Likely Causes**: Corrupted/oversized upload spikes or CPU starvation blocking Tokio `spawn_blocking` tasks (`argon2_*`, `image_sanitize`), bursty WebSocket fan-out overflowing subscriber buffers (`ws_broadcast_lag`), or host disk/credential issues for `backup.sh`.
- **Response Runbook**:
  1. Query `suki_worker_runs_total` and `suki_worker_duration_seconds` by `job`.
  2. For `ws_broadcast_lag`, check `suki_ws_active_connections{channel}` and confirm whether mobile clients are reconnecting in a tight loop.
  3. For `image_sanitize` or `argon2_*` timeouts/failures, check host CPU load (`uptime`, `top`) and upload size/error logs without inspecting user media files directly.
  4. For nightly DB maintenance, inspect `systemctl status` / cron mail / logs for [backup.sh](file:///home/rickyc/project/sukii/crates/suki-backend/scripts/backup.sh) and [prune.sql](file:///home/rickyc/project/sukii/crates/suki-backend/scripts/prune.sql).

### Alert 4: Payment, Reconciliation, or Order Integrity Anomalies
- **Signal**:
  - `increase(suki_order_operations_total{operation="integrity_check",outcome="conflict"}[5m]) > 0` (immediate investigation), OR
  - `increase(suki_order_operations_total{operation=~"payment_submit|payment_verify|reconcile|refund_process|vendor_settlement",outcome=~"internal|dependency_error"}[5m]) > 0`, OR
  - Abnormal spike in `outcome="conflict"` for `payment_submit` / `checkout`.
- **Likely Causes**:
  - `integrity_check{outcome="conflict"}`: HMAC/order-total mismatch (`orders::integrity::inspect`) or GCash `reference_hash` mismatch during `payments::verify` — may indicate tampering, stale `SUKI_INTEGRITY_KEY` rotation without re-signing, or a race/bug in fee updates.
  - `internal` / `dependency_error` in `payment_*` / `reconcile`: DB error, missing storage upload during payment proof submission, or bug on state transition.
- **Response Runbook**:
  1. Locate the triggering `request_id` and `order_id` in server logs (`"payment_verify"` / `"integrity"` warnings or `5xx` errors). **Never** log or copy raw GCash references or customer contact fields into chat tickets.
  2. Have an admin inspect `GET /api/admin/orders/:id/integrity` and `GET /api/admin/reconcile` (read-only/audit views first).
  3. If `integrity_check` conflicts follow a deploy or key change, verify `SUKI_INTEGRITY_KEY` matches the backed-up key before writing new state; freeze manual settlements if tampering is suspected.
  4. Review `GET /api/admin/reports` for unexpected fee/refund discrepancies before resuming affected payouts.

### Alert 5: External Dependency Degradation (R2, Google Routes, Resend, Google OAuth)
- **Signal**:
  - `suki_external_calls_total{provider,outcome=~"http_error|timeout|network_error"}` rises above `5%` of calls for `provider` over 5 minutes, OR p95 `suki_external_call_duration_seconds` breaches SLA (e.g. `> 3s`).
- **Response Runbook**:
  1. Identify the degraded `provider` (`google_routes`, `r2_public`, `r2_private`, `resend_email`, `google_oauth`).
  2. Check sanitized upstream warning logs (`HTTP` status or reqwest failure category; URLs/queries and tokens are omitted/redacted).
  3. Validate credentials/quotas in the external provider console (Routes API billing/IP restriction, R2 bucket/key validity, Resend domain/rate limit).
  4. Communicate feature degradation to operators (e.g. delivery quotes returning `503` when Google Routes fails, or password-reset emails delayed).
