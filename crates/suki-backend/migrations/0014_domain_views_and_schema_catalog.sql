-- Organize Suki Davao's MariaDB schema into trackable logical domains
-- without modifying historical migrations (0001-0013) or breaking SQLx queries.
--
-- Domains:
--   [auth]     Identity, sessions, password resets, onboarding, rate limits
--   [vendor]   Vendor stalls, categories, catalog products, settlements, reviews
--   [customer] Customer addresses and product requests
--   [orders]   Orders, items, snapshots, integrity, adjustments, substitutions, chat
--   [payments] Customer payment evidence and refunds
--   [delivery] Delivery quotes, live GPS locations, rider reviews, expenses
--   [media]    Public R2 media objects and private customer/order evidence
--   [ops]      Platform settings, audit logs, encryption checks

-- 1. Domain table comments for information_schema.TABLES discoverability
ALTER TABLE users COMMENT = '[auth] Registered accounts across customer, vendor, courier, and admin roles';
ALTER TABLE sessions COMMENT = '[auth] Legacy access sessions';
ALTER TABLE user_sessions COMMENT = '[auth] Rotating device refresh sessions';
ALTER TABLE spent_refresh_tokens COMMENT = '[auth] Replay-protection log of rotated refresh tokens';
ALTER TABLE login_attempts COMMENT = '[auth] Per-identity authentication rate-limit counters';
ALTER TABLE ingress_attempts COMMENT = '[auth] Persistent IP ingress rate-limit counters';
ALTER TABLE password_resets COMMENT = '[auth] Single-use password reset tokens';
ALTER TABLE onboarding_decisions COMMENT = '[auth] Immutable admin approval/rejection decisions for vendors & riders';

ALTER TABLE vendor_profiles COMMENT = '[vendor] Vendor stall profiles, GCash payout number, and reputation';
ALTER TABLE categories COMMENT = '[vendor] Marketplace product categories';
ALTER TABLE products COMMENT = '[vendor] Vendor catalog listings, centavo prices, weights, and stock flag';
ALTER TABLE vendor_settlements COMMENT = '[vendor] Recorded payouts/settlements to vendor stalls per order';
ALTER TABLE vendor_reviews COMMENT = '[vendor] Immutable customer ratings and reviews for vendor stalls';

ALTER TABLE customer_addresses COMMENT = '[customer] Saved customer delivery addresses and coordinates';
ALTER TABLE customer_product_requests COMMENT = '[customer] Customer-submitted requests for unlisted market goods';

ALTER TABLE orders COMMENT = '[orders] Customer orders, status, payment method, and snapshotted vendor';
ALTER TABLE order_items COMMENT = '[orders] Immutable order line items and vendor/rider quantity confirmations';
ALTER TABLE order_snapshots COMMENT = '[orders] Encrypted & signed checkout price/weight snapshots';
ALTER TABLE order_integrity COMMENT = '[orders] Append-only HMAC integrity chain per order';
ALTER TABLE order_status_history COMMENT = '[orders] Append-only order status transition log';
ALTER TABLE adjustments COMMENT = '[orders] Spending-limit adjustment proposals and customer approvals';
ALTER TABLE substitutions COMMENT = '[orders] Item substitution proposals and customer approvals';
ALTER TABLE chat_messages COMMENT = '[orders] Order-scoped chat messages across customer, vendor, and rider';

ALTER TABLE payments COMMENT = '[payments] Customer-submitted GCash payment evidence and admin verification';
ALTER TABLE refunds COMMENT = '[payments] Pending and processed customer refund obligations';

ALTER TABLE delivery_quotes COMMENT = '[delivery] Expiring Bankerohan distance + weight delivery quotes';
ALTER TABLE delivery_locations COMMENT = '[delivery] Ephemeral live GPS coordinates for active deliveries';
ALTER TABLE rider_reviews COMMENT = '[delivery] Immutable customer ratings and reviews for riders';
ALTER TABLE expenses COMMENT = '[delivery] Courier/admin incidental order expenses';

ALTER TABLE media_objects COMMENT = '[media] Public R2 media object metadata (avatars & product photos)';
ALTER TABLE customer_product_request_media COMMENT = '[media] Private R2 reference photos for customer product requests';
ALTER TABLE order_evidence COMMENT = '[media] Private R2 order evidence photos';

