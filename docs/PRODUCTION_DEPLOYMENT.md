# Suki — Production Deployment Guide

> [!IMPORTANT]
> This guide is specific to deploying **Suki** as described in the codebase at `/Users/rackerjoyjugalbot/suki`. All commands assume you have already cloned the repository onto your production build machine. Read every section before beginning — several steps are **irreversible** if performed out of order.

---

## Table of Contents

1. [Prerequisites](#1-prerequisites)
2. [Server Infrastructure](#2-server-infrastructure)
3. [MariaDB Setup](#3-mariadb-setup)
4. [Environment & Secrets Configuration](#4-environment--secrets-configuration)
5. [Building the API Binary](#5-building-the-api-binary)
6. [Running & Managing the Process](#6-running--managing-the-process)
7. [TLS Termination & Ingress (Nginx)](#7-tls-termination--ingress-nginx)
8. [First-Boot Bootstrap (Admin Account)](#8-first-boot-bootstrap-admin-account)
9. [Google Routes API Setup](#9-google-routes-api-setup)
10. [Vendor Photo Storage](#10-vendor-photo-storage)
11. [Mobile App Builds (Android / iOS)](#11-mobile-app-builds-android--ios)
12. [Scheduled Maintenance Jobs](#12-scheduled-maintenance-jobs)
13. [Backups & Restore Testing](#13-backups--restore-testing)
14. [Database Migration Procedure (Upgrades)](#14-database-migration-procedure-upgrades)
15. [Health Monitoring & Alerting](#15-health-monitoring--alerting)
16. [Pre-Launch Checklist](#16-pre-launch-checklist)

---

## 1. Prerequisites

### On the Build Machine

| Tool | Version | Installation |
|---|---|---|
| Rust toolchain | **1.99.1** (pinned by `rust-toolchain.toml`) | `curl https://sh.rustup.rs -sSf \| sh` |
| Cargo | Included with Rust | — |
| OpenSSL (dev libs) | Any recent | `apt install libssl-dev pkg-config` / `brew install openssl` |

The workspace `rust-toolchain.toml` pins the toolchain automatically on first `cargo` invocation:

```toml
[toolchain]
channel = "1.99.1"
profile = "minimal"
components = ["rustfmt", "clippy"]
```

### On the Production Server

| Requirement | Notes |
|---|---|
| Linux (systemd-based recommended) | Ubuntu 22.04 LTS or Debian 12 tested paths |
| MariaDB **11.8 LTS** | Must match — do not use MySQL or older MariaDB |
| Nginx (or any TLS-terminating reverse proxy) | Required for HTTPS and WebSocket proxying |
| Persistent writable directory for vendor photos | e.g. `/var/lib/suki/vendor-images` |
| A domain name with a valid TLS certificate | Let's Encrypt / Certbot recommended |

---

## 2. Server Infrastructure

### Single-Instance Constraint

> [!WARNING]
> The WebSocket event bus uses an **in-process `tokio::broadcast` channel**. Running multiple `suki-api` instances behind a load balancer will cause WebSocket clients connected to different instances to miss events. Deploy **exactly one** `suki-api` process for the pilot. Horizontal scaling requires adding a shared event broker (e.g. Redis Pub/Sub) first.

### Recommended Topology

```
Internet
   │  HTTPS :443 / WSS :443
   ▼
[ Nginx — TLS termination ]
   │  HTTP :8080 (Unix socket recommended)
   ▼
[ suki-api (single process) ]
   │  MySQL protocol (private network / loopback)
   ▼
[ MariaDB 11.8 LTS ]
```

---

## 3. MariaDB Setup

### 3.1 Install MariaDB 11.8 LTS

```bash
# Ubuntu/Debian — use the official MariaDB repository for 11.8
curl -LsS https://downloads.mariadb.com/MariaDB/mariadb_repo_setup \
  | sudo bash -s -- --mariadb-server-version="mariadb-11.8"
sudo apt update && sudo apt install mariadb-server
sudo systemctl enable --now mariadb
sudo mariadb-secure-installation
```

### 3.2 Create Databases and User

Connect as root:

```bash
sudo mariadb -u root
```

Run the following SQL — replace `CHANGE_ME` with a **strong, randomly generated** password:

```sql
-- Production database
CREATE DATABASE suki
  CHARACTER SET utf8mb4
  COLLATE utf8mb4_unicode_ci;

-- Dedicated DML-only application runtime user (loopback only — no DDL privileges)
CREATE USER 'suki'@'127.0.0.1' IDENTIFIED BY 'CHANGE_ME_RUNTIME';
GRANT SELECT, INSERT, UPDATE, DELETE ON suki.* TO 'suki'@'127.0.0.1';

-- Dedicated schema-migration user used only by `suki-migrate` (kept out of /etc/suki/.env)
CREATE USER 'suki_migrator'@'127.0.0.1' IDENTIFIED BY 'CHANGE_ME_MIGRATOR';
GRANT SELECT, INSERT, UPDATE, DELETE, CREATE, ALTER, DROP, INDEX, REFERENCES, TRIGGER,
      CREATE VIEW, SHOW VIEW, CREATE ROUTINE, ALTER ROUTINE
  ON suki.* TO 'suki_migrator'@'127.0.0.1';

-- Provision `suki_maintenance` after running `suki-migrate` (see Section 12.1) so `prune_expired_records` exists.

-- Separate test database (for integration tests only — not needed on a production-only server)
-- CREATE DATABASE suki_test CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;
-- GRANT ALL PRIVILEGES ON suki_test.* TO 'suki_migrator'@'127.0.0.1';

FLUSH PRIVILEGES;
EXIT;
```

> [!NOTE]
> `suki-api` does **not** run DDL migrations at startup; it performs only a read-only `SELECT` against `_sqlx_migrations` to verify the schema matches the binary. Run `suki-migrate` with `MIGRATION_DATABASE_URL` (the `suki_migrator` identity) before starting or upgrading `suki-api`. MariaDB triggers created by `suki_migrator` execute under the migration definer, so `suki` needs only `SELECT, INSERT, UPDATE, DELETE`.

### 3.3 Harden MariaDB

```bash
# Bind to loopback only — edit /etc/mysql/mariadb.conf.d/50-server.cnf
[mysqld]
bind-address = 127.0.0.1

sudo systemctl restart mariadb
```

---

## 4. Environment & Secrets Configuration

### 4.1 Generate the Integrity Key

> [!CAUTION]
> The sample key in `.env` (`dc9dc127...`) **must never be used in production**. Generate a fresh one:

```bash
openssl rand -hex 32
# Example output: a7f3c9d2e1b045...  (store this somewhere safe)
```

- Keep this key in a secrets manager (Vault, AWS Secrets Manager, environment injection) or a `chmod 600` file.
- **Back it up separately from MariaDB.** Losing the key makes all integrity chain verifications fail permanently.
- **All future API instances must use the same key.** Rotating requires a data migration.

### 4.2 Create the Production `.env` File

Place this file in the directory from which you run `suki-api` (e.g. `/etc/suki/`), with mode `600` and owned by the service user:



```bash
sudo mkdir -p /etc/suki
sudo chmod 700 /etc/suki
sudo tee /etc/suki/.env > /dev/null << 'EOF'
# Database
DATABASE_URL=mysql://suki:CHANGE_ME@127.0.0.1:3306/suki

# Required cryptographic signing key — NEVER use the sample value
SUKI_INTEGRITY_KEY=<your-openssl-rand-hex-32-output>
DATA_ENCRYPTION_KEY=<a-different-openssl-rand-hex-32-output>
SESSION_SIGNING_KEY=<another-different-openssl-rand-hex-32-output>

# Server binding
BIND_ADDR=127.0.0.1:8080
APP_ORIGIN=https://your-domain.example

# MUST be true for HTTPS production
COOKIE_SECURE=true

# Google Routes API (required for checkout delivery quotes)
GOOGLE_MAPS_API_KEY=<your-restricted-server-api-key>
GOOGLE_ROUTES_URL=https://routes.googleapis.com/directions/v2:computeRoutes

# Vendor photo storage — must be a writable, persistent path; include in backups
SUKI_MEDIA_DIR=/var/lib/suki/vendor-images

# Logging
RUST_LOG=suki_api=info,tower_http=info
EOF

sudo chmod 600 /etc/suki/.env
sudo chown suki:suki /etc/suki/.env   # assumes a 'suki' service user

# Separate migration-only credentials (root/deploy-operator owned, never read by suki-api)
sudo tee /etc/suki/migration.env > /dev/null << 'EOF'
MIGRATION_DATABASE_URL=mysql://suki_migrator:CHANGE_ME_MIGRATOR@127.0.0.1:3306/suki
EOF
sudo chmod 600 /etc/suki/migration.env
sudo chown root:root /etc/suki/migration.env
```


### 4.3 Create the Service User

```bash
sudo useradd --system --shell /usr/sbin/nologin --home-dir /var/lib/suki --create-home suki
sudo mkdir -p /var/lib/suki/vendor-images
sudo chown -R suki:suki /var/lib/suki
```

### 4.4 All Environment Variables Reference



| Variable | Required | Default | Production value |
|---|---|---|---|
| `DATABASE_URL` | ✅ | — | `mysql://suki:…@127.0.0.1:3306/suki` |
| `SUKI_INTEGRITY_KEY` | ✅ | — | 64-char hex from `openssl rand -hex 32` |
| `DATA_ENCRYPTION_KEY` | ✅ | — | Separate 64-char hex key for MariaDB protected fields |
| `SESSION_SIGNING_KEY` | ✅ | — | Separate 64-char hex key for access JWTs |
| `BIND_ADDR` | No | `127.0.0.1:8080` | `127.0.0.1:8080` (proxied by Nginx) |
| `ALLOW_NON_LOOPBACK_BIND` | No | `false` | Omit/`false` on single-host Nginx; `true` only for isolated Docker/Render containers behind external ingress |
| `APP_ORIGIN` | No | `http://localhost:8080` | `https://your-domain.example` (exact, no trailing slash) |
| `COOKIE_SECURE` | No | `true` | `true` |
| `GOOGLE_MAPS_API_KEY` | Required for checkout | `""` (checkout disabled) | Restricted server Routes API key |
| `GOOGLE_ROUTES_URL` | No | `https://routes.googleapis.com/…` | Leave default |
| `SUKI_MEDIA_DIR` | No | `target/suki-media` | `/var/lib/suki/vendor-images` |
| `RUST_LOG` | No | `suki_api=info` | `suki_api=info,tower_http=info` |
| `SUKI_ALLOW_LEGACY_QUOTES` | No | `false` (disabled) | Omit (keep disabled in production) |
| `BOOTSTRAP_ADMIN_EMAIL` | First run only | — | Set once; **remove after first successful start** |
| `BOOTSTRAP_ADMIN_PASSWORD` | First run only | — | Min 16 chars; **remove after first successful start** |


---

## 5. Building the API Binary

Build on the same OS / architecture as the production server (or use cross-compilation):

```bash
# From the workspace root
cargo build --release --locked -p suki-backend --bins
```

The binaries are at `target/release/suki-api` and `target/release/suki-migrate`. Copy them to the server:

```bash
scp target/release/suki-api target/release/suki-migrate user@your-server:/tmp/
ssh user@your-server "sudo install -m 755 /tmp/suki-api /usr/local/bin/suki-api && sudo install -m 755 /tmp/suki-migrate /usr/local/bin/suki-migrate && rm -f /tmp/suki-api /tmp/suki-migrate"
```

> [!TIP]
> For reproducible builds, use the same `rust-toolchain.toml`-pinned version. Run `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --locked` before promoting any binary to production.

---

## 6. Running & Managing the Process

### 6.1 systemd Service Unit

```bash
sudo tee /etc/systemd/system/suki-api.service > /dev/null << 'EOF'
[Unit]
Description=Suki API (suki-api)
After=network.target mariadb.service
Requires=mariadb.service

[Service]
Type=simple
User=suki
Group=suki
WorkingDirectory=/etc/suki
EnvironmentFile=/etc/suki/.env
ExecStart=/usr/local/bin/suki-api
Restart=on-failure
RestartSec=5s
# Graceful shutdown — suki-api listens for SIGINT (Ctrl-C) via tokio::signal::ctrl_c
KillSignal=SIGINT
TimeoutStopSec=30s

# Hardening
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ReadWritePaths=/var/lib/suki

[Install]
WantedBy=multi-user.target
EOF

# Run schema migrations explicitly before starting suki-api (using MIGRATION_DATABASE_URL)
sudo env -a /etc/suki/migration.env /usr/local/bin/suki-migrate || \
  sudo bash -c 'set -a; source /etc/suki/migration.env; /usr/local/bin/suki-migrate'

# Verify runtime DATABASE_URL holds only DML privileges (cannot create, alter, drop, or trigger)
sudo -u suki bash -c 'set -a; source /etc/suki/.env; /usr/local/bin/suki-migrate --verify-runtime'

sudo systemctl daemon-reload
sudo systemctl enable suki-api
sudo systemctl start suki-api
sudo systemctl status suki-api
```

For container deployments (`Dockerfile`), run `/app/suki-migrate` in a separate one-shot pre-deploy job/container with `MIGRATION_DATABASE_URL` before launching or cutting traffic to `/app/suki-api` containers, and never pass `MIGRATION_DATABASE_URL` to the long-running API container (`suki-api` fails startup in release builds if `MIGRATION_DATABASE_URL` is present).

### 6.2 Verify Startup

```bash
# Should return {"status":"ok"}
curl --fail http://127.0.0.1:8080/api/health

# Confirm suki-api is bound strictly to loopback (127.0.0.1:8080), not 0.0.0.0
ss -H -ltn "sport = :8080"
```

The binary verifies applied entries in `_sqlx_migrations` (read-only) before accepting connections; if migrations are pending or failed, startup aborts until `suki-migrate` completes cleanly.

### 6.3 View Logs

```bash
sudo journalctl -u suki-api -f
```

### 6.4 Container & PaaS Deployment (Docker / Render)

`suki-api` defaults to `127.0.0.1:8080` and refuses to bind non-loopback addresses (`0.0.0.0` or `[::]`) unless `ALLOW_NON_LOOPBACK_BIND=true` is explicitly configured. This prevents an omitted or misconfigured environment variable from bypassing Nginx TLS termination and rate limits on single-host servers.

When deploying the container image on a container bridge network or managed PaaS (such as Render) where an external proxy connects across the container network:

1. **Set the listener and opt-in explicitly:**
   - **Docker behind host-local Nginx:** keep host port publishing on loopback (`-p 127.0.0.1:8080:8080`) or attach only to an internal Docker network shared with Nginx, and set:
     ```env
     BIND_ADDR=0.0.0.0:8080
     ALLOW_NON_LOOPBACK_BIND=true
     TRUSTED_PROXY_IPS=<exact-nginx-container-or-bridge-ip>
     ```
   - **Render / managed PaaS web service:** Render routes HTTPS edge traffic to the container over its internal network on the service port (or `PORT`). Configure the environment explicitly:
     ```env
     BIND_ADDR=0.0.0.0:8080
     ALLOW_NON_LOOPBACK_BIND=true
     PORT=8080
     TRUSTED_PROXY_IPS=<exact-platform-ingress-proxy-ips>
     ```
     Ensure the service is reachable only through the platform's HTTPS ingress and never expose the raw `8080` container port directly to the public internet.
2. **Verify no ingress bypass after deploy:** run `crates/suki-backend/scripts/check-ingress-exposure.sh --https-url https://your-domain.example` (or GitHub Actions **Post-deployment smoke checks**) to confirm plain HTTP and direct `:8080` access cannot reach `/api/health`.

---

## 7. TLS Termination & Ingress (Nginx)

### 7.1 Install Certbot & Obtain Certificate

```bash
sudo apt install certbot python3-certbot-nginx
sudo certbot --nginx -d your-domain.example
```

### 7.2 Nginx Configuration

Nginx rate-limit zones must be declared in the `http` context, not inside a
`server` block. On standard Debian/Ubuntu packages, files in
`/etc/nginx/conf.d/*.conf` are included from the `http` context.

First, create the shared zones:

```nginx
# /etc/nginx/conf.d/suki-rate-limits.conf
# This file is included by nginx.conf inside the http {} context.
limit_req_zone $binary_remote_addr zone=auth:10m rate=5r/m;
limit_req_zone $binary_remote_addr zone=api:10m rate=60r/m;
```

Then configure the virtual host:

```nginx
# /etc/nginx/sites-available/suki

# Redirect HTTP → HTTPS
server {
    listen 80;
    server_name your-domain.example;
    return 301 https://$host$request_uri;
}

server {
    listen 443 ssl http2;
    server_name your-domain.example;

    ssl_certificate     /etc/letsencrypt/live/your-domain.example/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/your-domain.example/privkey.pem;
    ssl_protocols       TLSv1.2 TLSv1.3;
    ssl_ciphers         HIGH:!aNULL:!MD5;

    # Body size limit consistent with the API's upload policy.
    client_max_body_size 6m;  # 5 MiB photo + overhead

    # More-specific regex location takes precedence over the /api/ prefix.
    # Authentication endpoints receive the strict auth zone.
    location ~ ^/api/auth/(register|login)(/|$) {
        limit_req zone=auth burst=5 nodelay;
        proxy_pass         http://127.0.0.1:8080;
        proxy_http_version 1.1;
        proxy_set_header   Host $host;
        proxy_set_header   X-Real-IP $remote_addr;
        proxy_set_header   X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header   X-Forwarded-Proto $scheme;
    }

    # General API routes receive the API zone.
    location /api/ {
        limit_req zone=api burst=20 nodelay;
        proxy_pass         http://127.0.0.1:8080;
        proxy_http_version 1.1;
        proxy_set_header   Host $host;
        proxy_set_header   X-Real-IP $remote_addr;
        proxy_set_header   X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header   X-Forwarded-Proto $scheme;
        proxy_read_timeout 30s;
    }

    # WebSocket endpoints — /api/orders/:id/events and /api/orders/:id/chat/ws.
    # This dedicated regex location intentionally has no request-rate zone;
    # configure a separate connection/handshake policy if required.
    location ~ ^/api/orders/[^/]+/(events|chat/ws)$ {
        proxy_pass             http://127.0.0.1:8080;
        proxy_http_version     1.1;
        proxy_set_header       Upgrade    $http_upgrade;
        proxy_set_header       Connection "upgrade";
        proxy_set_header       Host       $host;
        proxy_set_header       Origin     $http_origin;
        proxy_set_header       X-Real-IP  $remote_addr;
        proxy_read_timeout     3600s;
        proxy_send_timeout     3600s;
    }

    # Vendor images
    location /images/ {
        proxy_pass         http://127.0.0.1:8080;
        proxy_http_version 1.1;
        proxy_cache_valid  200 1d;
        add_header         Cache-Control "public, max-age=86400";
    }
}
```

Enable the site and validate the exact loaded configuration before reload:

```bash
sudo ln -sfn /etc/nginx/sites-available/suki /etc/nginx/sites-enabled/suki
sudo nginx -t
sudo systemctl reload nginx
```

Verify that `/etc/nginx/nginx.conf` includes `/etc/nginx/conf.d/*.conf`
inside its `http {…}` block. If your distribution uses a different include
layout, place the zone file at an equivalent path included from `http`.
Keep the auth regex above the general prefix in this virtual host; the
WebSocket regex is intentionally separate and must be covered by a suitable
connection policy at the ingress when exposed publicly.

### Landing origin configuration

Set `WEB_APP_URL` on both the landing and backend services to the public HTTPS origin (for example, `https://suki.example`). Set backend `APP_ORIGIN` to that exact same origin; the API validates browser mutations against it. The value must be an origin only: no path, query, fragment, or credentials. Release landing builds fail at startup when `WEB_APP_URL` is missing or not HTTPS; only local debug builds may default to `http://localhost:3000`.

### Landing-to-API client IP forwarding

The landing service forwards API requests server-to-server. Configure both trust boundaries explicitly:

- Set `LANDING_TRUSTED_PROXY_IPS` explicitly in the production landing environment to the exact IP addresses of its immediate ingress proxies. Set it to an empty value when browsers connect directly to the landing listener; do not omit the variable.
- The browser-facing proxy in front of the landing service must overwrite `X-Real-IP` with the connected visitor address. Do not append or pass through a browser-supplied value.
- The landing service reads `X-Real-IP` only when the accepted socket peer is in `LANDING_TRUSTED_PROXY_IPS`. Missing, malformed, or duplicate values fail closed, then the verified address is attached to every server-side API request.
- Set backend `TRUSTED_PROXY_IPS` explicitly in the production API environment to the exact addresses of the immediate peers that connect to the API. Set it to an empty value only when clients connect directly to the API; do not omit the variable. If the landing service connects directly, allowlist its egress IP. If an API ingress proxy sits between landing and backend, allowlist that proxy instead.
- An API ingress proxy must preserve the verified `X-Real-IP` only on connections from the allowlisted landing service. For direct browser/mobile traffic, it must overwrite `X-Real-IP` with that request's socket peer address. Never blindly trust a forwarded header from an untrusted client.
- Keep the backend listener private so untrusted clients cannot connect while claiming a trusted proxy address.

Both settings accept comma-separated IP addresses, not wildcard networks. Never add a public client address or an entire private subnet as a shortcut.

For an Nginx ingress in front of the landing service, the relevant location must overwrite the header:

```nginx
proxy_set_header X-Real-IP $remote_addr;
```

```bash
sudo ln -s /etc/nginx/sites-available/suki /etc/nginx/sites-enabled/suki
sudo nginx -t
sudo systemctl reload nginx
```

> [!IMPORTANT]
> The API validates both the `X-Suki-Request` header and the `Origin` header against `APP_ORIGIN` for every mutating request. Nginx must pass the `Origin` header through unchanged — do **not** strip it.

---

## 8. First-Boot Bootstrap (Admin Account)

Before the first real startup, temporarily add bootstrap credentials to `/etc/suki/.env`:

```bash
# Add to /etc/suki/.env — TEMPORARY; remove immediately after first successful start
BOOTSTRAP_ADMIN_EMAIL=operator@your-domain.example
BOOTSTRAP_ADMIN_PASSWORD=YourStrongAdminPassword16+chars
```

```bash
sudo systemctl restart suki-api
# Wait for startup
curl --fail http://127.0.0.1:8080/api/health

# IMMEDIATELY remove bootstrap lines from .env
sudo sed -i '/BOOTSTRAP_ADMIN/d' /etc/suki/.env
sudo systemctl restart suki-api
```

> [!CAUTION]
> Bootstrap runs only when **no admin account exists**. If you forget to remove these lines they are harmless after the first admin is created, but keeping credentials in a file is a security risk. Remove them immediately.

Log in as the admin at `https://your-domain.example` to:
- Activate vendor accounts that have registered and are awaiting approval.
- Configure the GCash QR URL (via `PUT /api/settings`).
- Set the service area bounding box (`south`, `north`, `west`, `east`, `max_distance_meters`).
- Review the pickup origin coordinates (`pickup_lat`, `pickup_lng`).

---

## 9. Google Routes API Setup

### 9.1 Create a Restricted Server Key

1. Go to [Google Cloud Console → APIs & Services → Credentials](https://console.cloud.google.com/apis/credentials).
2. Create an **API key**, restrict it to:
   - **Application restrictions**: IP addresses → add your server's public IP.
   - **API restrictions**: Restrict to **Routes API** only.
3. Enable the **Routes API** in your Google Cloud project.
4. Set in `/etc/suki/.env`:
   ```
   GOOGLE_MAPS_API_KEY=AIza...your-key...
   ```

### 9.2 Review the Service Area

The default routing origin is **Bankerohan Market, Davao City** (`7.0644°N, 125.6027°E`). The default bounding box covers Davao (`south=6.9, north=7.3, west=125.3, east=125.75`) with a 30 km maximum distance.

Adjust these defaults via the admin settings endpoint before accepting real orders:

```bash
# Get current settings
curl -s https://your-domain.example/api/settings | python3 -m json.tool

# Update via admin session (use the actual admin session cookie)
curl -X PUT https://your-domain.example/api/settings \
  -H "Content-Type: application/json" \
  -H "X-Suki-Request: 1" \
  -H "Cookie: suki_session=<your-admin-session>" \
  -d '{
    "base_fee_centavos": 6000,
    "per_km_centavos": 350,
    "minimum_centavos": 45000,
    "pickup_lat": 7.0644,
    "pickup_lng": 125.6027,
    "south": 6.9,
    "north": 7.3,
    "west": 125.3,
    "east": 125.75,
    "max_distance_meters": 30000,
    "gcash_qr_url": "/images/gcash-qr.png",
    "chat_retention_days": 30
  }'
```

> [!NOTE]
> - `gcash_qr_url` must be a local `/images/` path pointing to an image you have uploaded to `SUKI_MEDIA_DIR` (if configured).
> - **Active vs. legacy settings:** `minimum_centavos` (default `45000` = `₱450.00`, goods-only excluding delivery), `south`/`north`/`west`/`east`, `max_distance_meters` (default `30000` m), and `chat_retention_days` apply to all new orders. By contrast, `base_fee_centavos` (`6000` = `₱60.00`), `per_km_centavos` (`350` = `₱3.50`/km), `pickup_lat`, `pickup_lng`, and `gcash_qr_url` are **legacy-only** fields used only for weightless legacy quotes (`POST /api/delivery/quote` when `SUKI_ALLOW_LEGACY_QUOTES=true`), whereas weighted GCash orders require each vendor stall's own `gcash_number`.
> - Current weighted quotes (`POST /api/quotes/delivery`) always originate at Bankerohan Market (`7.0644, 125.6027`) with compiled constants (`max(₱85.00 floor, ₱7.00/km + ₱5.00/kg)` and no separate service fee). See [DELIVERY_AND_PRICING.md](./DELIVERY_AND_PRICING.md) for rounding, weight bounds, and tested worked examples.

---

## 10. Vendor Photo Storage

```bash
# The directory must exist and be owned by the suki service user
sudo mkdir -p /var/lib/suki/vendor-images
sudo chown -R suki:suki /var/lib/suki/vendor-images
sudo chmod 750 /var/lib/suki/vendor-images
```

The API re-encodes uploaded JPEG/PNG files via the `image` crate before storing. Replaced files are retained (historical URLs remain readable); unreferenced files must be cleaned up offline by an operator.

> [!IMPORTANT]
> **Back up `/var/lib/suki/vendor-images/` alongside MariaDB.** A database restore without the matching media directory leaves broken image URLs for all products.

---

## 11. Mobile App Builds (Android / iOS)

Build on a macOS machine for iOS or any machine with the Android SDK for Android.

### 11.1 Install Build Tools

```bash
cargo install dioxus-cli --version 0.7.10 --locked
rustup target add aarch64-linux-android   # Android 64-bit ARM
rustup target add aarch64-apple-ios       # iOS 64-bit (device)
rustup target add aarch64-apple-ios-sim   # iOS 64-bit (simulator)
```

**Android additional requirements:**
- JDK 17
- Android SDK platform 35, build-tools 35.0.0, NDK **27.2.12479018**
- `ANDROID_HOME` and `NDK_HOME` set in your shell

### 11.2 Build Android APK

```bash
export SUKI_API_URL=https://your-domain.example
# Optional: override WebSocket Origin if APP_ORIGIN differs
# export SUKI_APP_ORIGIN=https://your-domain.example

cd crates/suki-mobile
dx build --platform android \
         --target aarch64-linux-android \
         --features mobile \
         --release \
         --locked
```

> [!NOTE]
> The `build.rs` emits `-Wl,-z,max-page-size=16384` and `-Wl,-z,common-page-size=16384` for NDK r27 compatibility with Android devices that use 16 KB memory pages (Android 15+ requirement). Do not remove `build.rs`.

`SUKI_API_URL` is **baked at compile time** via `option_env!`. Every production binary must be built with the correct production URL.

### 11.3 Build iOS App

```bash
export SUKI_API_URL=https://your-domain.example
cd crates/suki-mobile

# Device build (requires Xcode signing)
dx build --platform ios \
         --target aarch64-apple-ios \
         --features mobile \
         --release \
         --locked

# Simulator build
dx build --platform ios \
         --target aarch64-apple-ios-sim \
         --features mobile \
         --locked
```

iOS uses **foreground Core Location** (`CLLocationManager`). Location sharing stops when the app leaves the foreground.

### 11.4 App Configuration (`Dioxus.toml`)

```toml
[application]
name = "Suki Davao"
default_platform = "android"
android_min_sdk_version = 28       # Android 9+

[android]
min_sdk = 28
target_sdk = 35
compile_sdk = 35

[android.application]
uses_cleartext_traffic = false     # enforces HTTPS

[permissions]
location = { precision = "fine", description = "Share your location with the customer during an active delivery." }
```

---

## 12. Scheduled Maintenance Jobs

### 12.1 Daily Prune Job

```bash
# /etc/suki/prune.sql is a copy of crates/suki-backend/scripts/prune.sql
sudo cp /path/to/suki/crates/suki-backend/scripts/prune.sql /etc/suki/prune.sql
```

Create a dedicated maintenance DB account (after `suki-migrate` creates `prune_expired_records`), store its defaults file, and schedule the daily cron entry:

```bash
sudo mariadb -u root -e "
CREATE USER IF NOT EXISTS 'suki_maintenance'@'127.0.0.1' IDENTIFIED BY 'CHANGE_ME_MAINTENANCE';
GRANT EXECUTE ON PROCEDURE suki.prune_expired_records TO 'suki_maintenance'@'127.0.0.1';
FLUSH PRIVILEGES;
"

sudo install -d -o suki -g suki -m 700 /etc/suki
sudo tee /etc/suki/.mariadb-maintenance.cnf > /dev/null << 'EOF'
[client]
user=suki_maintenance
password=CHANGE_ME_MAINTENANCE
host=127.0.0.1
EOF
sudo chown suki:suki /etc/suki/.mariadb-maintenance.cnf
sudo chmod 600 /etc/suki/.mariadb-maintenance.cnf

sudo tee /etc/cron.d/suki-prune > /dev/null << 'EOF'
# Daily prune at 02:00 — run AFTER nightly backup
0 2 * * * suki mariadb --defaults-file=/etc/suki/.mariadb-maintenance.cnf suki < /etc/suki/prune.sql
EOF
```

The prune script removes:
- Expired sessions
- Old login attempt counters (>24 h after reset)
- Expired delivery quotes (>24 h after expiry)
- Chat messages beyond `chat_retention_days` for completed/canceled orders

> [!CAUTION]
> The prune script **does not** delete financial records, orders, audit logs, or user accounts. Agree on legal retention periods and account erasure procedures (Philippine DPA / GDPR) with your legal team before going live. Do not delete financial evidence ad hoc.

### 12.2 Dedicated Backup Database Account

Do not use the application database credentials or MariaDB root for backups. Create a dedicated account restricted to the Suki database and the local database host. Grant only the read/metadata privileges required by the exact MariaDB dump options in use; validate the grant set against MariaDB 11.8 in a disposable database before production.

Store its client defaults file outside the repository:

```bash
sudo install -d -o suki -g suki -m 700 /etc/suki
sudo tee /etc/suki/.mariadb-backup.cnf > /dev/null << 'EOF'
[client]
user=suki-backup
password=REPLACE_WITH_A_UNIQUE_BACKUP_ACCOUNT_PASSWORD
host=127.0.0.1
EOF
```

```bash
sudo chown suki:suki /etc/suki/.mariadb-backup.cnf
sudo chmod 600 /etc/suki/.mariadb-backup.cnf
```

Use a separate, narrowly scoped restore account for the disposable `*_restore` database. Never grant the backup account write access to the production database.

**Runtime database privilege separation:** `suki-api` connects via `DATABASE_URL` with DML-only privileges (`SELECT, INSERT, UPDATE, DELETE`) and verifies `_sqlx_migrations` read-only at startup. Schema migrations run separately via `suki-migrate` using `MIGRATION_DATABASE_URL` (`suki_migrator`), which is kept out of the long-running API environment. Validate runtime grants with `suki-migrate --verify-runtime` (and keep backup/restore credentials separate as configured above).

---

## 13. Encrypted Backups & Restore Testing

### 13.1 Create and protect an age key

Install the `age` package on the backup host. Generate the key pair on a trusted administrator workstation, not on the production server:

```bash
age-keygen -o suki-backup.agekey
age-keygen -y suki-backup.agekey
```

The first command creates the private identity; the second prints its public recipient (the value beginning with `age1`). Store the private identity offline or in an approved secrets manager with tightly restricted recovery access. **Never copy the private identity to the production backup host or commit it to Git.** Configure only the public recipient on the backup host as `AGE_RECIPIENT`.

The encrypted backup scripts are:
- `crates/suki-backend/scripts/backup.sh` — dumps MariaDB, compresses the stream, encrypts it with age, validates the encrypted-file header, and atomically publishes the output.
- `crates/suki-backend/scripts/restore-test.sh` — decrypts to a mode-0600 temporary file, validates gzip integrity, and restores only into a separately created empty database ending in `_restore`.

Install the backup script:

```bash
sudo install -o root -g root -m 0755 \
  /path/to/suki/crates/suki-backend/scripts/backup.sh \
  /usr/local/bin/suki-backup-db
```

### 13.2 Nightly encrypted database backup

```bash
sudo install -d -o suki -g suki -m 700 /var/backups/suki
```

Set the public recipient in the service scheduler's protected environment/configuration (it is not a secret, but must be trusted). Schedule the following command as the `suki` service account, substituting the real public recipient:

```bash
MYSQL_CNF=/etc/suki/.mariadb-backup.cnf \
DATABASE_NAME=suki \
AGE_RECIPIENT=age1REPLACE_WITH_YOUR_PUBLIC_RECIPIENT \
/usr/local/bin/suki-backup-db \
  "/var/backups/suki/suki_$(date +%Y%m%d_%H%M%S).sql.gz.age"
```

For example, a cron entry can run it nightly at 01:00. Do not redirect database output or enable shell tracing (`set -x`) around credential-bearing commands. Monitor the exit status and alert on missed or failed backups. The script uses `umask 077`, a temporary file in the destination directory, `pipefail`, and an atomic rename; it will not publish a partial backup.

Back up the vendor media directory separately and encrypt that archive with the same public recipient before it leaves the host. Do not leave plaintext tarballs in the backup directory. Keep database and media backup timestamps paired so the restored database references the matching media set.

Retain encrypted backups according to an approved retention policy, and copy them off-host (for example, to a separately secured object-storage account). A backup stored only on the production server does not protect against server loss or compromise. Ensure the off-host copy preserves the encrypted bytes and verify that the upload completed before pruning local copies.

### 13.3 Restore testing

Monthly, restore a selected encrypted backup into a temporary, empty database ending in `_restore`. Perform the restore from a trusted recovery host that has access to the private age identity; do not put the private identity on the production backup server.

Create an empty target database first, using an appropriately restricted restore operator:

```bash
mariadb -u restore_operator -p -e \
  "CREATE DATABASE suki_restore CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;"
```

Run the repository restore script:

```bash
MYSQL_CNF=/secure/path/restore.cnf \
RESTORE_DATABASE=suki_restore \
AGE_IDENTITY=/secure/path/suki-backup.agekey \
  /path/to/suki/crates/suki-backend/scripts/restore-test.sh \
  /secure/backups/suki_YYYYMMDD_HHMMSS.sql.gz.age
```

The script refuses a non-`_restore` database, refuses a non-empty target, decrypts into a private temporary file, and runs `gzip -t` before sending SQL to MariaDB. Keep the private identity and restore credentials off the production host.

After restore, compare table counts and key financial totals against the source database using an approved read-only process. Verify that the application can read the restored data in an isolated environment. Drop the temporary database only after recording the test result:

```bash
mariadb -u restore_operator -p -e "DROP DATABASE suki_restore;"
```

A successful encrypted-file creation is not proof of recoverability. Record the backup timestamp, off-host copy result, restore-test result, and the operator who performed the test. Also back up `DATA_ENCRYPTION_KEY`, `SUKI_INTEGRITY_KEY`, and other required application secrets separately using an approved secrets-recovery process; losing these keys can make protected database data unusable. Never store application keys beside the encrypted database backups.

## 14. Database Migration Procedure (Upgrades)

> [!WARNING]
> Migrations 0004 and 0005 install database triggers. Partial application of triggers can leave the database in an inconsistent state. Follow this procedure precisely.

### Safe Upgrade Steps

```
1. Take a validated database backup (run restore test on a copy).
2. Stop ALL suki-api instances.
3. Keep all writers stopped until migrations and the upgraded API health check pass.
4. Install the new suki-api and suki-migrate binaries (or pull the new release container image).
5. Run migrations with the migration-only identity (never grant DDL to the runtime user):
     set -a && source /etc/suki/migration.env && /usr/local/bin/suki-migrate
     # Or in Docker: docker run --rm --env-file /etc/suki/migration.env <image> /app/suki-migrate
6. Confirm runtime privileges remain DML-only: suki-migrate --verify-runtime
7. sudo systemctl start suki-api
8. Watch logs: sudo journalctl -u suki-api -f
9. curl --fail http://127.0.0.1:8080/api/health
10. Resume traffic only after health check passes.
```

### If Migration Fails

`suki-api` will refuse startup whenever `_sqlx_migrations` reports a failed (`success = 0`) or missing migration, ensuring unmigrated binaries cannot serve traffic and the runtime account never requires DDL privileges to recover. Do **not** retry migrations repeatedly, truncate tables, mark failed migrations successful, or temporarily grant DDL privileges to the runtime `DATABASE_URL` account. Instead, inspect using the migration/admin path:

```sql
-- Check which migrations have applied
SELECT version, success, description FROM _sqlx_migrations ORDER BY version;

-- Check which schema objects exist
SHOW TABLES LIKE 'order_integrity';
SHOW TABLES LIKE 'order_snapshots';
SHOW COLUMNS FROM payments LIKE 'reference_hash';
SHOW COLUMNS FROM chat_messages LIKE 'signature';
SHOW TRIGGERS;
```

Then restore your pre-upgrade backup into a fresh database, verify the restored data, run `suki-migrate` against that database with `MIGRATION_DATABASE_URL`, and switch `DATABASE_URL` / start the matching `suki-api` release (or roll back to the previous `suki-api` binary against the restored pre-upgrade database) before resuming traffic.

---

## 15. Health Monitoring & Alerting

### 15.1 Health & Ingress Exposure Checks

```bash
# Returns {"status":"ok"} when the API and DB connection are healthy
curl --fail https://your-domain.example/api/health

# Confirm HTTPS works while plain HTTP and direct :8080 do not expose the API
./crates/suki-backend/scripts/check-ingress-exposure.sh --https-url https://your-domain.example
```

On the single-host server, also run `./crates/suki-backend/scripts/check-ingress-exposure.sh --local` to confirm `:8080` is bound strictly to loopback. Set up an external uptime monitor (UptimeRobot, Pingdom, Grafana Cloud) to poll `/api/health` every minute and alert on failure.

### 15.2 systemd Process Monitoring

```bash
# Alert if the service is not active
systemctl is-active suki-api || send_alert "suki-api is down"
```

### 15.3 Key Log Signals

| Log pattern | Meaning |
|---|---|
| `Suki API ready address=…` | Successful startup |
| `database operation failed error=…` | DB connectivity issue |
| `error=…` in route handler | Application-level error (review for data issues) |
| `tower_http` 5xx entries | Unhandled errors reaching the router |

### 15.4 Admin Operational Checks

After deployment and regularly during operations:
- Review failed payment verifications via `GET /api/admin/payments/pending`.
- Check the audit log for unexpected actions via `GET /api/admin/audit`.
- Run the order integrity inspector on suspicious orders via `GET /api/admin/orders/:id/integrity`.
- Monitor `GET /api/admin/reports` for negative margins (refunds exceeding delivery fees).

---

## 16. Pre-Launch Checklist

Work through every item before accepting real orders or customer data.

### Infrastructure
- [ ] MariaDB 11.8 LTS running and bound to loopback only
- [ ] Runtime DB user (`DATABASE_URL`) has only `SELECT, INSERT, UPDATE, DELETE` on `suki.*` (verified with `suki-migrate --verify-runtime`), and `MIGRATION_DATABASE_URL` is absent from `/etc/suki/.env` and the runtime container
- [ ] `suki-migrate` completed cleanly using `MIGRATION_DATABASE_URL` before starting `suki-api`
- [ ] `suki-api` and `suki-migrate` binaries built with `--release --locked` from the correct Rust 1.99.1 toolchain
- [ ] `SUKI_INTEGRITY_KEY` is a **fresh** 64-char hex value — not the sample from `.env`
- [ ] `/etc/suki/.env` has mode `600` and is owned by the service user
- [ ] `COOKIE_SECURE=true` confirmed in `.env`
- [ ] `APP_ORIGIN` matches the exact HTTPS origin (no trailing slash)
- [ ] Bootstrap admin credentials **removed** from `.env` after first start

### TLS & Ingress
- [ ] `BIND_ADDR` is `127.0.0.1:8080` (or `0.0.0.0:8080` with `ALLOW_NON_LOOPBACK_BIND=true` only inside an isolated container/PaaS network)
- [ ] `crates/suki-backend/scripts/check-ingress-exposure.sh` (or **Post-deployment smoke checks**) confirms direct `:8080` and plain HTTP cannot bypass TLS ingress and rate limits
- [ ] Valid TLS certificate installed and auto-renewing (Certbot timer enabled)
- [ ] Nginx passes `Origin` header through unchanged
- [ ] WebSocket proxy (`Upgrade`/`Connection` headers) tested end-to-end
- [ ] Rate limiting configured for `/api/auth/register` and `/api/auth/login`
- [ ] HTTP redirects to HTTPS (no mixed-content)

### External Services
- [ ] Google Routes API key is **IP-restricted** and **API-restricted** to Routes API only
- [ ] Delivery quote tested end-to-end (verify `distance_meters` is non-zero)
- [ ] Service area bounding box reviewed against actual coverage
- [ ] GCash QR image uploaded and `gcash_qr_url` set in settings

### Storage & Backups
- [ ] `SUKI_MEDIA_DIR` is a persistent writable path (`/var/lib/suki/vendor-images`)
- [ ] Nightly backup script tested and scheduled (DB + media)
- [ ] Off-host backup copy configured and tested
- [ ] Restore test completed on a copy of the backup
- [ ] `SUKI_INTEGRITY_KEY` backed up **separately** from MariaDB

### Mobile Apps
- [ ] Android APK built with `SUKI_API_URL=https://your-domain.example` (no trailing slash)
- [ ] `uses_cleartext_traffic = false` confirmed in `Dioxus.toml`
- [ ] Location permission tested on a real device
- [ ] WebSocket connection tested on-device (not simulator)
- [ ] iOS app tested in foreground (location stops in background by design)

### Operations
- [ ] Admin account created and bootstrap credentials removed
- [ ] At least one vendor account activated
- [ ] Prune cron scheduled (after backup, not before)
- [ ] `GET /api/health` monitoring configured with alerting
- [ ] Operational procedures documented for: payment disputes, refunds, substitutions, cancellations, vendor settlement
- [ ] Real Google Routes and GCash transactions verified end-to-end before accepting customer payments
- [ ] Legal review complete: Philippine DPA compliance, data retention, refund policy

---

> [!NOTE]
> GCash payments in Suki are **manually verified by an administrator or assigned rider**. The API records references and amounts, but it does not connect to the GCash API. Ensure your operations team has clear procedures for verifying GCash transfer references and handling disputes before launch.
