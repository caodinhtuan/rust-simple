use super::model::{AdjustmentInput, Movement};
use crate::{
    AppError,
    v2::db_error::{self, DbOperation},
};
use axum::http::StatusCode;
use sqlx::{PgPool, Postgres, Transaction};

pub async fn adjust(
    pool: &PgPool,
    warehouse_id: i64,
    input: &AdjustmentInput,
) -> Result<(StatusCode, Movement), AppError> {
    let mut transaction = pool.begin().await.map_err(|error| {
        db_error::map_sqlx_error(
            error,
            DbOperation::Write,
            "begin inventory adjustment",
        )
    })?;
    let lock_key = format!("{warehouse_id}:{}", input.idempotency_key);
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(lock_key)
        .execute(&mut *transaction)
        .await
        .map_err(|error| {
            db_error::map_sqlx_error(
                error,
                DbOperation::Write,
                "lock inventory adjustment key",
            )
        })?;

    if let Some(existing) =
        find_idempotent(&mut transaction, warehouse_id, &input.idempotency_key)
            .await?
    {
        if existing.product_id != input.product_id
            || existing.delta != input.delta
        {
            return Err(AppError::IdempotencyConflict);
        }
        transaction.commit().await.map_err(|error| {
            db_error::map_sqlx_error(
                error,
                DbOperation::Write,
                "commit adjustment replay",
            )
        })?;
        return Ok((StatusCode::OK, existing));
    }

    let status: Option<String> =
        sqlx::query_scalar("SELECT status FROM warehouses WHERE id = $1")
            .bind(warehouse_id)
            .fetch_optional(&mut *transaction)
            .await
            .map_err(|error| {
                db_error::map_sqlx_error(
                    error,
                    DbOperation::Query,
                    "load warehouse status",
                )
            })?;
    match status.as_deref() {
        None => return Err(AppError::NotFound),
        Some("active") => {}
        Some(_) => return Err(AppError::ResourceInactive),
    }
    let product_exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM products WHERE id = $1)",
    )
    .bind(input.product_id)
    .fetch_one(&mut *transaction)
    .await
    .map_err(|error| {
        db_error::map_sqlx_error(
            error,
            DbOperation::Query,
            "check inventory product",
        )
    })?;
    if !product_exists {
        return Err(AppError::validation_field(
            "product_id",
            "must reference an existing product",
        ));
    }

    sqlx::query(
        "INSERT INTO inventory_balances(warehouse_id, product_id, quantity) \
        VALUES ($1, $2, 0) \
        ON CONFLICT (warehouse_id, product_id) DO NOTHING",
    )
    .bind(warehouse_id)
    .bind(input.product_id)
    .execute(&mut *transaction)
    .await
    .map_err(|error| {
        db_error::map_sqlx_error(
            error,
            DbOperation::Write,
            "ensure inventory balance",
        )
    })?;
    let current: i64 = sqlx::query_scalar(
        "SELECT quantity \
        FROM inventory_balances \
        WHERE warehouse_id = $1 AND product_id = $2 \
        FOR UPDATE",
    )
    .bind(warehouse_id)
    .bind(input.product_id)
    .fetch_one(&mut *transaction)
    .await
    .map_err(|error| {
        db_error::map_sqlx_error(
            error,
            DbOperation::Query,
            "lock inventory balance",
        )
    })?;
    let next = current.checked_add(input.delta).ok_or_else(|| {
        AppError::validation_field("delta", "would overflow inventory quantity")
    })?;
    if next < 0 {
        return Err(AppError::InsufficientStock);
    }
    sqlx::query(
        "UPDATE inventory_balances \
            SET quantity = $1, \
                updated_at = to_char(CURRENT_TIMESTAMP AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"') \
        WHERE warehouse_id = $2 AND product_id = $3"
    )
        .bind(next)
        .bind(warehouse_id)
        .bind(input.product_id)
        .execute(&mut *transaction)
        .await
        .map_err(|error| db_error::map_sqlx_error(error, DbOperation::Write, "update inventory balance"))?;
    let movement = sqlx::query_as::<_, Movement>(
        "INSERT INTO inventory_movements(warehouse_id, product_id, kind, delta, idempotency_key) \
        VALUES ($1, $2, 'adjustment', $3, $4) \
        RETURNING id, warehouse_id, product_id, order_id, kind, delta, idempotency_key, created_at"
    )
        .bind(warehouse_id)
        .bind(input.product_id)
        .bind(input.delta)
        .bind(&input.idempotency_key)
        .fetch_one(&mut *transaction)
        .await
        .map_err(|error| db_error::map_sqlx_error(error, DbOperation::Write, "record inventory movement"))?;
    transaction.commit().await.map_err(|error| {
        db_error::map_sqlx_error(
            error,
            DbOperation::Write,
            "commit inventory adjustment",
        )
    })?;
    Ok((StatusCode::CREATED, movement))
}

async fn find_idempotent(
    transaction: &mut Transaction<'_, Postgres>,
    warehouse_id: i64,
    key: &str,
) -> Result<Option<Movement>, AppError> {
    sqlx::query_as::<_, Movement>(
        "SELECT id, warehouse_id, product_id, order_id, kind, delta, idempotency_key, created_at \
            FROM inventory_movements \
            WHERE warehouse_id = $1 AND idempotency_key = $2")
        .bind(warehouse_id)
        .bind(key)
        .fetch_optional(&mut **transaction)
        .await
        .map_err(|error| db_error::map_sqlx_error(error, DbOperation::Query, "load inventory idempotency key"))
}
