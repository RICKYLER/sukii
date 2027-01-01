# Security Requirements: Confidentiality, Integrity, and Availability

This document defines the minimum security outcomes for Suki. It is an engineering acceptance baseline, not a claim that every control has already been implemented or independently verified.

Suki handles account identifiers, contact details, delivery locations, order history, chat, payment references, product-request photos, and order evidence. Treat this data as private unless a field is explicitly intended for public display.

## Security objectives

### 1. Confidentiality — prevent unauthorized disclosure

- Deny access by default. Every authenticated API handler must enforce the required role and the resource's ownership or assignment; authentication alone is not authorization.
- Enforce object-level authorization for orders, saved addresses, product requests, photos, evidence, chat history and WebSockets, payments, refunds, settlements, live locations, vendor records, and administrative resources.
- Customers may access only their own private records. Vendors may access only the minimum order data and line items needed to fulfill their own orders. Couriers may access delivery data only for currently assigned orders. Administrative access must be explicit and audited.
- Keep private media in a private object bucket. Never expose private object keys through a public URL or fall back to a public bucket when private storage is unavailable.
- Minimize API responses: do not return password hashes, session credentials, internal audit data, unrelated customer details, or secrets.
- Never log passwords, access/refresh tokens, encryption keys, full payment references, private addresses, coordinates, chat contents, or private media URLs.
- Protect transport with HTTPS and secure cookies in production. Restrict database network access and use separate, least-privilege migration and runtime database credentials where supported.
- Protect database backups, snapshots, and binary logs with access controls and encryption before they leave the trusted host. A field-encryption feature does not encrypt the whole database or historical backups.
- Keep encryption and signing keys outside source control and database backups. Document key backup, rotation, revocation, and recovery procedures.

### 2. Integrity — prevent unauthorized changes

- Every write must authenticate the actor, authorize the exact resource, validate input, and enforce the permitted state transition on the server.
- Re-check ownership and assignment inside the transaction that performs a sensitive write. Use row locks or equivalent concurrency control for order, payment, inventory, and other race-sensitive transitions.
- Derive prices, totals, fees, payment state, courier assignment, and vendor settlement eligibility from trusted server-side records; never trust client-supplied totals or role claims.
- Make checkout and payment operations idempotent where retries could duplicate orders, charges, references, refunds, or settlements.
- Preserve append-only or tamper-evident audit evidence for sensitive state changes. Verify integrity before allowing subsequent sensitive mutations where the design requires it.
- Restrict database write privileges and monitor for writes that bypass the API. Database triggers and signatures are defense-in-depth, not substitutes for application authorization.
- Do not silently ignore failed integrity checks, signature failures, missing encryption keys, or malformed protected data. Fail closed and alert operators.

### 3. Availability — resist disruption and recover safely

- Enforce request, connection, upload, WebSocket, and expensive-operation limits at the ingress as well as in the application. Per-process limits alone are not sufficient for multiple instances and may reset on restart.
- Bound request bodies, upload sizes, concurrent work, database pool usage, query time, and external-provider timeouts. Reject abusive or malformed input early.
- Use bounded queues and graceful degradation for non-critical integrations. A slow external provider must not exhaust all API workers or database connections.
- Monitor service health, error rates, saturation, authentication abuse, rate-limit events, database health, backup completion, and restore-test results. Alert on sustained failures.
- Maintain encrypted, access-restricted backups and regularly test restores into a disposable environment. Define recovery time and recovery point objectives before production.
- Test graceful shutdown, database outage handling, overload behavior, and recovery without exposing or corrupting customer data.

## Required security test coverage

Before a production release, automated tests must cover at least:

- Horizontal access: one customer cannot read or mutate another customer's records by changing an ID.
- Role boundaries: vendors cannot access unrelated vendors' data; couriers cannot access unassigned orders; customer, vendor, courier, and admin routes enforce their documented permissions.
- Admin identity boundary: only the single configured administrator email with an active database `admin` role can access the Admin Dashboard or admin APIs; empty/multiple-email configuration fails closed; a non-admin account using the configured email does not gain admin privileges.
- Alternate access paths: repeat authorization checks for list/detail endpoints, nested resources, media downloads, chat catch-up, WebSockets, exports, and any mobile-specific routes.
- Write integrity: forged totals, unauthorized status transitions, replayed requests, duplicate payment references, stale assignments, and concurrent updates are rejected safely.
- Protected data: ciphertext authentication/context checks, missing or incorrect keys, private-media storage failures, and migration/backfill failures fail closed.
- Abuse resistance: rate limits, upload/body limits, bounded concurrency, timeouts, and multi-instance ingress controls behave as configured.
- Operational recovery: backup encryption, restore tests, key recovery, and incident response procedures are exercised.

Tests must use synthetic fixtures and disposable databases only. Never put real customer information, production credentials, or secrets in tests, logs, commits, or CI artifacts.

## Current implementation notes and known gaps

The repository currently contains useful defense-in-depth controls, including Argon2id password hashing, AES-256-GCM field encryption for selected delivery/address/receipt data, ownership checks in inspected order and saved-address paths, private media routes that fail closed when the private bucket is not configured, and application-level rate limits.

These controls do **not** establish that all user information is encrypted at rest or that all endpoints are correctly authorized. Identity/contact fields, chat and other operational records may remain queryable in MariaDB. The documented rate limits are process-local; ingress enforcement is still required for distributed deployments. Backup encryption, Cloudflare bucket policy, TLS, secret storage, runtime database privileges, monitoring, and account-erasure procedures depend on deployment configuration and must be verified separately.

Do not mark an objective complete based only on this document or on passing CI. Completion requires code review, negative authorization tests, deployment verification, and an operational recovery exercise. Record unresolved risks explicitly; never weaken a security control merely to make a test pass.

## Required Rust validation

Run these commands from the workspace root using the pinned toolchain in `rust-toolchain.toml`:

```sh
cargo fmt --all -- --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

All four checks must pass for a ready pull request. If a check cannot run because a required platform or disposable service is unavailable, report the exact command and output. Never claim a check passed unless it actually ran.
