# Suki Davao

Suki is a Davao City market shopping app. Its Dioxus UI builds for Android and iOS, and the Axum API stores marketplace data in MariaDB 11.8 LTS. The workspace uses Rust 2024 and the Rust 1.99.1 pin in `rust-toolchain.toml`.

| Crate | Responsibility |
| --- | --- |
| [suki-mobile](crates/suki-mobile) | Dioxus screens, accounts, shopping, GCash references, chat and tracking |
| [suki-backend](crates/suki-backend) | Axum API, SQLx migrations, authorization and order transactions; the binary is named `suki-api` |
| [suki-shared](crates/suki-shared) | API models, events and exact centavo calculations |
| [suki-landing](landing) | Pure Rust web landing page & storefront (Axum 0.8) |

See [Setup](docs/SETUP.md) for development and native builds, [Delivery and Pricing](docs/DELIVERY_AND_PRICING.md) for the canonical fee formula, goods minimum, and worked examples, [API and operations](crates/suki-backend/README.md) for endpoints and backup procedures, and [Security Requirements](docs/SECURITY_REQUIREMENTS.md) for Suki's confidentiality, integrity, and availability acceptance criteria.

## Release security and image provenance

Tag releases (`v*`) run the required Rust validation and the complete security workflow against the tagged commit. Image publication is permitted only when both reusable workflows finish successfully; failed or skipped validation/security jobs block publication. The publishing job alone receives `packages: write`, while source validation and scanning use read-only repository access (the filesystem scan additionally receives `security-events: write` to upload SARIF). Checkout, Trivy, and CodeQL actions are pinned to immutable commit SHAs; Docker publishing actions currently use their versioned release tags and should be reviewed through dependency updates. Buildx publishes an SBOM and maximum-detail build provenance (`provenance: mode=max`) with each image. Deployment systems should retain and verify the provenance and SBOM for the exact image digest before promotion; a tag name alone is not proof of image origin.

```sh
cargo run -p suki-landing
cargo fmt --all -- --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

For contribution requirements and database-backed integration testing, see [CONTRIBUTING.md](CONTRIBUTING.md).

Suki has separate customer, vendor, rider, and admin dashboards. Vendors build the catalog by uploading product photos and setting prices, weights, and availability. Customers choose direct GCash or cash on delivery. Orders from a single stall have private chat between the customer, vendor, and assigned rider. Checkout requires a Google Routes key.

Android and iOS remember the account in platform secure storage, and web sessions use HttpOnly cookies. Favorites and baskets remain in memory.
