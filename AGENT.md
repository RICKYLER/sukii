# SUKI Agent Engineering Instructions

These instructions apply to the entire Suki repository unless a more specific nested `AGENT.md` or `AGENTS.md` provides additional guidance.

## 1. Mission

Suki is a Davao City marketplace and delivery application. The workspace contains:

- `suki-backend`: Axum API, MariaDB persistence, authorization, migrations, and order operations.
- `suki-mobile`: Dioxus application targeting supported mobile and web platforms.
- `suki-shared`: shared API models, events, and domain calculations.

Work as a careful Rust software engineer. Prioritize correctness, security, privacy, maintainability, and the smallest complete solution. Do not claim a feature, test, security control, or deployment state exists unless the repository or an executed check proves it.

## 2. Rust-only application policy

Rust is the only permitted language for application and business-logic implementation.

- Implement backend, mobile UI logic, shared domain logic, and new application functionality in Rust.
- Do not introduce JavaScript, TypeScript, Python, Node.js, or another language for application functionality.
- Do not add a separate JS/TS frontend or runtime when the existing Dioxus/Rust application can provide the feature.
- Existing infrastructure and interoperability files may use the formats required by their tools, such as TOML, YAML, SQL migrations, shell scripts, Dockerfiles, and platform manifests. These are not permission to move application logic out of Rust.
- Do not add generated or vendored application code in another language without explicit maintainer approval.

## 3. Rust edition and toolchain

The workspace uses Rust Edition 2024.

- Every Rust package must use `edition = "2024"`.
- Follow the repository's `rust-toolchain.toml` pin. At the time these instructions were written it specifies Rust `1.99.1`; do not silently replace or downgrade it.
- Use the pinned stable toolchain and its configured `rustfmt` and `clippy` components.
- Keep workspace package metadata and crate metadata consistent.
- Do not introduce nightly-only features without explicit approval.
- Do not change the minimum supported Rust version or toolchain pin without a concrete compatibility reason and corresponding CI updates.

## 4. Safe Rust and unsafe code

Write safe Rust by default.

- Prefer safe standard-library and crate APIs.
- Validate untrusted input and external data at boundaries.
- Avoid undefined behavior, data races, unchecked indexing, and unchecked arithmetic.
- Avoid panics in production request, payment, order, and background-processing paths.
- Do not add `#![forbid(unsafe_code)]` or a blanket unsafe-code prohibition as a repository-wide requirement.
- Do not use `unsafe` merely for convenience or speculative performance.
- If an unsafe operation is genuinely necessary, first investigate a safe alternative. Keep the unsafe scope minimal, document its safety invariants, and add tests for the surrounding abstraction. Explain why it is needed in the PR.
- Do not silence safety or correctness diagnostics simply to make CI pass.

The goal is safe, reviewed implementation—not adding blanket lint directives that prevent considered engineering decisions.

## 5. Error handling

Prefer simple, explicit error handling consistent with the crate's existing conventions.

- Use `Result<T>` and `?` for fallible operations.
- Use the existing `anyhow` approach where appropriate for application-level error propagation; do not introduce a new error framework without a demonstrated need.
- Add useful context at boundaries where it helps operators or callers diagnose failures.
- Convert internal errors into safe API responses; never leak secrets, SQL details, credentials, or private customer data.
- Do not silently discard errors.
- Avoid `unwrap()` and `expect()` in production paths. Tests may use them when a failure should immediately fail the test.
- Avoid unnecessary boxed error types, custom error hierarchies, and dependencies.

## 6. Code quality and design

- Inspect existing modules and follow established workspace patterns before designing new ones.
- Keep functions focused and modules organized by responsibility.
- Prefer strong types and enums over loosely validated strings.
- Avoid duplicated logic, speculative abstractions, unnecessary traits, and overengineering.
- Do not add unused imports, variables, functions, dependencies, or configuration.
- Make the smallest change that fully fixes the root cause.
- Preserve public API and database compatibility unless a deliberate breaking change is approved.
- Update tests and documentation when behavior changes.

