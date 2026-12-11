# Suki Davao — Database Schema Organization

All tables reside in a single MariaDB 11.8 LTS database (per SQLx migration history guarantees in [ARCHITECTURE.md](ARCHITECTURE.md)). Starting in migration `0014_domain_views_and_schema_catalog.sql`, every table carries a `[domain]` table comment in `information_schema.TABLES` and each domain exposes read-only `v_<domain>_*` views for easier inspection and reporting.

```mermaid
erDiagram
    users ||--o| vendor_profiles : "role=vendor"
    users ||--o{ customer_addresses : "owns"
    users ||--o{ orders : "places (customer_id)"
    users ||--o{ orders : "delivers (courier_id)"
    vendor_profiles ||--o{ products : "lists"
    products ||--o{ product_photos : "gallery (max 5, one cover)"
    media_objects ||--o| product_photos : "stores"
    categories ||--o{ products : "categorizes"
    vendor_profiles ||--o{ orders : "fulfills (vendor_id)"
    orders ||--|{ order_items : "contains"
    orders ||--o| order_snapshots : "locks"
    orders ||--o| vendor_settlements : "settles"
    orders ||--o{ payments : "records"
    orders ||--o{ refunds : "issues"
    orders ||--o{ chat_messages : "threads"
    orders ||--o| delivery_locations : "tracks"
```

## Domain Map

| Domain | Tables | Domain Views (`0014`) | Source Migrations |
| --- | --- | --- | --- |
| `[auth]` | `users`, `sessions`, `user_sessions`, `spent_refresh_tokens`, `login_attempts`, `ingress_attempts`, `password_resets`, `onboarding_decisions` | `v_auth_accounts` | `0001`, `0008`, `0009`, `0011`, `0012` |
| `[vendor]` | `vendor_profiles`, `categories`, `products`, `vendor_settlements`, `vendor_reviews` | `v_vendor_stalls`, `v_vendor_catalog`, `v_vendor_incoming_items`, `v_vendor_settlements`, `v_customer_catalog` | `0001`, `0003`, `0007`, `0013`, `0015` |
| `[customer]` | `customer_addresses`, `customer_product_requests` | — | `0002`, `0010` |
| `[orders]` | `orders`, `order_items`, `order_snapshots`, `order_integrity`, `order_status_history`, `adjustments`, `substitutions`, `chat_messages` | `v_order_overview` | `0001`, `0002`, `0003`, `0004`, `0005`, `0013` |
| `[payments]` | `payments`, `refunds` | `v_payment_pending_verification` | `0001`, `0013` |
| `[delivery]` | `delivery_quotes`, `delivery_locations`, `rider_reviews`, `expenses` | `v_delivery_active_routes` | `0001`, `0003`, `0007`, `0013` |
| `[media]` | `media_objects`, `product_photos`, `customer_product_request_media`, `order_evidence` | `v_media_product_photos` | `0006`, `0010`, `0015` |
| `[ops]` | `settings`, `audit_logs`, `data_encryption_check` | `v_ops_audit_recent` | `0001`, `0008`, `0013` |

## Inspecting Domains in MariaDB

List all tables grouped by domain:
```sql
SELECT TABLE_NAME, TABLE_COMMENT
FROM information_schema.TABLES
WHERE TABLE_SCHEMA = DATABASE() AND TABLE_TYPE = 'BASE TABLE'
ORDER BY TABLE_COMMENT, TABLE_NAME;
```

List all domain views:
```sql
SHOW FULL TABLES WHERE Table_type = 'VIEW';
```

## Product photo gallery (`0015`)

`product_photos` holds up to 5 photos per product (`position` 0–4, one visible cover enforced by the unique `cover_key`). `products.photo_count` and `products.photos_updated_at` are denormalized so the customer catalog can show a "+N photos" chip and a freshness badge without joining. `v_customer_catalog` lists only fields customers may see; `object_key`, owner ids and hidden photos are never exposed.
