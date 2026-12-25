-- Stable ownership keys let the demo seeder find only orders it created.
CREATE TABLE demo_seed_orders (
    seed_key TEXT PRIMARY KEY CHECK (length(seed_key) BETWEEN 1 AND 100),
    order_id INTEGER NOT NULL UNIQUE,
    FOREIGN KEY (order_id) REFERENCES orders(id) ON DELETE CASCADE ON UPDATE RESTRICT
);
