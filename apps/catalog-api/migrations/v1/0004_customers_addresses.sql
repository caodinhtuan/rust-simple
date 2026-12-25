CREATE TABLE customers (
    id INTEGER PRIMARY KEY CHECK (id > 0),
    email TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (
        length(email) BETWEEN 3 AND 254 AND email = trim(email)
        AND email NOT GLOB '*[^ -~]*' AND email NOT GLOB '* *'
        AND length(email) - length(replace(email, '@', '')) = 1
        AND instr(email, '@') > 1 AND instr(email, '@') < length(email)
    ),
    full_name TEXT NOT NULL CHECK (length(full_name) BETWEEN 1 AND 200 AND full_name = trim(full_name)),
    status TEXT NOT NULL CHECK (status IN ('active', 'inactive')),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE customer_addresses (
    id INTEGER PRIMARY KEY CHECK (id > 0),
    customer_id INTEGER NOT NULL CHECK (customer_id > 0),
    recipient_name TEXT NOT NULL CHECK (length(recipient_name) BETWEEN 1 AND 200 AND recipient_name = trim(recipient_name)),
    phone TEXT NOT NULL CHECK (length(phone) BETWEEN 3 AND 32 AND phone = trim(phone)),
    address_line TEXT NOT NULL CHECK (length(address_line) BETWEEN 1 AND 500 AND address_line = trim(address_line)),
    city TEXT NOT NULL CHECK (length(city) BETWEEN 1 AND 100 AND city = trim(city)),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    FOREIGN KEY (customer_id) REFERENCES customers(id) ON DELETE CASCADE ON UPDATE RESTRICT
);
CREATE INDEX customer_addresses_customer_id_idx ON customer_addresses(customer_id, id);
