# Continuous Dependency, Repository, and Container Vulnerability Scanning

Audit task: `P3-SEC-003` (`rjaysolamo/suki#87`, tracked under `#58`).

This document defines Suki's continuous vulnerability scanning controls, ownership, remediation SLAs, exception handling, and non-bypassability guarantees across Rust dependencies, repository configuration, and backend release artifacts. It complements [CI_CD.md](./CI_CD.md), [SECURITY_REQUIREMENTS.md](./SECURITY_REQUIREMENTS.md), and [DEPLOYMENT_SECURITY.md](./DEPLOYMENT_SECURITY.md).

---

## 1. Scan Coverage and Triggers

| Control | Workflow / Job | Scope & Scanners | Triggers | Gate & Visibility |
|---|---|---|---|---|
| **Rust dependency audit** | `.github/workflows/security.yml` -> `rust-audit` (`Rust dependency audit`) | `cargo audit` (pinned `cargo-audit` `0.23.0`) against workspace `Cargo.lock` (`suki-backend`, `suki-mobile`, `suki-shared`, `landing`) | `pull_request`, `push` (`main`), daily `schedule` (`02:00 UTC`), `workflow_call`, `workflow_dispatch` | Fails job on any RustSec vulnerability (`RUSTSEC-*`); writes job summary |
| **Repository & Dockerfile scan** | `.github/workflows/security.yml` -> `filesystem` (`Repository and Dockerfile scan`) | Trivy `fs` (`vuln,misconfig,secret`, `HIGH,CRITICAL`) across repository files, `Cargo.lock`, and `Dockerfile` | Same as above | Blocks on `exit-code: '1'`; uploads `trivy-fs.sarif` as workflow artifact `trivy-filesystem-sarif` (14-day retention) |
| **Container image scan** | `.github/workflows/security.yml` -> `container` (`Build and scan backend image`) | Fresh `docker build --pull --no-cache` of `Dockerfile`; Trivy `image` (`vuln,secret`, `HIGH,CRITICAL`) | Same as above | Blocks on fixable `HIGH,CRITICAL` (`exit-code: '1'`); uploads `trivy-image.sarif` **including unfixed findings** as workflow artifact `trivy-container-sarif` (14-day retention) |
| **Release artifact verification** | `.github/workflows/release.yml` -> `publish` (`Build and publish backend image`) | Requires `validate` (`rust.yml`) and `security` (`security.yml`); builds release digest with `pull: true` and `no-cache: true`; scans exact GHCR digest before tag promotion | `push` tags (`v*`) | Blocks tag promotion (`docker buildx imagetools create`) on `HIGH,CRITICAL`; uploads `trivy-release-image.sarif` as workflow artifact `trivy-release-image-sarif` (14-day retention) with BuildKit provenance & SBOM |
| **Automated dependency PRs** | `.github/dependabot.yml` | Weekly dependency update PRs for `cargo` (`/`), `github-actions` (`/`), and `docker` (`/`) | Weekly schedule | Routed through required PR validation and `Security scanning` checks |

### Scope Notes

- **On-chain workspace (`onchain/`)**: `onchain/` is currently a separate Cargo workspace (`anchor-lang` / `solana-sdk`) without a committed `onchain/Cargo.lock` and is validated separately in `.github/workflows/onchain.yml`. Once `onchain/` dependencies are stabilized and locked, add `onchain/Cargo.lock` coverage to `rust-audit` and `dependabot.yml`.
- **Android APK artifact**: `.github/workflows/android-apk.yml` produces an unsigned test APK from the root `Cargo.lock`, whose Rust dependencies are covered by `rust-audit` and `filesystem` Trivy scans on every PR.

---

## 2. Ownership and Remediation SLAs

All security scan alerts and dependency advisories must have an assigned owner and be remediated within the following maximum SLA from detection:

