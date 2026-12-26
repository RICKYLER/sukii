# Suki CI/CD

## Pull request validation

The Rust workspace workflow is the required validation pipeline:
- actionlint validates workflow syntax;
- formatting, workspace compilation, Clippy and workspace tests run against the pinned Rust toolchain;
- MariaDB 11.8 is provided for database-backed tests;
- Android and iOS native compile checks run in the native matrix.

The security workflow audits locked Rust dependencies and scans the repository, Dockerfile and built backend image for high/critical findings on every PR, `main` push, daily schedule, and release tag. A failing security scan blocks the workflow and release tag promotion; do not bypass it to publish a release. See [SECURITY_SCANNING.md](./SECURITY_SCANNING.md) for scan coverage, remediation owners, SLAs, and waiver rules.

## Android artifact

The Android APK workflow builds a release APK and uploads it as an **unsigned** short-lived artifact. It is for build verification and device testing only. It is not a Play Store-ready signed release. Production signing must be added only after the project owner configures protected signing secrets and confirms the package/application ID and signing-key custody procedure.

## Backend image release

Pushing a `v*` tag runs the required Rust workflow and security workflow, builds a fresh backend image digest without stale OS layer cache (`pull: true`, `no-cache: true`), scans that exact GHCR digest with Trivy, uploads its SARIF report artifact, and only then promotes `:v*` and `:latest` tags with BuildKit provenance and an SBOM. SBOM/provenance are metadata, not a substitute for vulnerability scanning.

<!-- coderabbit-ai-generated:v1 -->

<!-- coderabbit-ai-generated-section:v1:683d61c5f7f551fca9a07af58dedb74f137f455937a42d3945e2a9674e963527 -->

The backend image runs as UID/GID 65532. Mounted files must be readable by that user, and the configured bind port must be unprivileged (1024 or higher).

<!-- /coderabbit-ai-generated:v1 -->

## Deployment and verification

The repository currently documents the API's operational requirements but does not define a deployment host, deployment credentials, a compose/manifest file, or a target environment. Therefore this repository does not perform an automatic production deployment. Do not add a guessed SSH/Docker deployment command: it could stop the wrong service or deploy without the required database, integrity, encryption, session and Maps secrets.

After an operator deploys to an HTTPS environment, run **Post-deployment smoke checks** with the API base URL. It checks `/api/health` (including database readiness) and verifies plain HTTP and the direct backend port (`direct_port`, default `8080`) are not reachable outside the TLS ingress path. A failed check is a failed deployment verification and requires investigation/rollback; it must not be marked successful.

Before adding automated staging/production deployment, define:
- hosting provider and deployment target;
- staging and production GitHub Environments and required reviewers;
- secret storage for DATABASE_URL, SUKI_INTEGRITY_KEY, DATA_ENCRYPTION_KEY, SESSION_SIGNING_KEY, APP_ORIGIN, COOKIE_SECURE, Maps and R2 configuration;
- migration/backup/restore and rollback procedure;
- ingress/TLS, health-check and monitoring/alerting endpoints.

## Failure handling

Build downloads use bounded retries where supported. CI failure diagnostics publish the failed run link and commit SHA. Retrying transient infrastructure failures is safe; blindly rewriting source code, disabling tests/scans, or automatically deploying after a failed check is not. Fix code or workflow defects on a pull-request branch and require all protected checks to pass.

## Main branch protection

Configure GitHub branch protection or a repository ruleset for `main`:
- require pull requests;
- require the Rust workspace checks and security checks;
- require branches to be up to date before merging;
- require at least one approval (if maintainers are available);
- dismiss stale approvals after new commits;
- require conversation resolution;
- block force pushes and branch deletion;
- do not allow administrators to bypass the rules unless there is a documented emergency process.

Required check names must match the actual check names emitted by GitHub Actions:
- `Validate GitHub Actions workflows`
- `Required Rust validation`
- `android build`
- `ios build`
- `Rust dependency audit`
- `Repository and Dockerfile scan`
- `Build and scan backend image`

Enable protection only after the workflows have run and the exact check names are visible in GitHub.
