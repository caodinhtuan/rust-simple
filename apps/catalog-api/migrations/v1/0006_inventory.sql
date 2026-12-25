CREATE TABLE inventory_balances (
    warehouse_id INTEGER NOT NULL CHECK (warehouse_id > 0),
    product_id INTEGER NOT NULL CHECK (product_id > 0),
    quantity INTEGER NOT NULL CHECK (typeof(quantity) = 'integer' AND quantity >= 0),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (warehouse_id, product_id),
    FOREIGN KEY (warehouse_id) REFERENCES warehouses(id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    FOREIGN KEY (product_id) REFERENCES products(id) ON DELETE RESTRICT ON UPDATE RESTRICT
);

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
        (kind = 'adjustment' AND order_id IS NULL AND idempotency_key IS NOT NULL AND delta != 0)
        OR (kind = 'order_confirm' AND order_id IS NOT NULL AND idempotency_key IS NULL AND delta < 0)
        OR (kind = 'order_cancel' AND order_id IS NOT NULL AND idempotency_key IS NULL AND delta > 0)
    ),
    UNIQUE (warehouse_id, idempotency_key),
    UNIQUE (order_id, warehouse_id, product_id, kind),
    FOREIGN KEY (warehouse_id, product_id) REFERENCES inventory_balances(warehouse_id, product_id) ON DELETE RESTRICT ON UPDATE RESTRICT
);
CREATE INDEX inventory_movements_warehouse_id_idx ON inventory_movements(warehouse_id, id);
CREATE INDEX inventory_movements_product_id_idx ON inventory_movements(product_id, id);
