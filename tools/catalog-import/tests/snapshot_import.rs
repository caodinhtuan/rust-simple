use catalog_import::importer::{self, import_snapshot};
use sqlx::{
    Row, SqlitePool,
    postgres::{PgConnectOptions, PgPoolOptions},
    sqlite::SqlitePoolOptions,
};
use std::{
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};
use tempfile::NamedTempFile;

static SCHEMA_COUNTER: AtomicU64 = AtomicU64::new(0);

async fn source_snapshot(path: &Path) -> SqlitePool {
    let source = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(path)
                .create_if_missing(true)
                .foreign_keys(true),
        )
        .await
        .expect("open disposable SQLite snapshot");
    sqlx::migrate!("../../apps/catalog-api/migrations/v1")
        .run(&source)
        .await
        .expect("migrate disposable source");
    sqlx::query("INSERT INTO categories(name, description) VALUES ('Import category', 'snapshot')")
        .execute(&source)
        .await
        .unwrap();
    sqlx::query("INSERT INTO brands(name) VALUES ('Import brand')")
        .execute(&source)
        .await
        .unwrap();
    sqlx::query("INSERT INTO tags(name) VALUES ('Import tag')")
        .execute(&source)
        .await
        .unwrap();
    sqlx::query("INSERT INTO customers(email, full_name, status) VALUES ('import@example.test', 'Import customer', 'active')")
        .execute(&source).await.unwrap();
    sqlx::query("INSERT INTO warehouses(code, name, status) VALUES ('IMPORT-WH', 'Import warehouse', 'active')")
        .execute(&source).await.unwrap();
    sqlx::query("INSERT INTO products(category_id, brand_id, sku, name, price_vnd, status) VALUES (1, 1, 'IMPORT-1', 'Import product', 500, 'active')")
        .execute(&source).await.unwrap();
    sqlx::query("INSERT INTO customer_addresses(customer_id, recipient_name, phone, address_line, city) VALUES (1, 'Import customer', '0900000000', 'Import road', 'Da Nang')")
        .execute(&source).await.unwrap();
    sqlx::query("INSERT INTO product_tags(product_id, tag_id) VALUES (1, 1)")
        .execute(&source)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO inventory_balances(warehouse_id, product_id, quantity) VALUES (1, 1, 5)",
    )
    .execute(&source)
    .await
    .unwrap();
    sqlx::query("INSERT INTO orders(customer_id, warehouse_id, status, total_vnd, recipient_name, phone, address_line, city) VALUES (1, 1, 'draft', 1000, 'Import customer', '0900000000', 'Import road', 'Da Nang')")
        .execute(&source).await.unwrap();
    sqlx::query(
        "INSERT INTO demo_seed_orders(seed_key, order_id) VALUES ('catalog-demo-order-001', 1)",
    )
    .execute(&source)
    .await
    .unwrap();
    sqlx::query("INSERT INTO order_items(order_id, product_id, sku_snapshot, name_snapshot, unit_price_vnd, quantity) VALUES (1, 1, 'IMPORT-1', 'Import product', 500, 2)")
        .execute(&source).await.unwrap();
    sqlx::query("INSERT INTO inventory_movements(warehouse_id, product_id, kind, delta, idempotency_key) VALUES (1, 1, 'adjustment', 5, 'import-seed')")
        .execute(&source).await.unwrap();
    source
}

