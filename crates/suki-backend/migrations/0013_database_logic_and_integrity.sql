-- Database-level referential integrity, operational indexes, domain constraints,
-- immutability/business-guard triggers, and ephemeral record pruning.

-- 1. Missing foreign keys
ALTER TABLE order_items
    ADD CONSTRAINT fk_order_items_vendor FOREIGN KEY (vendor_id) REFERENCES vendor_profiles(user_id);

ALTER TABLE delivery_locations
    ADD CONSTRAINT fk_delivery_locations_courier FOREIGN KEY (courier_id) REFERENCES users(id);

ALTER TABLE order_status_history
    ADD CONSTRAINT fk_order_status_history_actor FOREIGN KEY (actor_id) REFERENCES users(id);

ALTER TABLE refunds
    ADD CONSTRAINT fk_refunds_processed_by FOREIGN KEY (processed_by) REFERENCES users(id);

ALTER TABLE expenses
    ADD CONSTRAINT fk_expenses_actor FOREIGN KEY (actor_id) REFERENCES users(id);

ALTER TABLE audit_logs
    ADD CONSTRAINT fk_audit_logs_actor FOREIGN KEY (actor_id) REFERENCES users(id);

-- 2. Operational & query indexes
CREATE INDEX idx_orders_created_at ON orders(created_at);
CREATE INDEX idx_orders_status_created ON orders(status, created_at);
CREATE INDEX idx_orders_customer_created ON orders(customer_id, created_at);
CREATE INDEX idx_orders_courier_status ON orders(courier_id, status, created_at);
CREATE INDEX idx_orders_vendor_status ON orders(vendor_id, status, created_at);

CREATE INDEX idx_order_items_vendor ON order_items(vendor_id, order_id);

CREATE INDEX idx_products_vendor_available ON products(vendor_id, available);
CREATE INDEX idx_products_category_available ON products(category, available);

CREATE INDEX idx_delivery_quotes_customer_expires ON delivery_quotes(customer_id, expires_at);
CREATE INDEX idx_delivery_quotes_expires ON delivery_quotes(expires_at);

CREATE INDEX idx_payments_order_status ON payments(order_id, status, created_at);
CREATE INDEX idx_payments_status_created ON payments(status, created_at);

CREATE INDEX idx_adjustments_order_status ON adjustments(order_id, status);
CREATE INDEX idx_substitutions_item_id ON substitutions(item_id, id);

CREATE INDEX idx_chat_messages_sender_created ON chat_messages(sender_id, created_at);

CREATE INDEX idx_users_status_role ON users(status, role, created_at);
CREATE INDEX idx_users_created_at ON users(created_at);

CREATE INDEX idx_audit_logs_entity ON audit_logs(entity_id, created_at);
CREATE INDEX idx_audit_logs_actor ON audit_logs(actor_id, created_at);

-- 3. Domain & monetary CHECK constraints
ALTER TABLE orders
    ADD CONSTRAINT chk_orders_status CHECK (status IN (
        'awaiting_payment','payment_verification','paid','confirmed','shopping',
        'price_adjustment','ready_for_delivery','out_for_delivery','delivered',
        'completed','canceled'
    )),
    ADD CONSTRAINT chk_orders_payment_status CHECK (payment_status IN (
        'awaiting_payment','under_verification','paid','partially_refunded',
        'refunded','rejected','cod_pending'
    )),
    ADD CONSTRAINT chk_orders_amounts CHECK (
        distance_meters >= 0 AND delivery_fee_centavos >= 0
        AND goods_subtotal_centavos >= 0 AND authorized_goods_centavos >= 0
        AND (final_goods_centavos IS NULL OR final_goods_centavos >= 0)
    );

ALTER TABLE order_items
    ADD CONSTRAINT chk_order_items_amounts CHECK (
        unit_price_centavos > 0 AND quantity_milli > 0 AND estimated_cost_centavos >= 0
        AND (actual_quantity_milli IS NULL OR actual_quantity_milli >= 0)
        AND (actual_unit_price_centavos IS NULL OR actual_unit_price_centavos >= 0)
        AND (actual_cost_centavos IS NULL OR actual_cost_centavos >= 0)
        AND (available_quantity_milli IS NULL OR available_quantity_milli >= 0)
    );

ALTER TABLE payments
    ADD CONSTRAINT chk_payments_status CHECK (status IN ('under_verification','paid','rejected')),
    ADD CONSTRAINT chk_payments_amounts CHECK (
        claimed_amount_centavos > 0
        AND (received_amount_centavos IS NULL OR received_amount_centavos >= 0)
    );

