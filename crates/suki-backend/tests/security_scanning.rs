use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf()
}

fn read_repo_file(rel: &str) -> String {
    std::fs::read_to_string(repo_root().join(rel))
        .unwrap_or_else(|e| panic!("failed to read `{rel}`: {e}"))
}

fn assert_all_external_actions_sha_pinned(workflow_path: &str, body: &str) {
    for (idx, line) in body.lines().enumerate() {
        let trimmed = line.trim();
        let Some(rest) = trimmed
            .strip_prefix("uses:")
            .or_else(|| trimmed.strip_prefix("- uses:"))
        else {
            continue;
        };
        let action_ref = rest
            .split('#')
            .next()
            .unwrap_or("")
            .trim()
            .trim_matches('"')
            .trim_matches('\'');
        if action_ref.starts_with("./") {
            continue;
        }
        let Some((name, rev)) = action_ref.split_once('@') else {
            panic!(
                "{workflow_path}:{}: action `{action_ref}` missing `@<sha>`",
                idx + 1
            );
        };
        assert!(
            rev.len() == 40 && rev.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
            "{workflow_path}:{}: action `{name}` must be pinned to a 40-char commit SHA, got `{rev}`",
            idx + 1
        );
    }
}

#[test]
fn security_workflow_covers_continuous_triggers_and_is_non_bypassable() {
    let sec = read_repo_file(".github/workflows/security.yml");
    assert_all_external_actions_sha_pinned(".github/workflows/security.yml", &sec);

    for required in [
        "workflow_call:",
        "pull_request:",
        "push:",
        "branches: [main]",
        "schedule:",
        "cron:",
        "workflow_dispatch:",
        "cancel-in-progress: ${{ github.event_name == 'pull_request' }}",
        "test -f Cargo.lock",
        "cargo install cargo-audit --version",
        "--locked",
        "cargo audit",
        "scan-type: fs",
        "scanners: vuln,misconfig,secret",
        "severity: HIGH,CRITICAL",
        "exit-code: '1'",
        "name: trivy-filesystem-sarif",
        "path: trivy-fs.sarif",
        "docker build --pull --no-cache --tag suki-backend:ci --file Dockerfile .",
        "image-ref: suki-backend:ci",
        "scanners: vuln,secret",
        "output: trivy-image.sarif",
        "name: trivy-container-sarif",
        "path: trivy-image.sarif",
    ] {
        assert!(
            sec.contains(required),
            ".github/workflows/security.yml missing `{required}`"
        );
    }

    assert!(
        !sec.contains("github/codeql-action/upload-sarif"),
        "security.yml must upload SARIF as workflow artifacts rather than GitHub Code Scanning"
    );
    assert!(
        !sec.contains("continue-on-error: true"),
        "security.yml must never ignore scan errors with continue-on-error: true"
    );
    assert!(
        !sec.contains("paths:") && !sec.contains("paths-ignore:"),
        "security.yml must not filter pull_request triggers by path so required checks cannot hang or bypass"
    );
}

#[test]
fn release_workflow_gates_on_security_and_scans_published_digest() {
    let rel = read_repo_file(".github/workflows/release.yml");
    assert_all_external_actions_sha_pinned(".github/workflows/release.yml", &rel);

    for required in [
        "\"v*\"",
        "uses: ./.github/workflows/rust.yml",
        "uses: ./.github/workflows/security.yml",
        "needs: [validate, security]",
        "needs.validate.result == 'success' && needs.security.result == 'success'",
        "packages: write",
        "pull: true",
        "no-cache: true",
        "push-by-digest=true",
        "provenance: mode=max",
        "sbom: true",
        "image-ref: ${{ steps.repo.outputs.image }}@${{ steps.build.outputs.digest }}",
        "scanners: vuln,secret",
        "severity: HIGH,CRITICAL",
        "exit-code: '1'",
        "name: trivy-release-image-sarif",
        "path: trivy-release-image.sarif",
        "docker buildx imagetools create",
    ] {
        assert!(
            rel.contains(required),
            ".github/workflows/release.yml missing `{required}`"
        );
    }

    assert!(
        !rel.contains("github/codeql-action/upload-sarif"),
        "release.yml must upload SARIF as workflow artifacts rather than GitHub Code Scanning"
    );
    assert!(
        !rel.contains("continue-on-error: true"),
        "release.yml must never bypass failed release scans"
    );

    let scan_idx = rel
        .find("Scan published release digest before tagging")
        .expect("release digest scan step");
    let promote_idx = rel
        .find("Promote verified release digest to tags")
        .expect("release tag promotion step");
    assert!(
        scan_idx < promote_idx,
        "release digest scan must occur before promoting :v* / :latest tags"
    );

    let failure_report = read_repo_file(".github/workflows/ci-failure-report.yml");
    assert!(failure_report.contains("Security scanning"));
    assert!(failure_report.contains("Backend container release"));
}

#[test]
fn security_scanning_policy_documents_owners_slas_and_required_checks() {
    let dependabot = read_repo_file(".github/dependabot.yml");
    for ecosystem in [
        "package-ecosystem: cargo",
        "package-ecosystem: github-actions",
        "package-ecosystem: docker",
    ] {
        assert!(
            dependabot.contains(ecosystem),
            ".github/dependabot.yml missing `{ecosystem}`"
        );
    }

    let codeowners = read_repo_file(".github/CODEOWNERS");
    for owned in [
        "/.github/workflows/",
        "/.github/dependabot.yml",
        "/Dockerfile",
        "/Cargo.toml",
        "/Cargo.lock",
        "/docs/SECURITY_SCANNING.md",
    ] {
        assert!(
            codeowners.contains(owned),
            ".github/CODEOWNERS missing `{owned}`"
        );
    }

    let policy = read_repo_file("docs/SECURITY_SCANNING.md");
    for required in [
        "P3-SEC-003",
        "Primary Owner",
        "Backup Reviewer",
        "24 hours",
        "7 days",
        "30 days",
        "90 days",
        "Hard Expiration Date",
        ".trivyignore",
        ".cargo/audit.toml",
        "trivy-filesystem-sarif",
        "trivy-container-sarif",
        "trivy-release-image-sarif",
    ] {
        assert!(
            policy.contains(required),
            "docs/SECURITY_SCANNING.md missing `{required}`"
        );
    }

    let ci_cd = read_repo_file("docs/CI_CD.md");
    for check_name in [
        "SECURITY_SCANNING.md",
        "Rust dependency audit",
        "Repository and Dockerfile scan",
        "Build and scan backend image",
    ] {
        assert!(
            ci_cd.contains(check_name),
            "docs/CI_CD.md missing `{check_name}`"
        );
    }

    let deploy_sec = read_repo_file("docs/DEPLOYMENT_SECURITY.md");
    assert!(deploy_sec.contains("SECURITY_SCANNING.md"));
}
