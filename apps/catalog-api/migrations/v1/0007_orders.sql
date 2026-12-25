CREATE TABLE orders (
    id INTEGER PRIMARY KEY CHECK (id > 0),
    customer_id INTEGER NOT NULL CHECK (customer_id > 0),
    warehouse_id INTEGER NOT NULL CHECK (warehouse_id > 0),
    status TEXT NOT NULL CHECK (status IN ('draft', 'confirmed', 'cancelled')),
    total_vnd INTEGER NOT NULL CHECK (typeof(total_vnd) = 'integer' AND total_vnd >= 0),
    recipient_name TEXT NOT NULL,
    phone TEXT NOT NULL,
    address_line TEXT NOT NULL,
    city TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    FOREIGN KEY (customer_id) REFERENCES customers(id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id) ON DELETE RESTRICT ON UPDATE RESTRICT
);
CREATE INDEX orders_customer_id_idx ON orders(customer_id, id);
CREATE INDEX orders_warehouse_id_idx ON orders(warehouse_id, id);
CREATE INDEX orders_status_idx ON orders(status, id);

CREATE TABLE order_items (
    order_id INTEGER NOT NULL CHECK (order_id > 0),
    product_id INTEGER NOT NULL CHECK (product_id > 0),
    sku_snapshot TEXT NOT NULL,
    name_snapshot TEXT NOT NULL,
    unit_price_vnd INTEGER NOT NULL CHECK (typeof(unit_price_vnd) = 'integer' AND unit_price_vnd >= 0),
    quantity INTEGER NOT NULL CHECK (typeof(quantity) = 'integer' AND quantity BETWEEN 1 AND 10000),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (order_id, product_id),
    FOREIGN KEY (order_id) REFERENCES orders(id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    FOREIGN KEY (product_id) REFERENCES products(id) ON DELETE RESTRICT ON UPDATE RESTRICT
);
CREATE INDEX order_items_product_id_idx ON order_items(product_id);

ALTER TABLE inventory_movements RENAME TO inventory_movements_old;
CREATE TABLE inventory_movements (
    id INTEGER PRIMARY KEY CHECK (id > 0),
    warehouse_id INTEGER NOT NULL CHECK (warehouse_id > 0),
    product_id INTEGER NOT NULL CHECK (product_id > 0),
    order_id INTEGER,
    kind TEXT NOT NULL CHECK (kind IN ('adjustment', 'order_confirm', 'order_cancel')),
    delta INTEGER NOT NULL CHECK (typeof(delta) = 'integer' AND delta != 0),
    idempotency_key TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    CHECK (
        (kind = 'adjustment' AND order_id IS NULL AND idempotency_key IS NOT NULL)
        OR (kind = 'order_confirm' AND order_id IS NOT NULL AND idempotency_key IS NULL AND delta < 0)
        OR (kind = 'order_cancel' AND order_id IS NOT NULL AND idempotency_key IS NULL AND delta > 0)
    ),
    UNIQUE (warehouse_id, idempotency_key),
    UNIQUE (order_id, warehouse_id, product_id, kind),
    FOREIGN KEY (warehouse_id, product_id) REFERENCES inventory_balances(warehouse_id, product_id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    FOREIGN KEY (order_id) REFERENCES orders(id) ON DELETE RESTRICT ON UPDATE RESTRICT
);
INSERT INTO inventory_movements SELECT * FROM inventory_movements_old;
DROP TABLE inventory_movements_old;
CREATE INDEX inventory_movements_warehouse_id_idx ON inventory_movements(warehouse_id, id);
CREATE INDEX inventory_movements_product_id_idx ON inventory_movements(product_id, id);
