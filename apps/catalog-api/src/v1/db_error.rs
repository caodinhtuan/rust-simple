//! Shared conversion from SQLx database failures to application errors.

use crate::{AppError, internal_error};
use sqlx::error::DatabaseError;

#[derive(Clone, Copy)]
pub(crate) enum DbOperation {
    Query,
    Write,
    Delete,
}

/// Map errors that should not be translated into a business conflict.
pub(crate) fn map_non_conflict_db_error(
    error: sqlx::Error,
    context: &'static str,
) -> AppError {
    map_sqlx_error(error, DbOperation::Query, context)
}

pub(crate) fn map_sqlx_error(
    error: sqlx::Error,
    operation: DbOperation,
    context: &'static str,
) -> AppError {
    let Some(database_error) = error.as_database_error() else {
        return internal_error(context, error);
    };

    if is_busy(database_error) {
        return AppError::DatabaseBusy;
    }

    let is_conflict = match operation {
        DbOperation::Query => false,
        DbOperation::Write => {
            is_unique_violation(database_error)
                || is_foreign_key_violation(database_error)
        }
        DbOperation::Delete => is_foreign_key_violation(database_error),
    };

    if is_conflict {
        AppError::Conflict
    } else {
        internal_error(context, error)
    }
}

fn is_busy(error: &dyn DatabaseError) -> bool {
    let code = error.code();
    let numeric_code =
        code.as_deref().and_then(|value| value.parse::<i32>().ok());
    numeric_code.is_some_and(|value| matches!(value & 0xff, 5 | 6))
        || matches!(
            error.message().to_ascii_lowercase().as_str(),
            "database is locked" | "database table is locked"
        )
}

fn is_unique_violation(error: &dyn DatabaseError) -> bool {
    error.is_unique_violation()
}

fn is_foreign_key_violation(error: &dyn DatabaseError) -> bool {
    error.is_foreign_key_violation()
        || (error.code().as_deref() == Some("1811")
            && error.message() == "FOREIGN KEY constraint failed")
}

#[cfg(test)]
mod tests {
    use super::{DbOperation, map_sqlx_error};
    use crate::{AppError, db};
    use sqlx::{SqlitePool, sqlite::SqlitePoolOptions};
    use std::time::Duration;
    use tempfile::TempDir;

    async fn migrated_pool(directory: &TempDir) -> SqlitePool {
        let pool = db::connect(&directory.path().join("mapper.db"))
            .await
            .expect("connect SQLite");
        db::migrate(&pool).await.expect("run migrations");
        pool
    }

    #[tokio::test]
    async fn maps_real_unique_and_foreign_key_violations() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let pool = migrated_pool(&directory).await;

        sqlx::query("INSERT INTO categories(name) VALUES ('Unique')")
            .execute(&pool)
            .await
            .expect("insert first category");
        let unique_error =
            sqlx::query("INSERT INTO categories(name) VALUES ('Unique')")
                .execute(&pool)
                .await
                .expect_err("duplicate category name should fail");
        assert!(matches!(
            map_sqlx_error(unique_error, DbOperation::Write, "insert category"),
            AppError::Conflict
        ));

        let foreign_key_error = sqlx::query(
            "INSERT INTO products(category_id, sku, name, price_vnd, status) \
                VALUES (999, 'FK-001', 'FK', 1, 'active')",
        )
        .execute(&pool)
        .await
        .expect_err("missing category should violate the foreign key");
        assert!(matches!(
            map_sqlx_error(
                foreign_key_error,
                DbOperation::Write,
                "insert product"
            ),
            AppError::Conflict
        ));

        pool.close().await;
    }

    #[tokio::test]
    async fn maps_foreign_key_delete_and_preserves_other_database_errors_as_internal()
     {
        let directory = tempfile::tempdir().expect("temporary directory");
        let pool = migrated_pool(&directory).await;
        let category_id: i64 = sqlx::query_scalar(
            "INSERT INTO categories(name) VALUES ('In use') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .expect("insert category");
        sqlx::query(
            "INSERT INTO products(category_id, sku, name, price_vnd, status) \
                VALUES (?, 'FK-002', 'FK', 1, 'active')",
        )
        .bind(category_id)
        .execute(&pool)
        .await
        .expect("insert referencing product");

        let foreign_key_error =
            sqlx::query("DELETE FROM categories WHERE id = ?")
                .bind(category_id)
                .execute(&pool)
                .await
                .expect_err("referenced category must not be deleted");
        assert!(matches!(
            map_sqlx_error(
                foreign_key_error,
                DbOperation::Delete,
                "delete category"
            ),
            AppError::Conflict
        ));

        let internal_error = sqlx::query("SELECT * FROM missing_table")
            .fetch_one(&pool)
            .await
            .expect_err("unknown table should fail");
        assert!(matches!(
            map_sqlx_error(internal_error, DbOperation::Query, "load record"),
            AppError::Internal(_)
        ));
        pool.close().await;
    }

    #[tokio::test]
    async fn maps_sqlite_busy_codes_to_retryable_database_error() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let database_path = directory.path().join("busy.db");
        let options = sqlx::sqlite::SqliteConnectOptions::new()
            .filename(&database_path)
            .create_if_missing(true)
            .busy_timeout(Duration::from_millis(1));
        let writer = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options.clone())
            .await
            .expect("create writer pool");
        let contender = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .expect("create contender pool");
        sqlx::query("CREATE TABLE locks (value INTEGER NOT NULL)")
            .execute(&writer)
            .await
            .expect("create lock table");

        let mut transaction =
            writer.begin().await.expect("begin writer transaction");
        sqlx::query("INSERT INTO locks(value) VALUES (1)")
            .execute(&mut *transaction)
            .await
            .expect("acquire write lock");
        let busy_error = sqlx::query("INSERT INTO locks(value) VALUES (2)")
            .execute(&contender)
            .await
            .expect_err("second writer should time out on SQLite lock");
        assert!(matches!(
            map_sqlx_error(
                busy_error,
                DbOperation::Write,
                "write while locked"
            ),
            AppError::DatabaseBusy
        ));

        transaction.rollback().await.expect("release writer lock");
        writer.close().await;
        contender.close().await;
    }
}
