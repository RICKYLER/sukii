# Suki Mobile

See [Setup](../../docs/SETUP.md#native-mobile-builds) for the Android and iOS commands and how to set the API origin. Run builds with Dioxus CLI 0.7.10. Android requires API 28 or newer. The build script preserves 16 KB page alignment on Android.

The optional browser preview reuses the Rust Dioxus screens for development. Use native device testing for platform behavior.

## Network Resilience, Live Connection Requirements, and Caching

Suki does **not** support offline order placement or offline payment mutation queues. The backend owns order authorization, pricing, delivery quotes, payment verification, and state transitions.

### Networking & Retry Rules (`src/api.rs`, `src/resilience.rs`)

- **Timeouts**: Native requests enforce a 5 s connect timeout, 15 s standard request timeout, 45 s multipart upload timeout, and 10 s WebSocket connect timeout. Browser (`wasm32`) requests enforce the same 15 s / 45 s request deadlines and abort on drop.
- **Cancellation**: Dropping an in-flight native request future aborts its underlying Tokio task and closes the socket immediately.
- **Safe vs. state-changing requests**:
  - Only `GET` and `HEAD` requests perform bounded automatic retries (up to 2 retries with 300 ms / 900 ms backoff) on transient connection, timeout, or `5xx` server errors. `4xx` responses (including `409` and `429`) are never auto-retried (`401` triggers at most one serialized refresh + replay).
  - `POST`, `PUT`, `PATCH`, `DELETE`, and multipart uploads are **never** automatically retried by the HTTP client.
  - Checkout (`POST /api/orders/checkout`) preserves the pending `Checkout` payload and `idempotency_key` across transient failures (`401`, `429`, `5xx`, timeout, offline) so the user can manually tap **Confirm last submission** without creating duplicate orders.
  - GCash payment evidence (`POST /api/orders/{id}/payments`) preserves the entered reference on failure and reconciles via `GET /api/orders/{id}` on `409` or ambiguous network timeouts.

### Screen Connectivity Requirements

| Screen / Workflow | Live Connection Required? | Behavior When Offline / Degraded |
|---|---|---|
| **Startup session restore** | Yes (to validate refresh token) | Keeps hardware-backed refresh credential intact and shows a **Retry session** control on transient errors; clears only on `401` or sign-out. |
| **Market & Favorites** | Required to load/refresh catalog | Filtering/searching works on the currently loaded in-memory catalog snapshot; initial load failures show an inline **Retry** panel instead of an empty state. |
| **Product Request** | Yes | Preserves description and selected photos on failure; blocks duplicate taps while uploading. |
| **Basket & Checkout** | Yes (quotes, saved addresses, order creation) | In-memory basket editing continues; quote & checkout require live server responses. No offline order placement. |
| **Orders List & Order Detail** | Yes | Keeps previously loaded orders visible with a **Retry** banner if refresh fails; chat & status streams reconnect with bounded backoff (`1s`–`15s`) and stop cleanly on `401`/`403`/`404`. |
| **GCash Reference, Cancel, Approvals, Evidence, Reviews** | Yes | Blocks double-taps, preserves user inputs on transient failure, and refreshes order/review state on ambiguous `409`/timeout outcomes. |
| **Live GPS Tracking & Rider GPS Broadcast** | Yes | Customer map reconnects with `2s`–`15s` backoff; rider broadcast retries transient WebSocket drops up to 3 times (`2s`, `4s`, `8s`) before pausing with manual resume and manual coordinate fallback. |
| **Vendor Dashboard (Queue, Inventory, Payouts)** | Yes | Preserves edited prices, stock quantities, product form fields/photos, and GCash payout number on failure; shows inline retry controls. |
| **Admin / Staff Operations** | Yes | Shows explicit loading, error, and **Retry** states across approvals, payment audit, rider directory, purchases, cash collection, settlements, and refunds. |
| **Account & Device Sessions** | Yes | Preserves auth form inputs on transient failure; guards against duplicate login/session-revoke taps. |

### Intentional Local Storage & Memory-Only State

- **Persistent encrypted storage (native only)**: Android Keystore (`SessionVault.kt` / `vault/android.rs`) and iOS Keychain (`vault/ios.rs`) store **only** the `RememberedCredential { origin, token }` device refresh credential.
- **Browser storage (`wasm32`)**: Uses same-origin `HttpOnly` cookies managed by the browser; no credentials or order data are written to `localStorage` or `sessionStorage`.
- **Memory-only (`State` signals & in-memory `reqwest::cookie::Jar`)**: Access cookie, `Account`, catalog/categories/settings snapshot, basket, favorites, `pending` checkout (`idempotency_key`), and active order/chat views. All in-memory state clears on sign-out or app termination.
- **Security guarantee**: No customer addresses, GPS coordinates, chat histories, payment references, or passwords are persisted to an unencrypted local cache.