#[tokio::test]
#[ignore = "requires a disposable PostgreSQL database via CATALOG_V2_IMPORT_TEST_DATABASE_URL"]
async fn copies_all_relations_and_preserves_source_without_overwriting_target()
{
    let base_url = std::env::var("CATALOG_V2_IMPORT_TEST_DATABASE_URL")
        .expect("set CATALOG_V2_IMPORT_TEST_DATABASE_URL to a disposable PostgreSQL database URL");
    let snapshot = NamedTempFile::new().expect("create snapshot file");
    let source = source_snapshot(snapshot.path()).await;
    // Exercise both a full 250-row flush and the final partial batch.
    for index in 0..260 {
        sqlx::query("INSERT INTO categories(name) VALUES (?)")
            .bind(format!("Batch category {index}"))
            .execute(&source)
            .await
            .unwrap();
    }
    let source_before: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM inventory_movements")
            .fetch_one(&source)
            .await
            .unwrap();
    source.close().await;

    let (admin_url, _) =
        importer::parse_postgres_url(&base_url).expect("parse admin URL");
    let admin = PgPoolOptions::new()
        .max_connections(2)
        .connect(&admin_url)
        .await
        .expect("connect to disposable PostgreSQL database");
    let schema = format!(
        "catalog_import_{}_{}",
        std::process::id(),
        SCHEMA_COUNTER.fetch_add(1, Ordering::Relaxed)
    );
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
        .execute(&admin)
        .await
        .unwrap();
    let mut parsed_target =
        url::Url::parse(&base_url).expect("parse base target URL");
    let other_parameters = parsed_target
        .query_pairs()
        .filter(|(key, _)| key != "schema")
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect::<Vec<_>>();
    parsed_target.set_query(None);
    parsed_target
        .query_pairs_mut()
        .extend_pairs(other_parameters)
        .append_pair("schema", &schema);
    let target_url = parsed_target.to_string();

    let result = import_snapshot(snapshot.path(), &target_url)
        .await
        .expect("import snapshot");
    assert_eq!(result.total_rows, importer::TABLES.len() as u64 + 260);

    let (clean_target_url, target_schema) =
        importer::parse_postgres_url(&target_url)
            .expect("parse imported target URL");
    let target_options = clean_target_url
        .parse::<PgConnectOptions>()
        .expect("parse PostgreSQL options")
        .options([("search_path", target_schema.as_str())]);
    let target = PgPoolOptions::new()
        .max_connections(2)
        .connect_with(target_options)
        .await
        .expect("connect to imported schema");
    let imported_counts: (i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM products), (SELECT COUNT(*) FROM customer_addresses), (SELECT COUNT(*) FROM orders), (SELECT COUNT(*) FROM inventory_movements), (SELECT COUNT(*) FROM demo_seed_orders)",
    ).fetch_one(&target).await.unwrap();
    assert_eq!(imported_counts, (1, 1, 1, 1, 1));
    let imported_ids: (i64, i64, String, i64) = sqlx::query("SELECT o.id, o.customer_id, oi.sku_snapshot, b.quantity FROM orders o JOIN order_items oi ON oi.order_id = o.id JOIN inventory_balances b ON b.warehouse_id = o.warehouse_id AND b.product_id = oi.product_id")
        .fetch_one(&target).await.map(|row| (row.get("id"), row.get("customer_id"), row.get("sku_snapshot"), row.get("quantity"))).unwrap();
    assert_eq!(imported_ids, (1, 1, "IMPORT-1".to_owned(), 5));
    let next_category_id: i64 = sqlx::query_scalar(
        "INSERT INTO categories(name) VALUES ('After import') RETURNING id",
    )
    .fetch_one(&target)
    .await
    .expect("use the category sequence after import");
    assert_eq!(
        next_category_id, 262,
        "identity sequence must advance past imported IDs"
    );

    assert!(
        import_snapshot(snapshot.path(), &target_url).await.is_err(),
        "second import must reject a non-empty target"
    );
    let target_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM products")
        .fetch_one(&target)
        .await
        .unwrap();
    assert_eq!(
        target_count, 1,
        "failed second import must preserve imported rows"
    );
    target.close().await;
    let drop_schema = format!("DROP SCHEMA {schema} CASCADE");
    sqlx::query(sqlx::AssertSqlSafe(drop_schema))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;

    let source_after = source_snapshot_read_count(snapshot.path()).await;
    assert_eq!(
        source_after, source_before,
        "the source snapshot must remain unchanged"
    );
}

