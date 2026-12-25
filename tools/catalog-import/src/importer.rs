use futures_util::TryStreamExt;
use sqlx::{
    QueryBuilder, Row, SqlitePool,
    postgres::{PgConnectOptions, PgPoolOptions},
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};
use std::{error::Error, path::Path};
use url::Url;

pub const TABLES: &[&str] = &[
    "categories",
    "brands",
    "tags",
    "customers",
    "warehouses",
    "products",
    "customer_addresses",
    "product_tags",
    "inventory_balances",
    "orders",
    "demo_seed_orders",
    "order_items",
    "inventory_movements",
];

const IMPORT_BATCH_SIZE: usize = 250;

const REQUIRED_SOURCE_TABLES: &[&str] = &[
    "categories",
    "brands",
    "tags",
    "customers",
    "warehouses",
    "products",
    "customer_addresses",
    "product_tags",
    "inventory_balances",
    "orders",
    "order_items",
    "inventory_movements",
];

const IDENTITY_TABLES: &[&str] = &[
    "categories",
    "brands",
    "tags",
    "customers",
    "warehouses",
    "products",
    "customer_addresses",
    "orders",
    "inventory_movements",
];

#[derive(Debug, PartialEq, Eq)]
pub struct ImportResult {
    pub total_rows: u64,
}

pub async fn import_snapshot(
    snapshot_path: &Path,
    database_url: &str,
) -> Result<ImportResult, Box<dyn Error>> {
    if !snapshot_path.is_file() {
        return Err(format!(
            "SQLite snapshot does not exist: {}",
            snapshot_path.display()
        )
        .into());
    }
    let source_options = SqliteConnectOptions::new()
        .filename(snapshot_path)
        .read_only(true)
        .foreign_keys(true);
    let source = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(source_options)
        .await?;
    validate_sqlite_source(&source).await?;

    let (target_url, schema) = parse_postgres_url(database_url)?;
    let pg_options = target_url
        .parse::<PgConnectOptions>()?
        .options([("search_path", schema.as_str())]);
    let target = PgPoolOptions::new()
        .max_connections(2)
        .connect_with(pg_options)
        .await?;
    if pg_schema_contains_data(&target, &schema).await? {
        return Err(
            "PostgreSQL target contains records; import refuses to merge or overwrite data".into(),
        );
    }
    let migrator: sqlx::migrate::Migrator =
        sqlx::migrate!("../../apps/catalog-api/migrations/v2");
    migrator.run(&target).await?;

    let mut transaction = target.begin().await?;
    let lock_list = TABLES.join(", ");
    let lock_statement =
        format!("LOCK TABLE {lock_list} IN ACCESS EXCLUSIVE MODE");
    sqlx::query(sqlx::AssertSqlSafe(lock_statement))
        .execute(&mut *transaction)
        .await?;
    if pg_target_has_data(&mut transaction).await? {
        return Err(
            "PostgreSQL target contains records; import refuses to merge or overwrite data".into(),
        );
    }

    let mut total_rows = 0;
    import_categories(&source, &mut transaction, &mut total_rows).await?;
    import_brands(&source, &mut transaction, &mut total_rows).await?;
    import_tags(&source, &mut transaction, &mut total_rows).await?;
    import_customers(&source, &mut transaction, &mut total_rows).await?;
    import_warehouses(&source, &mut transaction, &mut total_rows).await?;
    import_products(&source, &mut transaction, &mut total_rows).await?;
    import_addresses(&source, &mut transaction, &mut total_rows).await?;
    import_product_tags(&source, &mut transaction, &mut total_rows).await?;
    import_balances(&source, &mut transaction, &mut total_rows).await?;
    import_orders(&source, &mut transaction, &mut total_rows).await?;
    import_demo_seed_orders(&source, &mut transaction, &mut total_rows).await?;
    import_order_items(&source, &mut transaction, &mut total_rows).await?;
    import_movements(&source, &mut transaction, &mut total_rows).await?;

    reset_identity_sequences(&mut transaction).await?;
    validate_postgres_target(&mut transaction, &source, total_rows).await?;
    transaction.commit().await?;
    source.close().await;
    target.close().await;
    Ok(ImportResult { total_rows })
}

