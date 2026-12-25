# Recurring Security Review Process

Audit task: `P3-SEC-004` (`rjaysolamo/suki#88`, tracked under `#58`).

This document defines the recurring operational review process for access control, secrets and infrastructure configuration, payment and settlement controls, encrypted backups, and audit-log integrity. It complements [DEPLOYMENT_SECURITY.md](./DEPLOYMENT_SECURITY.md), [SECURITY_REQUIREMENTS.md](./SECURITY_REQUIREMENTS.md), and [PRODUCTION_DEPLOYMENT.md](./PRODUCTION_DEPLOYMENT.md).

Never commit secrets, access/refresh tokens, private keys, personal contact details, payment references, or exact coordinates into Git, issues, or CI logs. Store completed review records in the organization's restricted operational log.

## Review Cadence and Owners

| Cadence | Scope | Primary Owner | Backup Reviewer | Required Evidence |
|---|---|---|---|---|
| **Weekly** | Operational alerts, pending payments/refunds backlog, recent audit events, CI dependency/container security scans, nightly backup completion | Operations Lead (Primary Admin) | Security & Platform Maintainer | Weekly operational check note + CI/backup status |
| **Monthly** | Admin/vendor/courier access review, payment & settlement reconciliation, encrypted backup restore drill, `audit_logs` & `order_integrity` verification | Security & Platform Maintainer | Operations Lead / Database & Infrastructure Maintainer | Sanitized `security-review-check.sh --strict` summary + `restore-test.sh` pass record |
| **Quarterly** (and on staff departure or infra change) | Secrets & key custody/rotation review, TLS/Nginx ingress exposure, `TRUSTED_PROXY_IPS`, DB privilege scoping (API, audit, backup/restore), R2 private bucket ACLs, branch protection | Database & Infrastructure Maintainer | Security & Platform Maintainer | Sanitized `check-ingress-exposure.sh` output + provider/config sign-off |
| **Annual** (and pre-launch) | Independent penetration test (`#86`) and full recovery exercise | Security & Platform Maintainer | Project Owner | External test report & remediation tracker |

An owner must not be the sole reviewer for changes they introduced when a backup reviewer is available. Any high-severity anomaly or missed control blocks release promotion until investigated and tracked with a remediation owner and target date.

---

## 1. Access Review (Weekly Check / Monthly Full Review)

Goal: ensure only authorized, active personnel and approved market partners retain privileged or operational access.

1. **Administrator allowlist & accounts**:
   - Confirm `ADMIN_EMAILS` in host configuration matches the current approved administrator roster.
   - Query `GET /api/admin/users` (or inspect `role = 'admin'` counts via `crates/suki-backend/scripts/security-review-check.sh`) and verify zero unexpected or dormant admin accounts are `active`.
2. **Vendor & courier access**:
   - Review `GET /api/admin/users` for inactive, duplicate, or departed `vendor` and `courier` accounts.
   - Use `PATCH /api/admin/users/{id}` to move dormant or offboarded accounts to `suspended` or `deactivated` (which revokes active `user_sessions` and `sessions` rows immediately).
   - Review `GET /api/admin/pending-approvals` so onboarding applications do not sit unreviewed.
3. **Session & maintenance hygiene**:
   - Confirm `crates/suki-backend/scripts/prune.sql` runs on schedule so expired `user_sessions`, `spent_refresh_tokens`, `password_resets`, and `ingress_attempts` are removed promptly.
   - On any suspected credential compromise or role downgrade, confirm all active sessions for that user are revoked.

---

## 2. Secrets and Infrastructure Configuration Review (Quarterly & On Change)

Goal: verify least-privilege boundaries, secret custody, network isolation, and CI supply-chain scanning remain intact.

1. **Secret inventory & rotation**:
   - Confirm `DATABASE_URL`, `SUKI_INTEGRITY_KEY`, `DATA_ENCRYPTION_KEY`, `SESSION_SIGNING_KEY`, OAuth secrets, and Cloudflare R2 credentials are supplied exclusively by the protected host/secrets manager (never committed in `.env` examples or logs), with host `.env` permissions `0600`.
   - **Current `DATABASE_URL` privilege requirement**: because `suki-api` runs `sqlx::migrate!("./migrations")` on every startup (`crates/suki-backend/src/main.rs`, documented in [PRODUCTION_DEPLOYMENT.md §12](./PRODUCTION_DEPLOYMENT.md)), the `DATABASE_URL` account requires schema-migration (DDL) privileges on the Suki database in addition to DML access. Do **not** revoke DDL privileges from `DATABASE_URL` until a separate migration deployment path is implemented, or the next API restart will fail. Verify instead that `DATABASE_URL` is scoped strictly to the Suki schema (no global or cross-database grants), while `security-review-check.sh` uses a separate read-only account and backups/restores use dedicated backup/restore accounts.
   - Confirm bootstrap admin environment variables are removed after initial setup ([PRODUCTION_DEPLOYMENT.md §8](./PRODUCTION_DEPLOYMENT.md)).
   - Verify the private `age` backup decryption identity (`suki-backup.agekey`) remains offline or in an isolated recovery vault — never on the production host — while only `AGE_RECIPIENT` resides on the backup host.
   - Verify Google Routes API key restrictions (server IP restriction + Routes API only).
   - Rotate compromised or departing-maintainer credentials immediately; follow scheduled rotation for API keys and signing/backup credentials without stranding historical encrypted data.