| Severity / Finding Class | Primary Owner | Backup Reviewer | Maximum Remediation SLA | Release & Merge Impact |
|---|---|---|---|---|
| **Critical** (fixable CVE, RustSec vulnerability, or leaked secret) | Security & Platform Maintainer (`@rjaysolamo`) | Database & Infrastructure Maintainer | **24 hours** | Fails required PR security checks (blocks PR merges once `main` branch protection/ruleset is enforced per [CI_CD.md](./CI_CD.md)) and blocks `v*` release tag promotion immediately |
| **High** (fixable CVE, RustSec vulnerability, or high-risk IaC/Dockerfile misconfiguration) | Security & Platform Maintainer (`@rjaysolamo`) | Database & Infrastructure Maintainer | **7 days** | Fails required PR security checks (blocks PR merges once `main` branch protection/ruleset is enforced per [CI_CD.md](./CI_CD.md)) and blocks `v*` release tag promotion |
| **Medium** | Component Owner (per `.github/CODEOWNERS`) | Security & Platform Maintainer | **30 days** | Tracked in an issue with owner and target milestone |
| **Low / Informational** | Component Owner (per `.github/CODEOWNERS`) | Security & Platform Maintainer | **90 days** | Tracked and resolved in routine dependency batches |

### Triage Workflow

1. **Automated visibility**: Any failed run in `Security scanning` or `Backend container release` triggers `.github/workflows/ci-failure-report.yml` to publish the workflow name, commit SHA, and run URL in `$GITHUB_STEP_SUMMARY`, and Trivy SARIF reports are retained for 14 days as downloadable GitHub Actions artifacts (`trivy-filesystem-sarif`, `trivy-container-sarif`, `trivy-release-image-sarif`).
2. **Owner assignment**: `.github/CODEOWNERS` assigns review ownership on `.github/workflows/`, `.github/dependabot.yml`, `Dockerfile`, `Cargo.toml`, `Cargo.lock`, and security policy docs. Unassigned alerts default to the Security & Platform Maintainer.
3. **Unfixed upstream CVEs**: Unfixed `HIGH`/`CRITICAL` OS package CVEs in the container image do not silently disappear—`trivy-image.sarif` is always uploaded as the `trivy-container-sarif` workflow artifact so the Security & Platform Maintainer can evaluate mitigations, base-image switches, or compensating controls within the SLA window.

---

## 3. Temporary Exceptions and Waiver Policy

Do **not** silence scan failures by disabling workflow triggers, adding `continue-on-error: true`, or deleting assertions. A temporary exception (`.trivyignore` or `.cargo/audit.toml` ignore entry) is permitted **only** when no upstream fix exists or the vulnerable code path is provably unreachable, and only when **all** of the following are recorded in the commit/PR and exception comment:

1. **Advisory ID**: Exact `CVE-*` or `RUSTSEC-*` identifier.
2. **Owner**: Named maintainer responsible for tracking upstream fixes.
3. **Justification & Compensating Control**: Technical explanation of why the finding is unreachable or mitigated in Suki.
4. **Hard Expiration Date**: Maximum **30 days** for `HIGH`/`CRITICAL` findings (or **90 days** for `MEDIUM`/`LOW`), after which the waiver must be removed or re-approved.
5. **Approval**: Explicit review approval from the Security & Platform Maintainer (or Backup Reviewer if the primary owner authored the change).

---

## 4. Non-Bypassability Rules

- `.github/workflows/security.yml` must **not** define `paths` or `paths-ignore` filters on `pull_request`, ensuring every PR runs all security checks and branch protection cannot hang on skipped checks.
- No job or blocking gate in `security.yml` or `release.yml` may set `continue-on-error: true`.
- `concurrency.cancel-in-progress` is restricted to `pull_request` events (`${{ github.event_name == 'pull_request' }}`) so `main` pushes, daily scheduled scans, and `v*` tag releases always run to completion.
- `release.yml` must require `needs.validate.result == 'success' && needs.security.result == 'success'`, must build without stale OS package cache (`pull: true`, `no-cache: true`), and must scan the published digest before promoting `:v*` or `:latest` tags.
- GitHub `main` branch protection / rulesets (`#23`) must require the exact status checks listed in [CI_CD.md](./CI_CD.md).