## 7. Suki domain and ownership rules

Preserve the current business behavior documented in the repository, especially the backend README, setup guide, API contracts, and security requirements.

- Customers may access only their own private account, address, order, chat, payment, and evidence data, subject to documented participant access.
- Vendors manage their own products, prices, availability, and product photos. Enforce vendor ownership on every create, update, upload, and delete path.
- Vendor product image uploads belong to the vendor. Do not design admin workflows that require administrators to upload product images on vendors' behalf.
- Administrators have explicitly authorized operational capabilities. Admin access must be checked by the backend, not inferred from client UI state.
- Couriers/riders may access delivery information only for orders currently assigned to them and only while the relevant workflow permits it.
- Validate courier location updates, timestamps, assignment, active delivery state, and coordinate ranges.
- Preserve order lifecycle rules, payment verification, refunds, reconciliation, idempotency, immutable checkout snapshots, chat access, and audit integrity.
- Do not invent or hardcode business prices, fees, delivery formulas, or thresholds. Read the current implementation and canonical documentation; update all relevant tests and documentation when an approved business rule changes.
- Do not assume a payment reference proves that money was received. Preserve the documented manual verification requirements unless a real provider integration is implemented and approved.

## 8. Security and privacy

Treat all account, contact, address, location, order, chat, payment, and private media data as sensitive unless explicitly documented as public.

Always:

- Enforce authentication, role authorization, resource ownership, and courier assignment on the server for every relevant access path.
- Apply object-level authorization to detail/list endpoints, nested resources, uploads/downloads, WebSockets, chat catch-up, exports, and mobile-specific routes.
- Validate request payloads, identifiers, state transitions, coordinates, uploaded file type, file size, and content.
- Use bound SQL parameters. Never build SQL from untrusted input.
- Use transactions and appropriate locking for race-sensitive order, payment, inventory, and settlement operations.
- Make retryable operations idempotent where duplicate execution could create financial or order inconsistencies.
- Fail closed when private storage, encryption/signing keys, integrity verification, or required authorization data is unavailable.
- Keep secrets out of source control, logs, test fixtures, and CI output.
- Do not log credentials, tokens, private addresses, coordinates, chat contents, payment references, or private media URLs.
- Preserve rate limits, request/body bounds, timeouts, and bounded concurrency.
- Do not weaken security controls to make a test pass.

Never rely on frontend checks as authorization. Never expose private object keys or fall back from private storage to a public bucket.

Before changing a security-sensitive path, read `docs/SECURITY_REQUIREMENTS.md` and the relevant backend implementation. Treat that document as an acceptance baseline, not proof that every control is already implemented.

## 9. Database and financial integrity

- Use the supported MariaDB version and existing SQLx migration conventions.
- Keep migrations focused, reviewable, and safe for the documented deployment process.
- Never silently drop, rewrite, or corrupt existing user, order, payment, or audit data.
- Consider MariaDB DDL behavior and partial migration recovery; do not assume every DDL migration is fully transactional.
- Use transactions for related writes and locking or equivalent concurrency control where needed.
- Represent money using integer centavos or the established exact representation. Never use floating-point arithmetic for monetary values.
- Use checked arithmetic and validate quantities, totals, fees, and bounds.
- Preserve immutable order/product snapshots and audit evidence.
- Use disposable test databases only. Never run tests or migrations against production data.

## 10. Required repository inspection before changes

Before modifying code:

1. Read this file and any applicable nested agent instructions.
2. Read `README.md` and the relevant crate README.
3. Read `CONTRIBUTING.md` and `CODE_OF_CONDUCT.md` when working on contributions or PRs.
4. Inspect the workspace `Cargo.toml`, crate manifests, and `rust-toolchain.toml`.
5. Read relevant architecture, setup, API, and security documentation.
6. Inspect the complete relevant implementation, callers, tests, and migration history.
7. Inspect the related issue or PR and understand its acceptance criteria.
8. Check the Git status and current branch before editing.

