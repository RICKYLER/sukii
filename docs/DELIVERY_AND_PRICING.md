# Suki Delivery and Pricing Reference

> [!IMPORTANT]
> The canonical pricing logic lives in [`crates/suki-shared/src/delivery.rs`](../crates/suki-shared/src/delivery.rs) and [`crates/suki-shared/src/pricing.rs`](../crates/suki-shared/src/pricing.rs), enforced server-side in [`crates/suki-backend/src/delivery.rs`](../crates/suki-backend/src/delivery.rs), [`crates/suki-backend/src/orders.rs`](../crates/suki-backend/src/orders.rs), and [`crates/suki-shared/src/snapshots.rs`](../crates/suki-shared/src/snapshots.rs). Worked examples below are regression-tested directly against those functions.

## 1. Canonical Weight-Based Delivery Pricing (`POST /api/quotes/delivery`)

All current customer checkouts use weight-based quotes anchored at **Bankerohan Market, Davao City**.

- **Origin coordinates (fixed constants):** `BANKEROHAN_LAT = 7.0644`, `BANKEROHAN_LNG = 125.6027` (`suki-shared::delivery`). Admin settings `pickup_lat`, `pickup_lng`, `base_fee_centavos`, and `per_km_centavos` are **not** used by `POST /api/quotes/delivery`.
- **Rates and floor (fixed constants):**
  - Distance rate (`DISTANCE_RATE_CENTAVOS`): **`700` centavos/km** (`₱7.00`/km)
  - Weight rate (`WEIGHT_RATE_CENTAVOS`): **`500` centavos/kg** (`₱5.00`/kg)
  - Minimum delivery fee floor (`MINIMUM_FEE_CENTAVOS`): **`8500` centavos** (`₱85.00`)
- **Formula (integer centavos):**
  1. Compute unrounded millicentavos: `scaled = meters * 700 + grams * 500`.
  2. Round half up **once** after combining both terms: `combined_centavos = (scaled + 500) / 1000`.
  3. Apply the floor **after** adding both rates: `delivery_fee_centavos = max(8500, combined_centavos)`.
  *(Note: `₱85.00` is a floor, not an additive base charge on top of `₱7.00/km` and `₱5.00/kg`.)*
- **Units, rounding, and bounds:**
  - Road distance `meters` comes from Google Routes `directions/v2:computeRoutes` (`routes.distanceMeters`) and must satisfy `0 < meters <= settings.max_distance_meters` (default `30_000` m = 30 km, admin-configurable `100..=100_000` m) with destination coordinates inside the configured bounding box (`south=6.9, north=7.3, west=125.3, east=125.75` by default).
  - Cart weight `grams` must satisfy `1 <= grams <= 100_000` (`MAX_CART_WEIGHT_GRAMS`, 1 g to 100 kg).
  - Product selling-unit weight `unit_grams` must be in `1..=50_000` g (migration `0003_marketplace.sql` backfills earlier products to `1000` g).
  - Line weight is `line_weight_milligrams = unit_grams * quantity_milli`, summed across all order lines, then **rounded up** to whole grams via `grams_rounded_up(milligrams) = (milligrams + 999) / 1000`.
- **Quote lifecycle & checkout validation:**
  - Quotes expire after **10 minutes** (`600` seconds), are single-use, customer-owned, and limited to 15 unexpired quotes per customer (consumed quotes still count toward the cap until expiration).
  - All lines in a weighted checkout order must belong to **one vendor stall**, and checkout revalidates product prices, availability, and exact `grams_rounded_up` total weight against the quote.
  - Supported payment methods: `gcash` and `cash_on_delivery`.

---

## 2. Goods Pricing, Minimum Order, and Service Fees

- **Monetary representation:** All currency values are signed 64-bit integer **centavos** (`100` centavos = `₱1.00`). No floating-point arithmetic is used in fee or total calculations.
- **Line item calculation (`suki_shared::pricing::cost`):**
  - Quantities use thousandths of the listed selling unit (`quantity_milli`, `0..=1_000_000`; e.g., `1500` = `1.5` units).
  - Line total rounds half up: `(price_centavos * quantity_milli + 500) / 1000`.
- **Goods subtotal limits (`suki_shared::pricing::permits_goods_subtotal`):**
  - Default goods minimum (`DEFAULT_MINIMUM_CENTAVOS` & `settings.minimum_centavos` default): **`45_000` centavos (`₱450.00`)**.
  - This minimum applies to **goods subtotal only**, excluding delivery (`admin` may configure `1..=1_000_000` centavos via `PUT /api/settings`).
  - Maximum product price and goods subtotal (`MAX_GOODS_CENTAVOS`): **`100_000_000` centavos (`₱1000000.00`)**.
