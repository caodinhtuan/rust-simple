CREATE TABLE products (
    id INTEGER PRIMARY KEY CHECK (id > 0),
    category_id INTEGER NOT NULL CHECK (category_id > 0),
    sku TEXT NOT NULL UNIQUE CHECK (
        length(sku) BETWEEN 3 AND 32
        AND sku = upper(trim(sku))
        AND sku NOT GLOB '*[^A-Z0-9-]*'
    ),
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 200 AND name = trim(name)),
    price_vnd INTEGER NOT NULL CHECK (typeof(price_vnd) = 'integer' AND price_vnd >= 0),
    status TEXT NOT NULL CHECK (status IN ('active', 'inactive')),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    FOREIGN KEY (category_id) REFERENCES categories(id) ON DELETE RESTRICT ON UPDATE RESTRICT
);

CREATE INDEX products_category_id_idx ON products(category_id);