ALTER TABLE settings COMMENT = '[ops] Singleton platform configuration (fees, bounds, retention)';
ALTER TABLE audit_logs COMMENT = '[ops] Append-only security and domain audit trail';
ALTER TABLE data_encryption_check COMMENT = '[ops] Field encryption key verification canary';

-- 2. Domain-prefixed read-only views for easier tracking and reporting
CREATE OR REPLACE VIEW v_auth_accounts AS
SELECT
    id,
    name,
    email,
    phone,
    role,
    status,
    reputation_score,
    total_deliveries,
    created_at
FROM users;

CREATE OR REPLACE VIEW v_vendor_stalls AS
SELECT
    vp.user_id AS vendor_id,
    u.name AS owner_name,
    u.email,
    u.status AS account_status,
    vp.shop_name,
    vp.gcash_number,
    vp.reputation_score,
    vp.total_reviews,
    vp.reputation_points,
    vp.five_star_streak,
    u.created_at
FROM vendor_profiles vp
JOIN users u ON u.id = vp.user_id;

CREATE OR REPLACE VIEW v_vendor_catalog AS
SELECT
    p.id AS product_id,
    p.vendor_id,
    vp.shop_name,
    u.status AS vendor_status,
    p.name,
    p.local_name,
    p.category,
    p.unit,
    p.weight_grams,
    p.price_centavos,
    p.available,
    p.image,
    p.updated_at
FROM products p
JOIN vendor_profiles vp ON vp.user_id = p.vendor_id
JOIN users u ON u.id = p.vendor_id;

CREATE OR REPLACE VIEW v_vendor_incoming_items AS
SELECT
    oi.id AS item_id,
    oi.order_id,
    oi.vendor_id,
    vp.shop_name,
    oi.product_id,
    oi.name AS item_name,
    oi.unit,
    oi.unit_price_centavos,
    oi.quantity_milli,
    oi.available_quantity_milli,
    oi.estimated_cost_centavos,
    oi.actual_quantity_milli,
    oi.actual_cost_centavos,
    oi.unavailable,
    o.status AS order_status,
    o.payment_method,
    o.payment_status,
    o.created_at AS order_created_at
FROM order_items oi
JOIN orders o ON o.id = oi.order_id
JOIN vendor_profiles vp ON vp.user_id = oi.vendor_id;

CREATE OR REPLACE VIEW v_vendor_settlements AS
SELECT
    vs.order_id,
    o.vendor_id,
    vp.shop_name,
    o.status AS order_status,
    o.payment_method,
    o.goods_subtotal_centavos,
    o.final_goods_centavos,
    vs.amount_centavos AS settled_amount_centavos,
    vs.reference,
    vs.recorded_by,
    vs.recorded_at
FROM vendor_settlements vs
JOIN orders o ON o.id = vs.order_id
LEFT JOIN vendor_profiles vp ON vp.user_id = o.vendor_id;

CREATE OR REPLACE VIEW v_order_overview AS
SELECT
    o.id AS order_id,
    o.customer_id,
    o.vendor_id,
    o.courier_id,
    o.status,
    o.payment_method,
    o.payment_status,
    o.distance_meters,
    o.weight_grams,
    o.delivery_fee_centavos,
    o.goods_subtotal_centavos,
    o.authorized_goods_centavos,
    o.final_goods_centavos,
    o.created_at,
    o.updated_at,
    o.delivered_at
FROM orders o;

CREATE OR REPLACE VIEW v_payment_pending_verification AS
SELECT
    p.id AS payment_id,
    p.order_id,
    o.customer_id,
    o.vendor_id,
    p.reference,
    p.claimed_amount_centavos,
    p.status,
    p.created_at
FROM payments p
JOIN orders o ON o.id = p.order_id
WHERE p.status = 'under_verification';

CREATE OR REPLACE VIEW v_delivery_active_routes AS
SELECT
    dl.order_id,
    dl.courier_id,
    u.name AS courier_name,
    o.status AS order_status,
    dl.lat,
    dl.lng,
    dl.heading,
    dl.speed,
    dl.observed_at,
    dl.reported_at
FROM delivery_locations dl
JOIN orders o ON o.id = dl.order_id
JOIN users u ON u.id = dl.courier_id;

CREATE OR REPLACE VIEW v_ops_audit_recent AS
SELECT
    al.id,
    al.actor_id,
    u.role AS actor_role,
    al.action,
    al.entity_id,
    al.created_at
FROM audit_logs al
LEFT JOIN users u ON u.id = al.actor_id;