pub fn parse_postgres_url(
    database_url: &str,
) -> Result<(String, String), Box<dyn Error>> {
    let mut parsed = Url::parse(database_url)?;
    if !matches!(parsed.scheme(), "postgres" | "postgresql")
        || parsed.host_str().is_none()
    {
        return Err("target URL must use postgres:// or postgresql://".into());
    }
    let schemas = parsed
        .query_pairs()
        .filter(|(key, _)| key == "schema")
        .map(|(_, value)| value.into_owned())
        .collect::<Vec<_>>();
    if schemas.len() > 1 {
        return Err(
            "target URL must contain at most one schema parameter".into()
        );
    }
    let schema = schemas
        .first()
        .cloned()
        .unwrap_or_else(|| "public".to_owned());
    if !valid_schema(&schema) {
        return Err(
            "target schema must be a simple PostgreSQL identifier".into()
        );
    }
    if !schemas.is_empty() {
        let other_parameters = parsed
            .query_pairs()
            .filter(|(key, _)| key != "schema")
            .map(|(key, value)| (key.into_owned(), value.into_owned()))
            .collect::<Vec<_>>();
        parsed.set_query(None);
        if !other_parameters.is_empty() {
            parsed.query_pairs_mut().extend_pairs(other_parameters);
        }
    }
    Ok((parsed.to_string(), schema))
}

fn valid_schema(schema: &str) -> bool {
    let mut characters = schema.chars();
    characters.next().is_some_and(|character| {
        character == '_' || character.is_ascii_lowercase()
    }) && characters.all(|character| {
        character == '_'
            || character.is_ascii_lowercase()
            || character.is_ascii_digit()
    })
}

async fn validate_sqlite_source(
    source: &SqlitePool,
) -> Result<(), Box<dyn Error>> {
    let integrity: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(source)
        .await?;
    if integrity != "ok" {
        return Err(format!(
            "SQLite snapshot integrity check failed: {integrity}"
        )
        .into());
    }
    let foreign_key_errors = sqlx::query("PRAGMA foreign_key_check")
        .fetch_all(source)
        .await?;
    if !foreign_key_errors.is_empty() {
        return Err(format!(
            "SQLite snapshot has {} foreign-key violation(s)",
            foreign_key_errors.len()
        )
        .into());
    }
    for table in REQUIRED_SOURCE_TABLES {
        let sql = format!(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = '{table}'"
        );
        let exists: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
            .fetch_one(source)
            .await?;
        if exists != 1 {
            return Err(format!(
                "SQLite snapshot is missing required table {table}"
            )
            .into());
        }
    }
    Ok(())
}

async fn pg_target_has_data(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
) -> Result<bool, sqlx::Error> {
    for table in TABLES {
        let sql = format!("SELECT EXISTS(SELECT 1 FROM {table})");
        let has_rows: bool = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
            .fetch_one(&mut **transaction)
            .await?;
        if has_rows {
            return Ok(true);
        }
    }
    Ok(false)
}

