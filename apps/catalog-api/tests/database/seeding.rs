use crate::common;

use catalog_api::seeder;
use sqlx::SqlitePool;

#[tokio::test]
async fn demo_seed_is_repeatable_and_keeps_inventory_ledger_consistent() {
    let app = common::TestApp::new().await;
    let first = seeder::seed_demo_data(&app.pool).await.unwrap();
    let second = seeder::seed_demo_data(&app.pool).await.unwrap();

    assert_eq!(first, second);
    assert_eq!(second.opening_stock, 25);
    assert_eq!(count(&app.pool, "categories").await, 100);
    assert_eq!(count(&app.pool, "products").await, 100);
    assert_eq!(count(&app.pool, "brands").await, 100);
    assert_eq!(count(&app.pool, "tags").await, 100);
    assert_eq!(count(&app.pool, "product_tags").await, 300);
    assert_eq!(count(&app.pool, "customers").await, 100);
    assert_eq!(count(&app.pool, "customer_addresses").await, 100);
    assert_eq!(count(&app.pool, "warehouses").await, 100);
    assert_eq!(count(&app.pool, "inventory_balances").await, 100);
    assert_eq!(count(&app.pool, "inventory_movements").await, 100);
    assert_eq!(count(&app.pool, "orders").await, 100);
    assert_eq!(count(&app.pool, "order_items").await, 100);

    let unconfirmable_seed_orders: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM orders o JOIN customers c ON c.id = o.customer_id JOIN warehouses w ON w.id = o.warehouse_id JOIN order_items oi ON oi.order_id = o.id JOIN products p ON p.id = oi.product_id WHERE o.status = 'draft' AND (c.status != 'active' OR w.status != 'active' OR p.status != 'active')",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(unconfirmable_seed_orders, 0);

    let product_statuses: i64 = sqlx::query_scalar(
        "SELECT COUNT(DISTINCT status) FROM products WHERE sku LIKE 'RUST-DEMO-%'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(product_statuses, 2);

    let order: (String, i64, i64, String, String) = sqlx::query_as(
        "SELECT orders.status, orders.total_vnd, order_items.quantity, order_items.sku_snapshot, order_items.name_snapshot FROM orders JOIN order_items ON order_items.order_id = orders.id WHERE orders.id = ? AND order_items.product_id = ?",
    )
    .bind(first.order_id)
    .bind(first.product_id)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(order.0, "draft");
    assert_eq!(order.1, 199_000);
    assert_eq!(order.2, 1);
    assert_eq!(order.3, "RUST-DEMO-001");
    assert_eq!(order.4, "Rust Demo Product");

    let foreign_key_violations: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM pragma_foreign_key_check")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(foreign_key_violations, 0);

    let untagged_products: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM (SELECT p.id FROM products p LEFT JOIN product_tags pt ON pt.product_id = p.id WHERE p.sku LIKE 'RUST-DEMO-%' GROUP BY p.id HAVING COUNT(pt.tag_id) != 3)",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap()
    ;
    assert_eq!(untagged_products, 0);

    let ledger_total: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(delta), 0) FROM inventory_movements WHERE warehouse_id = ? AND product_id = ?",
    )
    .bind(first.warehouse_id)
    .bind(first.product_id)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(ledger_total, second.opening_stock);
    app.close().await;
}

#[tokio::test]
async fn demo_seed_keeps_an_existing_draft_order_unchanged() {
    let app = common::TestApp::new().await;
    let first = seeder::seed_demo_data(&app.pool).await.unwrap();

    let (customer_id, warehouse_id, recipient, phone, address, city):
        (i64, i64, String, String, String, String) = sqlx::query_as(
            "SELECT customer_id, warehouse_id, recipient_name, phone, address_line, city FROM orders WHERE id = ?",
        )
        .bind(first.order_id)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let (other_product_id, sku, name, price): (i64, String, String, i64) =
        sqlx::query_as("SELECT id, sku, name, price_vnd FROM products WHERE sku = 'RUST-DEMO-002'")
            .fetch_one(&app.pool)
            .await
            .unwrap();

    // Model a user order with the same recipient and warehouse as the demo
    // order, but with a different line item and total.
    sqlx::query("DELETE FROM order_items WHERE order_id = ?")
        .bind(first.order_id)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO order_items(order_id, product_id, sku_snapshot, name_snapshot, unit_price_vnd, quantity) VALUES (?, ?, ?, ?, ?, 2)")
        .bind(first.order_id)
        .bind(other_product_id)
        .bind(&sku)
        .bind(&name)
        .bind(price)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE orders SET total_vnd = ? WHERE id = ?")
        .bind(price * 2)
        .bind(first.order_id)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM demo_seed_orders WHERE seed_key = 'catalog-demo-order-001'")
        .execute(&app.pool)
        .await
        .unwrap();

    let second = seeder::seed_demo_data(&app.pool).await.unwrap();

    assert_ne!(second.order_id, first.order_id);
    let preserved_order: (i64, i64, i64, i64, String, String, String, String) = sqlx::query_as(
        "SELECT o.customer_id, o.warehouse_id, o.total_vnd, i.quantity, o.recipient_name, o.phone, o.address_line, o.city FROM orders o JOIN order_items i ON i.order_id = o.id WHERE o.id = ? AND i.product_id = ?",
    )
    .bind(first.order_id)
    .bind(other_product_id)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(
        preserved_order,
        (
            customer_id,
            warehouse_id,
            price * 2,
            2,
            recipient,
            phone,
            address,
            city,
        )
    );

    let demo_item_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM order_items WHERE order_id = ? AND product_id = ?",
    )
    .bind(first.order_id)
    .bind(first.product_id)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(demo_item_count, 0);
    app.close().await;
}

async fn count(pool: &SqlitePool, table: &'static str) -> i64 {
    let query = format!("SELECT COUNT(*) FROM {table}");
    sqlx::query_scalar(sqlx::AssertSqlSafe(query))
        .fetch_one(pool)
        .await
        .unwrap()
}
