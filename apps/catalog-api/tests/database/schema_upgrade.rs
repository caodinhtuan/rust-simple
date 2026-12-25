use catalog_api::db;
use tempfile::tempdir;

#[tokio::test]
async fn old_catalog_database_upgrades_to_twelve_tables_without_losing_rows() {
    let directory = tempdir().unwrap();
    let pool = db::connect(&directory.path().join("upgrade.db"))
        .await
        .unwrap();
    let migrator = db::migrator();
    for migration in migrator.iter().filter(|migration| migration.version <= 2)
    {
        sqlx::raw_sql(migration.sql.clone())
            .execute(&pool)
            .await
            .unwrap();
    }
    let category_id: i64 = sqlx::query_scalar(
        "INSERT INTO categories(name) VALUES ('Legacy') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let product_id: i64 = sqlx::query_scalar("INSERT INTO products(category_id, sku, name, price_vnd, status) VALUES (?, 'OLD-001', 'Legacy product', 321, 'active') RETURNING id")
        .bind(category_id).fetch_one(&pool).await.unwrap();

    sqlx::raw_sql("CREATE TABLE _sqlx_migrations (version BIGINT PRIMARY KEY, description TEXT NOT NULL, installed_on TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP, success BOOLEAN NOT NULL, checksum BLOB NOT NULL, execution_time BIGINT NOT NULL)")
        .execute(&pool).await.unwrap();
    for migration in migrator.iter().filter(|migration| migration.version <= 2)
    {
        sqlx::query("INSERT INTO _sqlx_migrations(version, description, success, checksum, execution_time) VALUES (?, ?, 1, ?, 0)")
            .bind(migration.version).bind(migration.description.as_ref()).bind(migration.checksum.as_ref())
            .execute(&pool).await.unwrap();
    }
    db::migrate(&pool).await.unwrap();
    db::migrate(&pool).await.unwrap();

    let preserved: (i64, String, String, i64) = sqlx::query_as(
        "SELECT id, sku, name, price_vnd FROM products WHERE id = ?",
    )
    .bind(product_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        preserved,
        (product_id, "OLD-001".into(), "Legacy product".into(), 321)
    );
    let table_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('categories','products','brands','tags','product_tags','customers','customer_addresses','warehouses','inventory_balances','orders','order_items','inventory_movements')")
        .fetch_one(&pool).await.unwrap();
    assert_eq!(table_count, 12);
    let foreign_key_errors: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM pragma_foreign_key_check")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(foreign_key_errors, 0);
    let brand_id: Option<i64> =
        sqlx::query_scalar("SELECT brand_id FROM products WHERE id = ?")
            .bind(product_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(brand_id, None);
    let (_, _, _, balance_plan): (i64, i64, i64, String) = sqlx::query_as("EXPLAIN QUERY PLAN SELECT quantity FROM inventory_balances WHERE warehouse_id = ? AND product_id = ?")
        .bind(1_i64).bind(1_i64).fetch_one(&pool).await.unwrap();
    assert!(
        balance_plan.contains("SEARCH inventory_balances"),
        "{balance_plan}"
    );
    let (_, _, _, item_plan): (i64, i64, i64, String) = sqlx::query_as("EXPLAIN QUERY PLAN SELECT product_id FROM order_items WHERE order_id = ? ORDER BY product_id")
        .bind(1_i64).fetch_one(&pool).await.unwrap();
    assert!(item_plan.contains("SEARCH order_items"), "{item_plan}");
    pool.close().await;
}