2. **Ingress, TLS, and runtime hardening**:
   - Run `crates/suki-backend/scripts/check-ingress-exposure.sh --https-url https://<domain>` and `--local` (or run the `Post-deployment smoke checks` GitHub Actions workflow) to verify HTTPS-only ingress, TLS certificate validity/renewal, and loopback binding (`BIND_ADDR=127.0.0.1:8080`, `COOKIE_SECURE=true`, explicit HTTPS `APP_ORIGIN`).
   - Validate Nginx configuration (`nginx -t`) and confirm `limit_req_zone` / upload size limits and `X-Real-IP` overwrite behavior match `TRUSTED_PROXY_IPS`.
   - Confirm MariaDB listens on loopback/private interface only, `DATABASE_URL` is scoped to the Suki schema only (until runtime/migration privilege separation is implemented), and read-only audit (`security-review-check.sh`) and backup/restore accounts remain separated.
   - Confirm Cloudflare R2 buckets storing private evidence/media deny anonymous public reads and no public fallback exists.
3. **CI & dependency scanning**:
   - Review weekly scheduled runs of `.github/workflows/security.yml` (`cargo audit` and Trivy repository/image scans), Dependabot PRs, and GitHub `main` branch protection / required status checks ([CI_CD.md](./CI_CD.md)).

---

## 3. Payment and Settlement Controls Review (Weekly & Monthly)

Goal: detect manual payment verification drift, stuck financial states, refund anomalies, or unsettled deliveries.

1. **Pending verification & refund aging**:
   - Inspect `GET /api/admin/payments/pending` and `crates/suki-backend/scripts/security-review-check.sh` output for payments stuck in `under_verification` or refunds stuck in `pending` for more than 24 hours.
2. **Financial & margin reconciliation**:
   - Inspect `GET /api/admin/reports` for orders with negative `margin_centavos`, refunds exceeding delivery expectations, or delivered single-vendor marketplace orders missing `vendor_settlements` records.
   - Verify via audit logs (`GET /api/admin/audit`) that payment verifications (`payment.verify`), refunds (`refund.process`), and manual settlements occur only under authorized admin/assigned-courier workflows and that rejected incremental payments never corrupt prior paid totals.

---

## 4. Backup and Audit-Log Integrity Review (Monthly & After Upgrades)

Goal: prove encrypted backups can actually restore cleanly and confirm order integrity chains and audit trails have not been bypassed or tampered with.

1. **Encrypted backup & isolated restore drill**:
   - Confirm nightly `crates/suki-backend/scripts/backup.sh` runs succeeded and encrypted `.sql.gz.age` archives plus paired vendor media archives are copied off-host.
   - Restore a selected encrypted backup into an empty `_restore` database on a trusted recovery host using `crates/suki-backend/scripts/restore-test.sh` ([PRODUCTION_DEPLOYMENT.md §13.3](./PRODUCTION_DEPLOYMENT.md)).
   - Compare restored table row counts against source expectations, confirm `suki-api` startup schema verification passes against the restored database, then drop the temporary `_restore` database and record the result.
   - Note: `.github/workflows/database-backup.yml` validates script round-trip correctness on synthetic MariaDB fixtures; it does not replace monthly restoration of production backups.
2. **Audit-log & integrity-chain verification**:
   - Run `crates/suki-backend/scripts/security-review-check.sh --strict` with read-only `MYSQL_CNF` credentials against the target schema to confirm:
     - `unsealed_order_integrity == 0` (`order_integrity.tag IS NULL` indicates unsealed or direct out-of-band DB writes)
     - `orders_without_integrity == 0`
     - `audit_logs` action summary aligns with expected administrative operations (`user.approve`, `user.reject`, `user.update`, `payment.verify`, `refund.process`, `settings.update`).
   - Run `GET /api/admin/orders/{id}/integrity` on a sample of recent completed, refunded, and canceled orders to confirm `first_invalid_transaction` and `first_invalid_message` are `null` and `snapshot` is `verified`.

---

## Non-Secret Review Evidence Template

Store completed entries in the private operations log (never paste secret values, PII, or GCash references into public issues):

```markdown
- Review Date (UTC): YYYY-MM-DD
- Cadence / Trigger: Weekly | Monthly | Quarterly | Post-Incident | Pre-Launch
- Primary Reviewer / Backup Reviewer: <name> / <name>
- Access Review: ADMIN_EMAILS verified (N active admins); dormant vendor/courier accounts reviewed (N suspended/deactivated); pending queue clear (Y/N)
- Secrets & Infra Review: .env/key custody checked (Y/N); check-ingress-exposure.sh result (PASS/FAIL); security.yml & Dependabot status (PASS/OPEN)
- Payment & Settlement Controls: pending verifications >24h (N); pending refunds >24h (N); delivered unsettled vendor orders (N); report anomalies (none / ticket #)
- Backups & Audit-Log Integrity: restore-test.sh timestamp & result (PASS/FAIL); security-review-check.sh --strict (PASS/FAIL); sampled /integrity orders (N verified, 0 invalid)
- Follow-Up Actions & Owner: <issue link or "None">
```