ALTER TABLE refunds
    ADD CONSTRAINT chk_refunds_status CHECK (status IN ('pending','processed')),
    ADD CONSTRAINT chk_refunds_amount CHECK (amount_centavos > 0);

ALTER TABLE adjustments
    ADD CONSTRAINT chk_adjustments_status CHECK (status IN ('pending','approved','rejected')),
    ADD CONSTRAINT chk_adjustments_amount CHECK (proposed_goods_centavos >= 0);

ALTER TABLE substitutions
    ADD CONSTRAINT chk_substitutions_status CHECK (status IN ('pending','approved','rejected')),
    ADD CONSTRAINT chk_substitutions_amounts CHECK (quantity_milli > 0 AND unit_price_centavos > 0);

ALTER TABLE expenses
    ADD CONSTRAINT chk_expenses_amount CHECK (amount_centavos > 0);

ALTER TABLE delivery_quotes
    ADD CONSTRAINT chk_delivery_quotes_amounts CHECK (
        distance_meters >= 0 AND fee_centavos >= 0
        AND base_fee_centavos >= 0 AND per_km_centavos >= 0
    );

ALTER TABLE settings
    ADD CONSTRAINT chk_settings_values CHECK (
        base_fee_centavos >= 0 AND per_km_centavos >= 0 AND minimum_centavos >= 0
        AND max_distance_meters > 0 AND chat_retention_days BETWEEN 1 AND 365
    );

ALTER TABLE customer_product_requests
    ADD CONSTRAINT chk_product_requests_status CHECK (status IN ('submitted','reviewing','fulfilled','rejected'));

-- 4. Append-only immutability triggers
CREATE TRIGGER order_status_history_no_update BEFORE UPDATE ON order_status_history FOR EACH ROW
    SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'Order status history is append-only';

CREATE TRIGGER order_status_history_no_delete BEFORE DELETE ON order_status_history FOR EACH ROW
    SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'Order status history is append-only';

CREATE TRIGGER audit_logs_no_update BEFORE UPDATE ON audit_logs FOR EACH ROW
    SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'Audit logs are append-only';

CREATE TRIGGER audit_logs_no_delete BEFORE DELETE ON audit_logs FOR EACH ROW
    SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'Audit logs are append-only';

CREATE TRIGGER onboarding_decisions_no_update BEFORE UPDATE ON onboarding_decisions FOR EACH ROW
    SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'Onboarding decisions are immutable';

CREATE TRIGGER onboarding_decisions_no_delete BEFORE DELETE ON onboarding_decisions FOR EACH ROW
    SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'Onboarding decisions are immutable';

-- 5. Business-guard triggers
CREATE TRIGGER orders_guard_immutable_fields BEFORE UPDATE ON orders FOR EACH ROW
BEGIN
    IF NOT (
        BINARY OLD.customer_id = BINARY NEW.customer_id
        AND BINARY OLD.idempotency_key = BINARY NEW.idempotency_key
        AND BINARY OLD.request_hash = BINARY NEW.request_hash
        AND OLD.created_at = NEW.created_at
    ) THEN
        SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'Order identity fields cannot be modified';
    END IF;
    IF OLD.delivered_at IS NOT NULL AND NEW.delivered_at IS NULL THEN
        SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'Order delivery timestamp cannot be cleared';
    END IF;
END;

CREATE TRIGGER vendor_profiles_require_vendor_role BEFORE INSERT ON vendor_profiles FOR EACH ROW
BEGIN
    DECLARE v_role VARCHAR(20);
    SELECT CAST(role AS CHAR) INTO v_role FROM users WHERE id = NEW.user_id;
    IF v_role IS NULL OR v_role <> 'vendor' THEN
        SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'Vendor profile requires a user with vendor role';
    END IF;
END;

-- 6. Ephemeral data pruning procedure
CREATE PROCEDURE prune_expired_records()
BEGIN
    DECLARE v_now BIGINT DEFAULT UNIX_TIMESTAMP();

    DELETE FROM sessions WHERE expires_at < v_now;
    DELETE FROM user_sessions WHERE expires_at < v_now;
    DELETE FROM login_attempts WHERE reset_at < v_now - 86400;
    DELETE FROM ingress_attempts WHERE reset_at < v_now - 86400;
    DELETE FROM password_resets
    WHERE expires_at < v_now - 86400
       OR (used_at IS NOT NULL AND used_at < v_now - 86400);
    DELETE FROM delivery_quotes WHERE expires_at < v_now - 86400;

    DELETE m FROM chat_messages m
    JOIN orders o ON o.id = m.order_id
    JOIN settings s ON s.id = 1
    WHERE o.status IN ('completed','canceled')
      AND o.updated_at < v_now - s.chat_retention_days * 86400;
END;