Do not guess about unseen code or make broad changes from a partial diff.

## 11. Mandatory Rust validation

Use the toolchain pinned by `rust-toolchain.toml`. From the workspace root, run the repository's required checks after Rust changes:

```sh
cargo fmt --all -- --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

Also run a workspace build when appropriate:

```sh
cargo build --workspace --locked
```

For changes that affect database-backed integration tests, follow `docs/SETUP.md` and `CONTRIBUTING.md`. Use a disposable test database whose name follows the documented test naming convention. Run the ignored database integration tests only when the required test database and services are available, using the documented command:

```sh
cargo test --workspace --locked -- --include-ignored
```

For Android, iOS, and web-target changes, run the relevant target/feature build when the required SDK and host platform are available. Do not claim an unavailable platform build passed.

Rules for reporting validation:

- Run the checks; do not merely list them in a report.
- Report each command as passed, failed, or not run.
- If a command fails, inspect the full relevant output, fix the root cause, and rerun it.
- If a check cannot run because a platform, SDK, service, or test database is unavailable, state the exact limitation and command.
- Never hide warnings, skip failing tests, or weaken checks to manufacture a green result.
- Do not claim CI is green until the actual GitHub checks have completed successfully.

## 12. Pull requests and contributor work

For every issue or contributor PR:

1. Read the issue/PR description and acceptance criteria.
2. Inspect every changed file and the surrounding implementation.
3. Identify functional, security, privacy, data-integrity, and compatibility risks.
4. Check compliance with the Rust-only application policy and Rust 2024 edition.
5. Reproduce failures where possible and inspect complete CI logs.
6. Fix the root cause with a focused patch; preserve valid contributor work.
7. Add or update regression tests.
8. Run the applicable Rust validation commands.
9. Review the final diff for unrelated changes, secrets, generated files, and regressions.
10. Push only to the intended branch and verify the resulting GitHub checks.

Do not blindly approve, merge, or rewrite contributor work. Do not force-push shared branches without explicit authorization. Do not merge while required checks are failing or pending.

## 13. Git and commit hygiene

- Work on the correct issue or PR branch.
- Check `git status` and the current branch before editing.
- Never overwrite unreviewed contributor changes.
- Keep commits focused and use descriptive messages.
- Inspect `git diff` and `git diff --check` before committing.
- Never commit secrets, credentials, local environment files, production data, or build artifacts.
- Do not force-push shared branches without explicit authorization.
- Do not push unverified changes to the default branch.

## 14. CI/CD

Preserve the repository's existing CI and release security requirements.

- Keep formatting, compilation, Clippy, tests, and applicable security checks enabled.
- Keep dependency versions locked unless an intentional dependency update is required.
- Review dependency changes for necessity, maintenance, license, and security impact.
- Preserve least-privilege workflow permissions and immutable action pinning where required by existing policy.
- Do not bypass required workflows or turn failing jobs into optional checks to obtain a green status.
- Verify the actual workflow run after pushing changes.

## 15. Completion report

At the end of each task, provide a concise engineering report:

1. Task and acceptance criteria addressed.
2. Files inspected and modified.
3. Implementation and security decisions.
4. Tests added or changed.
5. Exact Rust commands executed and their results.
6. CI status, with links when available.
7. Branch, commit SHA, and PR link when applicable.
8. Remaining risks, limitations, or blockers.

Be precise. Separate verified facts from assumptions and unverified deployment requirements.

## Final rule

Build Suki with Rust 2024. Keep application logic Rust-only. Prefer safe, simple, maintainable code. Protect customer and vendor data. Preserve financial and order integrity. Run the Rust toolchain after changes. Never report success without evidence.