#[tokio::test]
#[ignore = "requires a disposable PostgreSQL database via CATALOG_V2_IMPORT_TEST_DATABASE_URL"]
async fn failed_import_rolls_back_rows_written_before_the_failure() {
    let base_url = std::env::var("CATALOG_V2_IMPORT_TEST_DATABASE_URL")
        .expect("set CATALOG_V2_IMPORT_TEST_DATABASE_URL to a disposable PostgreSQL database URL");
    let snapshot = NamedTempFile::new().expect("create snapshot file");
    let source = source_snapshot(snapshot.path()).await;
    source.close().await;

    let (admin_url, _) =
        importer::parse_postgres_url(&base_url).expect("parse admin URL");
    let admin = PgPoolOptions::new()
        .max_connections(2)
        .connect(&admin_url)
        .await
        .expect("connect to disposable PostgreSQL database");
    let schema = format!(
        "catalog_import_{}_{}",
        std::process::id(),
        SCHEMA_COUNTER.fetch_add(1, Ordering::Relaxed)
    );
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
        .execute(&admin)
        .await
        .unwrap();
    let target_url = target_url_with_schema(&base_url, &schema);
    let (clean_target_url, target_schema) =
        importer::parse_postgres_url(&target_url)
            .expect("parse isolated target URL");
    let target_options = clean_target_url
        .parse::<PgConnectOptions>()
        .expect("parse PostgreSQL options")
        .options([("search_path", target_schema.as_str())]);
    let target = PgPoolOptions::new()
        .max_connections(2)
        .connect_with(target_options)
        .await
        .expect("connect to isolated schema");
    sqlx::migrate!("../../apps/catalog-api/migrations/v2")
        .run(&target)
        .await
        .expect("migrate isolated schema");
    let reject_product = format!(
        "CREATE FUNCTION \"{schema}\".reject_imported_product() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'injected import failure'; END; $$"
    );
    sqlx::query(sqlx::AssertSqlSafe(reject_product))
        .execute(&target)
        .await
        .unwrap();
    let product_trigger = format!(
        "CREATE TRIGGER reject_imported_product BEFORE INSERT ON \"{schema}\".products FOR EACH ROW EXECUTE FUNCTION \"{schema}\".reject_imported_product()"
    );
    sqlx::query(sqlx::AssertSqlSafe(product_trigger))
        .execute(&target)
        .await
        .unwrap();

    assert!(import_snapshot(snapshot.path(), &target_url).await.is_err());
    let rolled_back_counts: (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM categories), (SELECT COUNT(*) FROM brands), (SELECT COUNT(*) FROM customers)",
    )
    .fetch_one(&target)
    .await
    .expect("verify earlier table inserts rolled back");
    assert_eq!(rolled_back_counts, (0, 0, 0));

    target.close().await;
    let drop_schema = format!("DROP SCHEMA {schema} CASCADE");
    sqlx::query(sqlx::AssertSqlSafe(drop_schema))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
}

fn target_url_with_schema(base_url: &str, schema: &str) -> String {
    let mut parsed = url::Url::parse(base_url).expect("parse PostgreSQL URL");
    let other_parameters = parsed
        .query_pairs()
        .filter(|(key, _)| key != "schema")
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect::<Vec<_>>();
    parsed.set_query(None);
    parsed
        .query_pairs_mut()
        .extend_pairs(other_parameters)
        .append_pair("schema", schema);
    parsed.to_string()
}

async fn source_snapshot_read_count(path: &Path) -> i64 {
    let source = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(path)
                .read_only(true),
        )
        .await
        .expect("reopen read-only snapshot");
    let count = sqlx::query_scalar("SELECT COUNT(*) FROM inventory_movements")
        .fetch_one(&source)
        .await
        .unwrap();
    source.close().await;
    count
}
