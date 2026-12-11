-- Product photo gallery: up to 5 vendor photos per product, one cover,
-- caption/alt text, hide flag and a freshness timestamp customers can see.
-- Additive only: existing products/media_objects rows are preserved and backfilled.

CREATE TABLE product_photos (
    id CHAR(36) PRIMARY KEY,
    product_id BIGINT NOT NULL,
    vendor_id CHAR(36) NOT NULL,
    media_id CHAR(36) NOT NULL,
    position TINYINT NOT NULL DEFAULT 0,
    is_cover BOOLEAN NOT NULL DEFAULT FALSE,
    alt_text VARCHAR(160) NOT NULL DEFAULT '',
    caption VARCHAR(160) NOT NULL DEFAULT '',
    status ENUM('visible','hidden') NOT NULL DEFAULT 'visible',
    captured_at BIGINT NOT NULL,
    created_at BIGINT NOT NULL,
    cover_key TINYINT AS (IF(is_cover AND status = 'visible', 1, NULL)) VIRTUAL,
    CONSTRAINT chk_product_photos_position CHECK (position BETWEEN 0 AND 4),
    UNIQUE KEY uq_product_photos_media (media_id),
    UNIQUE KEY uq_product_photos_position (product_id, position),
    UNIQUE KEY uq_product_photos_one_cover (product_id, cover_key),
    KEY ix_product_photos_visible (product_id, status, position),
    CONSTRAINT fk_product_photos_product FOREIGN KEY (product_id) REFERENCES products(id) ON DELETE CASCADE,
    CONSTRAINT fk_product_photos_vendor FOREIGN KEY (vendor_id) REFERENCES vendor_profiles(user_id),
    CONSTRAINT fk_product_photos_media FOREIGN KEY (media_id) REFERENCES media_objects(id)
);

ALTER TABLE products
    ADD COLUMN photo_count BIGINT NOT NULL DEFAULT 0,
    ADD COLUMN photos_updated_at BIGINT NULL;

-- Backfill: the newest existing media object of each product becomes its cover.
INSERT INTO product_photos
    (id, product_id, vendor_id, media_id, position, is_cover, alt_text, caption, status, captured_at, created_at)
SELECT m.id, m.product_id, m.owner_id, m.id, 0, TRUE, LEFT(p.name, 160), '', 'visible', m.created_at, m.created_at
FROM media_objects m
JOIN products p ON p.id = m.product_id AND p.vendor_id = m.owner_id
WHERE m.product_id IS NOT NULL
  AND m.id = (
      SELECT m2.id FROM media_objects m2
      WHERE m2.product_id = m.product_id
      ORDER BY m2.created_at DESC, m2.id DESC
      LIMIT 1
  );

UPDATE products p
JOIN product_photos pp ON pp.product_id = p.id
SET p.photo_count = 1, p.photos_updated_at = pp.captured_at;

ALTER TABLE product_photos COMMENT = '[media] Vendor product photo gallery (cover, order, caption, freshness)';

CREATE OR REPLACE VIEW v_media_product_photos AS
SELECT
    pp.id AS photo_id,
    pp.product_id,
    p.name AS product_name,
    pp.vendor_id,
    vp.shop_name,
    pp.position,
    pp.is_cover,
    pp.status,
    pp.alt_text,
    pp.caption,
    pp.captured_at,
    m.public_url
FROM product_photos pp
JOIN products p ON p.id = pp.product_id
JOIN vendor_profiles vp ON vp.user_id = pp.vendor_id
JOIN media_objects m ON m.id = pp.media_id;

-- Exactly what a customer is allowed to see for each stall product.
CREATE OR REPLACE VIEW v_customer_catalog AS
SELECT
    p.id AS product_id,
    p.name,
    p.local_name,
    p.category,
    p.unit,
    p.weight_grams,
    p.price_centavos,
    p.available,
    p.image_url AS cover_url,
    p.photo_count,
    p.photos_updated_at,
    vp.shop_name AS stall
FROM products p
JOIN vendor_profiles vp ON vp.user_id = p.vendor_id
JOIN users u ON u.id = p.vendor_id
WHERE u.status = 'active';
