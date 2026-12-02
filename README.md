# Suki

Suki is a Davao City market shopping app. Its Dioxus UI builds for Android and iOS, and the Axum API stores marketplace data in MariaDB 11.8 LTS. The workspace uses Rust 2024 and the Rust 1.99.1 pin in `rust-toolchain.toml`.

| Crate | Responsibility |
| --- | --- |
| [suki-mobile](crates/suki-mobile) | Dioxus screens, accounts, shopping, GCash references, chat and tracking |
| [suki-backend](crates/suki-backend) | Axum API, SQLx migrations, authorization and order transactions; the binary is named `suki-api` |
| [suki-shared](crates/suki-shared) | API models, events and exact centavo calculations |

See [Setup](docs/SETUP.md) for development and native builds, [API and operations](crates/suki-backend/README.md) for endpoints and backup procedures, and [Security Requirements](docs/SECURITY_REQUIREMENTS.md) for Suki's confidentiality, integrity, and availability acceptance criteria.

```sh
cargo fmt --all -- --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

For contribution requirements and database-backed integration testing, see [CONTRIBUTING.md](CONTRIBUTING.md).

Suki has separate customer, vendor, rider, and admin dashboards. Vendors build the catalog by uploading product photos and setting prices, weights, and availability. Customers choose direct GCash or cash on delivery. Orders from a single stall have private chat between the customer, vendor, and assigned rider. Checkout requires a Google Routes key.

Android and iOS remember the account in platform secure storage, and web sessions use HttpOnly cookies. Favorites and baskets remain in memory.