- **Separate service or platform fee:** **None.** At checkout, `total_centavos = goods_subtotal_centavos + delivery_fee_centavos`.

---

## 3. Legacy Delivery Pricing (`POST /api/delivery/quote` — Disabled by Default)

> [!NOTE]
> `POST /api/delivery/quote` returns **`410 Gone`** unless `SUKI_ALLOW_LEGACY_QUOTES=true` is explicitly set. Keep it disabled in production; it exists only as a temporary compatibility path while migrating older deployments and preserves historical snapshots for pre-existing orders.

When enabled (`SUKI_ALLOW_LEGACY_QUOTES=true`):
- Origin uses admin-configured `settings.pickup_lat` and `settings.pickup_lng`.
- Formula (`suki_shared::pricing::delivery_fee`):
  - `base_fee_centavos + ((per_km_centavos * meters + 500) / 1000)`
- Schema defaults (`migrations/0001_core.sql`):
  - `base_fee_centavos = 6000` (`₱60.00`)
  - `per_km_centavos = 350` (`₱3.50`/km)
- Legacy quotes do **not** support `cash_on_delivery` (GCash only).

---

## 4. Tested Worked Examples

All values below are verified by unit tests in `crates/suki-shared/src/delivery.rs`, `crates/suki-shared/src/pricing.rs`, `crates/suki-shared/src/snapshots.rs`, `crates/suki-backend/src/delivery.rs`, and `landing/src/data.rs`:

| Scenario | Inputs | Calculation | Tested Result |
|---|---|---|---|
| **Current — Floor applied** | `3,000 m` (3.0 km), `2,000 g` (2.0 kg) | `(3000×700 + 2000×500 + 500)/1000 = 3100` (`₱31.00`) → `max(8500, 3100)` | **`₱85.00`** (`8500`, top-up `5400`) |
| **Current — Toril preset** | `14,500 m` (14.5 km), `5,500 g` (5.5 kg) | `(14500×700 + 5500×500 + 500)/1000 = 12900` | **`₱129.00`** (`12900`) |
| **Current — Above floor** | `15,000 m` (15.0 km), `10,000 g` (10.0 kg) | `(15000×700 + 10000×500 + 500)/1000 = 15500` | **`₱155.00`** (`15500`) |
| **Current — Half-up rounding (`.5` centavo)** | `15,000 m`, `10,001 g` | `(10_500_000 + 5_000_500 + 500)/1000 = 15501` | **`₱155.01`** (`15501`) |
| **Current — Combined half-up (`15,001 m`, `10,001 g`)** | `15,001 m`, `10,001 g` | `(10_500_700 + 5_000_500 + 500)/1000 = 15501` | **`₱155.01`** (`15501`) |
| **Current — Sub-gram ceiling weight** | `500 g/unit` × `501 milli` | `250_500 mg` → `(250_500 + 999)/1000` | **`251 g`** |
| **Current — Line item half-up** | `101` centavos × `500 milli` | `(101×500 + 500)/1000 = 51` | **`₱0.51`** (`51`) |
| **Current — Line item sub-half truncation** | `1` centavo × `499 milli` | `(1×499 + 500)/1000 = 0` | **`₱0.00`** (`0`) |
| **Current — Minimum order total (`Rice` + floor)** | Goods `₱450.00` (`45000`), Delivery `₱85.00` (`8500`) | `45000 + 8500 = 53500` (no service fee) | **`₱535.00`** (`53500`) |
| **Legacy (`SUKI_ALLOW_LEGACY_QUOTES=true`) — Exact km** | `5,000 m`, base `6000`, rate `350`/km | `6000 + (350×5000 + 500)/1000 = 7750` | **`₱77.50`** (`7750`) |
| **Legacy (`SUKI_ALLOW_LEGACY_QUOTES=true`) — Rounding** | `1,234 m`, base `6000`, rate `350`/km | `6000 + (350×1234 + 500)/1000 = 6432` | **`₱64.32`** (`6432`) |
| **Legacy (`SUKI_ALLOW_LEGACY_QUOTES=true`) — Short trip** | `10 m`, base `6000`, rate `350`/km | `6000 + (350×10 + 500)/1000 = 6004` | **`₱60.04`** (`6004`) |
