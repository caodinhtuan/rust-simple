use catalog_api::db;
use sqlx::error::ErrorKind;
#[tokio::test]
async fn database_connection_works() {
    let directory = tempfile::tempdir().expect("temp directory");
    let pool = db::connect(&directory.path().join("test.db"))
        .await
        .expect("connect");
    let value: i64 = sqlx::query_scalar("SELECT 1")
        .fetch_one(&pool)
        .await
        .expect("query");
    assert_eq!(value, 1);
    pool.close().await;
}

#[tokio::test]
async fn migrations_create_catalog_tables() {
    let directory = tempfile::tempdir().expect("temp directory");
    let pool = db::connect(&directory.path().join("test.db"))
        .await
        .expect("connect");
    db::migrate(&pool).await.expect("migrate");

    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name IN ('categories', 'products') ORDER BY name",
    )
        .fetch_all(&pool)
        .await
        .expect("read schema");

    assert_eq!(tables, vec!["categories".to_owned(), "products".to_owned()]);
    pool.close().await;
}

async fn ready_database() -> (tempfile::TempDir, sqlx::SqlitePool) {
    let directory = tempfile::tempdir().expect("temp directory");
    let pool = db::connect(&directory.path().join("test.db"))
        .await
        .expect("connect");
    db::migrate(&pool).await.expect("migrate");
    (directory, pool)
}