async fn pg_schema_contains_data(
    pool: &sqlx::PgPool,
    schema: &str,
) -> Result<bool, sqlx::Error> {
    for table in TABLES {
        let relation = format!("\"{schema}\".\"{table}\"");
        let exists: Option<String> =
            sqlx::query_scalar("SELECT to_regclass($1)::text")
                .bind(&relation)
                .fetch_one(pool)
                .await?;
        if exists.is_some() {
            let sql = format!(
                "SELECT EXISTS(SELECT 1 FROM \"{schema}\".\"{table}\")"
            );
            let has_rows: bool = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
                .fetch_one(pool)
                .await?;
            if has_rows {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

async fn source_count(
    source: &SqlitePool,
    table: &'static str,
) -> Result<u64, sqlx::Error> {
    if table == "demo_seed_orders"
        && !source_table_exists(source, table).await?
    {
        return Ok(0);
    }
    let sql = format!("SELECT COUNT(*) FROM {table}");
    let count: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_one(source)
        .await?;
    Ok(count as u64)
}

async fn source_table_exists(
    source: &SqlitePool,
    table: &str,
) -> Result<bool, sqlx::Error> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?)",
    )
    .bind(table)
    .fetch_one(source)
    .await?;
    Ok(exists)
}

macro_rules! flush_import_batch {
    ($transaction:expr, $count:expr, $insert:literal, $batch:expr, $query:ident, $bound_row:ident, $bindings:block) => {{
        if !$batch.is_empty() {
            let mut query = QueryBuilder::<sqlx::Postgres>::new($insert);
            query
                .push_values($batch.iter(), |mut $query, $bound_row| $bindings);
            query.build().execute(&mut **$transaction).await?;
            *$count += $batch.len() as u64;
        }
    }};
}

macro_rules! copy_table {
    ($source:expr, $transaction:expr, $count:expr, $select:literal, $insert:literal, $row:ident, $mapping:block, $query:ident, $bound_row:ident, $bindings:block) => {{
        let mut rows = sqlx::query($select).fetch($source);
        let mut batch = Vec::with_capacity(IMPORT_BATCH_SIZE);
        while let Some(source_row) = rows.try_next().await? {
            batch.push({
                let $row = source_row;
                $mapping
            });
            if batch.len() == IMPORT_BATCH_SIZE {
                flush_import_batch!(
                    $transaction,
                    $count,
                    $insert,
                    &batch,
                    $query,
                    $bound_row,
                    $bindings
                );
                batch.clear();
            }
        }
        flush_import_batch!(
            $transaction,
            $count,
            $insert,
            &batch,
            $query,
            $bound_row,
            $bindings
        );
    }};
}

/// Copy typed columns without repeating tuple offsets in extraction and binding.
macro_rules! copy_columns {
    ($source:expr, $transaction:expr, $count:expr, $select:literal, $insert:literal,
     { $($column:ident: $kind:ty),+ $(,)? }) => {{
        struct ImportRow { $($column: $kind),+ }
        copy_table!(
            $source, $transaction, $count, $select, $insert,
            row, { ImportRow { $($column: row.try_get::<$kind, _>(stringify!($column))?),+ } },
            query, row, { $(query.push_bind(&row.$column);)+ }
        );
    }};
}

async fn import_categories(
    source: &SqlitePool,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    count: &mut u64,
) -> Result<(), sqlx::Error> {
    copy_table!(
        source,
        tx,
        count,
        "SELECT id, name, description, created_at, updated_at FROM categories ORDER BY id",
        "INSERT INTO categories(id, name, description, created_at, updated_at) ",
        row,
        {
            (
                row.try_get::<i64, _>("id")?,
                row.try_get::<String, _>("name")?,
                row.try_get::<Option<String>, _>("description")?,
                row.try_get::<String, _>("created_at")?,
                row.try_get::<String, _>("updated_at")?,
            )
        },
        query,
        row,
        {
            query
                .push_bind(row.0)
                .push_bind(&row.1)
                .push_bind(&row.2)
                .push_bind(&row.3)
                .push_bind(&row.4);
        }
    );
    Ok(())
}

async fn import_brands(
    source: &SqlitePool,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    count: &mut u64,
) -> Result<(), sqlx::Error> {
    copy_columns!(
        source,
        tx,
        count,
        "SELECT id, name, created_at, updated_at FROM brands ORDER BY id",
        "INSERT INTO brands(id, name, created_at, updated_at) ",
        { id: i64, name: String, created_at: String, updated_at: String }
    );
    Ok(())
}

async fn import_tags(
    source: &SqlitePool,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    count: &mut u64,
) -> Result<(), sqlx::Error> {
    copy_columns!(
        source,
        tx,
        count,
        "SELECT id, name, created_at, updated_at FROM tags ORDER BY id",
        "INSERT INTO tags(id, name, created_at, updated_at) ",
        { id: i64, name: String, created_at: String, updated_at: String }
    );
    Ok(())
}

async fn import_customers(
    source: &SqlitePool,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    count: &mut u64,
) -> Result<(), sqlx::Error> {
    copy_columns!(
        source,
        tx,
        count,
        "SELECT id, email, full_name, status, created_at, updated_at FROM customers ORDER BY id",
        "INSERT INTO customers(id, email, full_name, status, created_at, updated_at) ",
        { id: i64, email: String, full_name: String, status: String, created_at: String, updated_at: String }
    );
    Ok(())
}

async fn import_warehouses(
    source: &SqlitePool,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    count: &mut u64,
) -> Result<(), sqlx::Error> {
    copy_columns!(
        source,
        tx,
        count,
        "SELECT id, code, name, status, created_at, updated_at FROM warehouses ORDER BY id",
        "INSERT INTO warehouses(id, code, name, status, created_at, updated_at) ",
        { id: i64, code: String, name: String, status: String, created_at: String, updated_at: String }
    );
    Ok(())
}

async fn import_products(
    source: &SqlitePool,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    count: &mut u64,
) -> Result<(), sqlx::Error> {
    copy_table!(
        source,
        tx,
        count,
        "SELECT id, category_id, brand_id, sku, name, price_vnd, status, created_at, updated_at FROM products ORDER BY id",
        "INSERT INTO products(id, category_id, brand_id, sku, name, price_vnd, status, created_at, updated_at) ",
        row,
        {
            (
                row.try_get::<i64, _>("id")?,
                row.try_get::<i64, _>("category_id")?,
                row.try_get::<Option<i64>, _>("brand_id")?,
                row.try_get::<String, _>("sku")?,
                row.try_get::<String, _>("name")?,
                row.try_get::<i64, _>("price_vnd")?,
                row.try_get::<String, _>("status")?,
                row.try_get::<String, _>("created_at")?,
                row.try_get::<String, _>("updated_at")?,
            )
        },
        query,
        row,
        {
            query
                .push_bind(row.0)
                .push_bind(row.1)
                .push_bind(row.2)
                .push_bind(&row.3)
                .push_bind(&row.4)
                .push_bind(row.5)
                .push_bind(&row.6)
                .push_bind(&row.7)
                .push_bind(&row.8);
        }
    );
    Ok(())
}

async fn import_addresses(
    source: &SqlitePool,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    count: &mut u64,
) -> Result<(), sqlx::Error> {
    copy_columns!(
        source,
        tx,
        count,
        "SELECT id, customer_id, recipient_name, phone, address_line, city, created_at, updated_at FROM customer_addresses ORDER BY id",
        "INSERT INTO customer_addresses(id, customer_id, recipient_name, phone, address_line, city, created_at, updated_at) ",
        { id: i64, customer_id: i64, recipient_name: String, phone: String, address_line: String, city: String, created_at: String, updated_at: String }
    );
    Ok(())
}

async fn import_product_tags(
    source: &SqlitePool,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    count: &mut u64,
) -> Result<(), sqlx::Error> {
    copy_table!(
        source,
        tx,
        count,
        "SELECT product_id, tag_id, created_at FROM product_tags ORDER BY product_id, tag_id",
        "INSERT INTO product_tags(product_id, tag_id, created_at) ",
        row,
        {
            (
                row.try_get::<i64, _>("product_id")?,
                row.try_get::<i64, _>("tag_id")?,
                row.try_get::<String, _>("created_at")?,
            )
        },
        query,
        row,
        {
            query
                .push_bind(row.0)
                .push_bind(row.1)
                .push_bind(&row.2)
                .push_unseparated("::timestamptz");
        }
    );
    Ok(())
}

async fn import_balances(
    source: &SqlitePool,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    count: &mut u64,
) -> Result<(), sqlx::Error> {
    copy_table!(
        source,
        tx,
        count,
        "SELECT warehouse_id, product_id, quantity, updated_at FROM inventory_balances ORDER BY warehouse_id, product_id",
        "INSERT INTO inventory_balances(warehouse_id, product_id, quantity, updated_at) ",
        row,
        {
            (
                row.try_get::<i64, _>("warehouse_id")?,
                row.try_get::<i64, _>("product_id")?,
                row.try_get::<i64, _>("quantity")?,
                row.try_get::<String, _>("updated_at")?,
            )
        },
        query,
        row,
        {
            query
                .push_bind(row.0)
                .push_bind(row.1)
                .push_bind(row.2)
                .push_bind(&row.3);
        }
    );
    Ok(())
}

async fn import_orders(
    source: &SqlitePool,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    count: &mut u64,
) -> Result<(), sqlx::Error> {
    copy_columns!(
        source,
        tx,
        count,
        "SELECT id, customer_id, warehouse_id, status, total_vnd, recipient_name, phone, address_line, city, created_at, updated_at FROM orders ORDER BY id",
        "INSERT INTO orders(id, customer_id, warehouse_id, status, total_vnd, recipient_name, phone, address_line, city, created_at, updated_at) ",
        { id: i64, customer_id: i64, warehouse_id: i64, status: String, total_vnd: i64, recipient_name: String, phone: String, address_line: String, city: String, created_at: String, updated_at: String }
    );
    Ok(())
}

async fn import_demo_seed_orders(
    source: &SqlitePool,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    count: &mut u64,
) -> Result<(), sqlx::Error> {
    // Older valid snapshots predate this internal idempotency table.
    if !source_table_exists(source, "demo_seed_orders").await? {
        return Ok(());
    }
    copy_table!(
        source,
        tx,
        count,
        "SELECT seed_key, order_id FROM demo_seed_orders ORDER BY seed_key",
        "INSERT INTO demo_seed_orders(seed_key, order_id) ",
        row,
        {
            (
                row.try_get::<String, _>("seed_key")?,
                row.try_get::<i64, _>("order_id")?,
            )
        },
        query,
        row,
        {
            query.push_bind(&row.0).push_bind(row.1);
        }
    );
    Ok(())
}

async fn import_order_items(
    source: &SqlitePool,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    count: &mut u64,
) -> Result<(), sqlx::Error> {
    copy_table!(
        source,
        tx,
        count,
        "SELECT order_id, product_id, sku_snapshot, name_snapshot, unit_price_vnd, quantity, created_at FROM order_items ORDER BY order_id, product_id",
        "INSERT INTO order_items(order_id, product_id, sku_snapshot, name_snapshot, unit_price_vnd, quantity, created_at) ",
        row,
        {
            (
                row.try_get::<i64, _>("order_id")?,
                row.try_get::<i64, _>("product_id")?,
                row.try_get::<String, _>("sku_snapshot")?,
                row.try_get::<String, _>("name_snapshot")?,
                row.try_get::<i64, _>("unit_price_vnd")?,
                row.try_get::<i64, _>("quantity")?,
                row.try_get::<String, _>("created_at")?,
            )
        },
        query,
        row,
        {
            query
                .push_bind(row.0)
                .push_bind(row.1)
                .push_bind(&row.2)
                .push_bind(&row.3)
                .push_bind(row.4)
                .push_bind(row.5)
                .push_bind(&row.6);
        }
    );
    Ok(())
}

async fn import_movements(
    source: &SqlitePool,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    count: &mut u64,
) -> Result<(), sqlx::Error> {
    copy_table!(
        source,
        tx,
        count,
        "SELECT id, warehouse_id, product_id, order_id, kind, delta, idempotency_key, created_at FROM inventory_movements ORDER BY id",
        "INSERT INTO inventory_movements(id, warehouse_id, product_id, order_id, kind, delta, idempotency_key, created_at) ",
        row,
        {
            (
                row.try_get::<i64, _>("id")?,
                row.try_get::<i64, _>("warehouse_id")?,
                row.try_get::<i64, _>("product_id")?,
                row.try_get::<Option<i64>, _>("order_id")?,
                row.try_get::<String, _>("kind")?,
                row.try_get::<i64, _>("delta")?,
                row.try_get::<Option<String>, _>("idempotency_key")?,
                row.try_get::<String, _>("created_at")?,
            )
        },
        query,
        row,
        {
            query
                .push_bind(row.0)
                .push_bind(row.1)
                .push_bind(row.2)
                .push_bind(row.3)
                .push_bind(&row.4)
                .push_bind(row.5)
                .push_bind(&row.6)
                .push_bind(&row.7);
        }
    );
    Ok(())
}

async fn reset_identity_sequences(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
) -> Result<(), sqlx::Error> {
    for table in IDENTITY_TABLES {
        let statement = format!(
            "SELECT setval(pg_get_serial_sequence('{table}', 'id'), COALESCE(MAX(id), 1), MAX(id) IS NOT NULL) FROM {table}"
        );
        sqlx::query(sqlx::AssertSqlSafe(statement))
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

async fn validate_postgres_target(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    source: &SqlitePool,
    imported_rows: u64,
) -> Result<(), Box<dyn Error>> {
    let expected_rows = sum_source_counts(source).await?;
    if imported_rows != expected_rows {
        return Err(format!(
            "imported row count mismatch: expected {expected_rows}, inserted {imported_rows}"
        )
        .into());
    }
    for table in TABLES {
        let sql = format!("SELECT COUNT(*) FROM {table}");
        let target_count: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
            .fetch_one(&mut **tx)
            .await?;
        let source_count = source_count(source, table).await?;
        if target_count as u64 != source_count {
            return Err(format!(
                "row count mismatch for {table}: source {source_count}, target {target_count}"
            )
            .into());
        }
    }
    let bad_inventory: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM inventory_balances b LEFT JOIN (SELECT warehouse_id, product_id, SUM(delta) AS total_delta FROM \
        inventory_movements GROUP BY warehouse_id, product_id) m USING (warehouse_id, product_id) WHERE b.quantity <> COALESCE(m.total_delta, 0)")
        .fetch_one(&mut **tx).await?;
    if bad_inventory != 0 {
        return Err(format!(
            "{bad_inventory} inventory balance(s) do not reconcile with movement history"
        )
        .into());
    }
    let bad_orders: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM orders o LEFT JOIN (SELECT order_id, SUM(unit_price_vnd::numeric * quantity::numeric) AS total FROM order_items \
        GROUP BY order_id) i ON i.order_id = o.id WHERE o.total_vnd::numeric <> COALESCE(i.total, 0)")
        .fetch_one(&mut **tx).await?;
    if bad_orders != 0 {
        return Err(format!(
            "{bad_orders} order total(s) do not match their item snapshots"
        )
        .into());
    }
    Ok(())
}

async fn sum_source_counts(source: &SqlitePool) -> Result<u64, sqlx::Error> {
    let mut total = 0;
    for table in TABLES {
        total += source_count(source, table).await?;
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::{parse_postgres_url, source_count, valid_schema};
    use sqlx::sqlite::SqlitePoolOptions;

    #[tokio::test]
    async fn legacy_snapshot_without_demo_seed_metadata_has_zero_optional_rows()
    {
        let source = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("create in-memory SQLite database");

        assert_eq!(source_count(&source, "demo_seed_orders").await.unwrap(), 0);
        source.close().await;
    }

    #[test]
    fn parses_schema_query_for_postgres_search_path_without_leaking_other_parameters()
     {
        let (url, schema) = parse_postgres_url(
            "postgresql://user@localhost/catalog?schema=tenant_1&sslmode=disable",
        )
        .unwrap();
        assert_eq!(schema, "tenant_1");
        assert!(url.contains("sslmode=disable"));
        assert!(!url.contains("schema="));
    }

    #[test]
    fn rejects_unsafe_schema_names_and_non_postgres_targets() {
        assert!(!valid_schema("x; DROP SCHEMA public"));
        assert!(!valid_schema("MixedCase"));
        assert!(parse_postgres_url("sqlite://catalog.db").is_err());
        assert!(
            parse_postgres_url(
                "postgresql://user@localhost/catalog?schema=a&schema=b"
            )
            .is_err()
        );
    }
}
