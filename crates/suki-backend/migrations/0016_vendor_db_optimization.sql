-- Optimize vendor inventory, incoming order polling, catalog filtering, and media lookups.
CREATE INDEX IF NOT EXISTS idx_order_items_vendor_order ON order_items (vendor_id, order_id);
CREATE INDEX IF NOT EXISTS idx_orders_vendor_status_created ON orders (vendor_id, status, created_at);
CREATE INDEX IF NOT EXISTS idx_orders_status_created ON orders (status, created_at);
CREATE INDEX IF NOT EXISTS idx_products_vendor_available_updated ON products (vendor_id, available, updated_at);
CREATE INDEX IF NOT EXISTS idx_products_available_category_id ON products (available, category, id);
CREATE INDEX IF NOT EXISTS idx_media_objects_owner_product_created ON media_objects (owner_id, product_id, created_at);
CREATE INDEX IF NOT EXISTS idx_users_status_role ON users (status, role);