#[tokio::test]
async fn database_enforces_constraints() {
    let (_directory, pool) = ready_database().await;
    let category_id = sqlx::query("INSERT INTO categories(name) VALUES (?)")
        .bind("Laptop")
        .execute(&pool)
        .await
        .expect("insert category")
        .last_insert_rowid();

    let duplicate = sqlx::query("INSERT INTO categories(name) VALUES (?)")
        .bind("Laptop")
        .execute(&pool)
        .await
        .expect_err("duplicate name");
    assert_eq!(
        duplicate.as_database_error().expect("DB error").kind(),
        ErrorKind::UniqueViolation
    );

    let missing_category = sqlx::query(
        "INSERT INTO products(category_id, sku, name, price_vnd, status) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(category_id + 1000)
    .bind("RUST-001")
    .bind("Rust laptop")
    .bind(100_i64)
    .bind("active")
    .execute(&pool)
    .await
    .expect_err("FK must reject orphan product");
    assert_eq!(
        missing_category
            .as_database_error()
            .expect("DB error")
            .kind(),
        ErrorKind::ForeignKeyViolation
    );

    for (sku, price, status) in [
        ("rust-001", 100_i64, "active"),
        ("BAD SKU", 100, "active"),
        ("RUST-001", -1, "active"),
        ("RUST-001", 100, "draft"),
    ] {
        let error = sqlx::query(
            "INSERT INTO products(category_id, sku, name, price_vnd, status) VALUES (?, ?, ?, ?, ?)",
        )
            .bind(category_id).bind(sku).bind("Rust laptop").bind(price).bind(status)
            .execute(&pool).await.expect_err("CHECK must reject invalid row");
        assert_eq!(
            error.as_database_error().expect("DB error").kind(),
            ErrorKind::CheckViolation
        );
    }

    sqlx::query(
        "INSERT INTO products(category_id, sku, name, price_vnd, status) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(category_id)
    .bind("RUST-001")
    .bind("Rust laptop")
    .bind(100_i64)
    .bind("active")
    .execute(&pool)
    .await
    .expect("valid product");
    let delete_error = sqlx::query("DELETE FROM categories WHERE id = ?")
        .bind(category_id)
        .execute(&pool)
        .await
        .expect_err("category still has product");
    let delete_code =
        delete_error.as_database_error().expect("DB error").code();
    assert!(matches!(delete_code.as_deref(), Some("787" | "1811")));
    pool.close().await;
}

#[tokio::test]
async fn pool_connections_keep_expected_pragmas() {
    let (_directory, pool) = ready_database().await;
    // Giữ connection đầu để lần acquire sau không dùng lại cùng connection đó.
    let mut first = pool.acquire().await.expect("first connection");
    let mut second = pool.acquire().await.expect("second connection");
    for connection in [&mut first, &mut second] {
        let foreign_keys: i64 = sqlx::query_scalar("PRAGMA foreign_keys")
            .fetch_one(&mut **connection)
            .await
            .expect("foreign_keys");
        let timeout: i64 = sqlx::query_scalar("PRAGMA busy_timeout")
            .fetch_one(&mut **connection)
            .await
            .expect("busy_timeout");
        let journal: String = sqlx::query_scalar("PRAGMA journal_mode")
            .fetch_one(&mut **connection)
            .await
            .expect("journal_mode");
        assert_eq!(foreign_keys, 1);
        assert_eq!(timeout, 5000);
        assert_eq!(journal.to_ascii_lowercase(), "wal");
    }
    drop(first);
    drop(second);
    pool.close().await;
}

#[tokio::test]
async fn migrations_are_repeatable_and_data_survives_reopen() {
    let directory = tempfile::tempdir().expect("temp directory");
    let path = directory.path().join("test.db");
    let pool = db::connect(&path).await.expect("connect");
    db::migrate(&pool).await.expect("migrate");
    let identifier = sqlx::query("INSERT INTO categories(name) VALUES (?)")
        .bind("Persistent")
        .execute(&pool)
        .await
        .expect("insert")
        .last_insert_rowid();
    db::migrate(&pool)
        .await
        .expect("rerun without dropping data");
    pool.close().await;

    let reopened = db::connect(&path).await.expect("reopen");
    db::migrate(&reopened).await.expect("rerun after reopen");
    let name: String =
        sqlx::query_scalar("SELECT name FROM categories WHERE id = ?")
            .bind(identifier)
            .fetch_one(&reopened)
            .await
            .expect("persistent row");
    assert_eq!(name, "Persistent");
    reopened.close().await;
}

#[tokio::test]
async fn separate_test_databases_do_not_share_rows() {
    let (_first_directory, first_pool) = ready_database().await;
    let (_second_directory, second_pool) = ready_database().await;
    sqlx::query("INSERT INTO categories(name) VALUES (?)")
        .bind("Only first DB")
        .execute(&first_pool)
        .await
        .expect("insert");
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM categories")
        .fetch_one(&second_pool)
        .await
        .expect("count");
    assert_eq!(count, 0);
    first_pool.close().await;
    second_pool.close().await;
}

async fn insert_category(pool: &sqlx::SqlitePool, name: &str) -> i64 {
    sqlx::query("INSERT INTO categories(name) VALUES (?)")
        .bind(name)
        .execute(pool)
        .await
        .expect("valid category")
        .last_insert_rowid()
}

async fn insert_product(pool: &sqlx::SqlitePool, category_id: i64) -> i64 {
    sqlx::query(
        "INSERT INTO products(category_id, sku, name, price_vnd, status) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(category_id)
    .bind("RUST-001")
    .bind("Rust laptop")
    .bind(100_i64)
    .bind("active")
    .execute(pool)
    .await
    .expect("valid product")
    .last_insert_rowid()
}

#[tokio::test]
async fn empty_database_has_no_catalog_schema_until_migrations_run() {
    let directory = tempfile::tempdir().expect("temp directory");
    let pool = db::connect(&directory.path().join("test.db"))
        .await
        .expect("connect");
    let before: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('categories', 'products')",
    )
    .fetch_one(&pool)
    .await
    .expect("read empty schema");
    assert_eq!(before, 0);
    sqlx::query_scalar::<_, i64>("SELECT id FROM categories")
        .fetch_all(&pool)
        .await
        .expect_err("categories must not exist before migration");

    db::migrate(&pool).await.expect("migrate");
    let category_id = insert_category(&pool, "Migrated").await;
    insert_product(&pool, category_id).await;
    pool.close().await;
}

#[tokio::test]
async fn duplicate_product_sku_preserves_existing_product() {
    let (_directory, pool) = ready_database().await;
    let category_id = insert_category(&pool, "Laptop").await;
    let product_id = insert_product(&pool, category_id).await;
    let error = sqlx::query(
        "INSERT INTO products(category_id, sku, name, price_vnd, status) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(category_id)
    .bind("RUST-001")
    .bind("Duplicate")
    .bind(200_i64)
    .bind("inactive")
    .execute(&pool)
    .await
    .expect_err("duplicate SKU must fail");
    assert_eq!(
        error.as_database_error().expect("DB error").kind(),
        ErrorKind::UniqueViolation
    );
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM products")
        .fetch_one(&pool)
        .await
        .expect("count products");
    assert_eq!(count, 1);
    let actual: (String, i64, String) = sqlx::query_as(
        "SELECT name, price_vnd, status FROM products WHERE id = ?",
    )
    .bind(product_id)
    .fetch_one(&pool)
    .await
    .expect("original product");
    assert_eq!(actual, ("Rust laptop".to_owned(), 100, "active".to_owned()));
    pool.close().await;
}

#[tokio::test]
async fn fractional_price_is_rejected_without_changing_integer_price() {
    let (_directory, pool) = ready_database().await;
    let category_id = insert_category(&pool, "Laptop").await;
    let product_id = insert_product(&pool, category_id).await;
    let error = sqlx::query("UPDATE products SET price_vnd = ? WHERE id = ?")
        .bind(1.5_f64)
        .bind(product_id)
        .execute(&pool)
        .await
        .expect_err("fractional VND must fail");
    assert_eq!(
        error.as_database_error().expect("DB error").kind(),
        ErrorKind::CheckViolation
    );
    let actual: (i64, String) = sqlx::query_as(
        "SELECT price_vnd, typeof(price_vnd) FROM products WHERE id = ?",
    )
    .bind(product_id)
    .fetch_one(&pool)
    .await
    .expect("unchanged integer price");
    assert_eq!(actual, (100, "integer".to_owned()));
    for price in [0_i64, i64::MAX] {
        let result =
            sqlx::query("UPDATE products SET price_vnd = ? WHERE id = ?")
                .bind(price)
                .bind(product_id)
                .execute(&pool)
                .await
                .expect("valid integer price boundary");
        assert_eq!(result.rows_affected(), 1);
        let stored: i64 =
            sqlx::query_scalar("SELECT price_vnd FROM products WHERE id = ?")
                .bind(product_id)
                .fetch_one(&pool)
                .await
                .expect("stored boundary");
        assert_eq!(stored, price);
    }
    pool.close().await;
}

#[tokio::test]
async fn category_name_limits_count_unicode_characters() {
    let (_directory, pool) = ready_database().await;
    for name in [String::new(), " ".to_owned(), "é".repeat(101)] {
        let error = sqlx::query("INSERT INTO categories(name) VALUES (?)")
            .bind(name)
            .execute(&pool)
            .await
            .expect_err("invalid category name");
        assert_eq!(
            error.as_database_error().expect("DB error").kind(),
            ErrorKind::CheckViolation
        );
    }
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM categories")
        .fetch_one(&pool)
        .await
        .expect("no invalid rows");
    assert_eq!(count, 0);
    for name in ["é".to_owned(), "é".repeat(100)] {
        let identifier = insert_category(&pool, &name).await;
        let stored: String =
            sqlx::query_scalar("SELECT name FROM categories WHERE id = ?")
                .bind(identifier)
                .fetch_one(&pool)
                .await
                .expect("stored name");
        assert_eq!(stored, name);
    }
    pool.close().await;
}

#[tokio::test]
async fn product_name_limits_preserve_existing_row_on_failure() {
    let (_directory, pool) = ready_database().await;
    let category_id = insert_category(&pool, "Laptop").await;
    let product_id = insert_product(&pool, category_id).await;
    for name in [String::new(), " ".to_owned(), "é".repeat(201)] {
        let error = sqlx::query("UPDATE products SET name = ? WHERE id = ?")
            .bind(name)
            .bind(product_id)
            .execute(&pool)
            .await
            .expect_err("invalid product name");
        assert_eq!(
            error.as_database_error().expect("DB error").kind(),
            ErrorKind::CheckViolation
        );
        let stored: String =
            sqlx::query_scalar("SELECT name FROM products WHERE id = ?")
                .bind(product_id)
                .fetch_one(&pool)
                .await
                .expect("original name");
        assert_eq!(stored, "Rust laptop");
    }
    for name in ["é".to_owned(), "é".repeat(200)] {
        sqlx::query("UPDATE products SET name = ? WHERE id = ?")
            .bind(&name)
            .bind(product_id)
            .execute(&pool)
            .await
            .expect("valid product name boundary");
        let stored: String =
            sqlx::query_scalar("SELECT name FROM products WHERE id = ?")
                .bind(product_id)
                .fetch_one(&pool)
                .await
                .expect("stored boundary");
        assert_eq!(stored, name);
    }
    pool.close().await;
}

#[tokio::test]
async fn category_description_accepts_null_and_boundary_but_rejects_overflow() {
    let (_directory, pool) = ready_database().await;
    let category_id = insert_category(&pool, "Laptop").await;
    for description in [None, Some(String::new()), Some("é".repeat(1000))] {
        sqlx::query("UPDATE categories SET description = ? WHERE id = ?")
            .bind(description.as_deref())
            .bind(category_id)
            .execute(&pool)
            .await
            .expect("valid optional description");
        let stored: Option<String> = sqlx::query_scalar(
            "SELECT description FROM categories WHERE id = ?",
        )
        .bind(category_id)
        .fetch_one(&pool)
        .await
        .expect("stored description");
        assert_eq!(stored, description);
    }
    let error =
        sqlx::query("UPDATE categories SET description = ? WHERE id = ?")
            .bind("é".repeat(1001))
            .bind(category_id)
            .execute(&pool)
            .await
            .expect_err("description exceeds maximum");
    assert_eq!(
        error.as_database_error().expect("DB error").kind(),
        ErrorKind::CheckViolation
    );
    let stored: Option<String> =
        sqlx::query_scalar("SELECT description FROM categories WHERE id = ?")
            .bind(category_id)
            .fetch_one(&pool)
            .await
            .expect("unchanged description");
    assert_eq!(stored, Some("é".repeat(1000)));
    pool.close().await;
}

#[tokio::test]
async fn required_fields_reject_null_without_mutating_rows() {
    let (_directory, pool) = ready_database().await;
    let category_id = insert_category(&pool, "Laptop").await;
    let product_id = insert_product(&pool, category_id).await;
    for (table, identifier, fields) in [
        (
            "categories",
            category_id,
            &["name", "created_at", "updated_at"][..],
        ),
        (
            "products",
            product_id,
            &[
                "category_id",
                "sku",
                "name",
                "price_vnd",
                "status",
                "created_at",
                "updated_at",
            ][..],
        ),
    ] {
        for field in fields {
            let statement =
                format!("UPDATE {table} SET {field} = NULL WHERE id = ?");
            let error = sqlx::query(sqlx::AssertSqlSafe(statement))
                .bind(identifier)
                .execute(&pool)
                .await
                .expect_err("mandatory field must reject null");
            assert_eq!(
                error.as_database_error().expect("DB error").kind(),
                ErrorKind::NotNullViolation
            );
            let statement =
                format!("SELECT COUNT(*) FROM {table} WHERE {field} IS NULL");
            let null_count: i64 =
                sqlx::query_scalar(sqlx::AssertSqlSafe(statement))
                    .fetch_one(&pool)
                    .await
                    .expect("check mandatory values");
            assert_eq!(null_count, 0);
        }
    }
    let category: String =
        sqlx::query_scalar("SELECT name FROM categories WHERE id = ?")
            .bind(category_id)
            .fetch_one(&pool)
            .await
            .expect("category remains");
    let product: (i64, String, String, i64, String) = sqlx::query_as(
        "SELECT category_id, sku, name, price_vnd, status FROM products WHERE id = ?",
    )
    .bind(product_id)
    .fetch_one(&pool)
    .await
    .expect("product remains unchanged");
    assert_eq!(category, "Laptop");
    assert_eq!(
        product,
        (
            category_id,
            "RUST-001".to_owned(),
            "Rust laptop".to_owned(),
            100,
            "active".to_owned()
        )
    );
    pool.close().await;
}

#[tokio::test]
async fn category_can_be_deleted_after_its_products_are_removed() {
    let (_directory, pool) = ready_database().await;
    let category_id = insert_category(&pool, "Laptop").await;
    let product_id = insert_product(&pool, category_id).await;
    let product_delete = sqlx::query("DELETE FROM products WHERE id = ?")
        .bind(product_id)
        .execute(&pool)
        .await
        .expect("remove dependent product");
    assert_eq!(product_delete.rows_affected(), 1);
    let category_delete = sqlx::query("DELETE FROM categories WHERE id = ?")
        .bind(category_id)
        .execute(&pool)
        .await
        .expect("remove category after product");
    assert_eq!(category_delete.rows_affected(), 1);
    for statement in
        ["SELECT COUNT(*) FROM categories", "SELECT COUNT(*) FROM products"]
    {
        let count: i64 = sqlx::query_scalar(statement)
            .fetch_one(&pool)
            .await
            .expect("no remaining rows");
        assert_eq!(count, 0);
    }
    pool.close().await;
}

#[tokio::test]
async fn category_index_and_foreign_key_integrity_survive_data_changes() {
    let (_directory, pool) = ready_database().await;
    let index_columns: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM pragma_index_info(?) ORDER BY seqno",
    )
    .bind("products_category_id_idx")
    .fetch_all(&pool)
    .await
    .expect("read category index");
    assert_eq!(index_columns, vec!["category_id".to_owned()]);
    let first_category = insert_category(&pool, "First").await;
    let second_category = insert_category(&pool, "Second").await;
    let product_id = insert_product(&pool, first_category).await;
    let update =
        sqlx::query("UPDATE products SET category_id = ? WHERE id = ?")
            .bind(second_category)
            .bind(product_id)
            .execute(&pool)
            .await
            .expect("move product to existing category");
    assert_eq!(update.rows_affected(), 1);
    let delete = sqlx::query("DELETE FROM categories WHERE id = ?")
        .bind(first_category)
        .execute(&pool)
        .await
        .expect("delete former category");
    assert_eq!(delete.rows_affected(), 1);
    let violations = sqlx::query("PRAGMA foreign_key_check")
        .fetch_all(&pool)
        .await
        .expect("check referential integrity");
    assert!(violations.is_empty());
    let actual_category: i64 =
        sqlx::query_scalar("SELECT category_id FROM products WHERE id = ?")
            .bind(product_id)
            .fetch_one(&pool)
            .await
            .expect("product still references second category");
    assert_eq!(actual_category, second_category);
    pool.close().await;
}
