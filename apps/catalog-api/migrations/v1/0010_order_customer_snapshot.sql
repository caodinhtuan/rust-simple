ALTER TABLE orders ADD COLUMN customer_name_snapshot TEXT;

UPDATE orders
SET customer_name_snapshot = COALESCE(
    (SELECT full_name FROM customers WHERE customers.id = orders.customer_id),
    recipient_name
);
