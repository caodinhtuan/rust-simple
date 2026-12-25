-- Match the stable newest-first order list, with and without common filters.
CREATE INDEX orders_created_at_id_idx ON orders(created_at DESC, id DESC);
CREATE INDEX orders_status_created_at_id_idx ON orders(status, created_at DESC, id DESC);
CREATE INDEX orders_customer_created_at_id_idx ON orders(customer_id, created_at DESC, id DESC);
-- Movement queries may filter by both warehouse and product.
CREATE INDEX inventory_movements_warehouse_product_id_idx ON inventory_movements(warehouse_id, product_id, id);
