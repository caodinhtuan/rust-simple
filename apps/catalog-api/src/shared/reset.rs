// Instantiated once per backend to keep typed SQL pools and transactions.
macro_rules! implementation {
    ($sqlite:meta, $postgres:meta) => {
        // Reset Catalog-owned rows and identities without dropping schema/migrations.

        #[cfg($sqlite)]
        type Database = sqlx::Sqlite;
        #[cfg($postgres)]
        type Database = sqlx::Postgres;
        type Pool = sqlx::Pool<Database>;

        /// Child-first ordering also works with SQLite foreign keys enabled.
        pub const TABLES: &[&str] = &[
            "inventory_movements",
            "demo_seed_orders",
            "order_items",
            "orders",
            "inventory_balances",
            "product_tags",
            "customer_addresses",
            "products",
            "warehouses",
            "customers",
            "tags",
            "brands",
            "categories",
        ];

        pub async fn counts(pool: &Pool) -> Result<Vec<(&'static str, i64)>, sqlx::Error> {
            let mut counts = Vec::with_capacity(TABLES.len());
            for table in TABLES {
                // Identifiers are compile-time constants, never user input.
                let sql = format!("SELECT COUNT(*) FROM {table}");
                let count = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
                    .fetch_one(pool)
                    .await?;
                counts.push((*table, count));
            }
            Ok(counts)
        }

        /// All rows and identity changes commit together. External FK references cause
        /// failure rather than deleting data in another table/schema via CASCADE.
        pub async fn reset_data(pool: &Pool) -> Result<(), sqlx::Error> {
            #[cfg($sqlite)]
            let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
            #[cfg($postgres)]
            let mut tx = pool.begin().await?;

            #[cfg($postgres)]
            {
                sqlx::query("SET LOCAL lock_timeout = '5s'")
                    .execute(&mut *tx)
                    .await?;
                let sql = format!(
                    "TRUNCATE TABLE {} RESTART IDENTITY RESTRICT",
                    TABLES.join(", ")
                );
                sqlx::query(sqlx::AssertSqlSafe(sql))
                    .execute(&mut *tx)
                    .await?;
            }
            #[cfg($sqlite)]
            for table in TABLES {
                let sql = format!("DELETE FROM {table}");
                sqlx::query(sqlx::AssertSqlSafe(sql))
                    .execute(&mut *tx)
                    .await?;
                // Current SQLite schema uses INTEGER PRIMARY KEY, without AUTOINCREMENT:
                // emptying these tables resets their next implicit rowid to 1.
            }
            tx.commit().await
        }
    };
}
