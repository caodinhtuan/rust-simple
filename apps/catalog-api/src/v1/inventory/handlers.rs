//! Stock mutation always updates the balance and appends a ledger row atomically.

use super::model::{
    AdjustmentInput, BalancePage, InventoryQuery, Movement, MovementPage,
    MovementQuery,
};
use crate::{
    AppError, AppState,
    common::{ExistingResource, positive_id, require_resource},
    db_error::map_non_conflict_db_error,
    pagination::Pagination,
};
use axum::{
    Json,
    extract::{
        Path, Query, State,
        rejection::{JsonRejection, PathRejection, QueryRejection},
    },
    http::StatusCode,
};

#[utoipa::path(
    post,
    path="/api/v1/warehouses/{id}/inventory-adjustments",
    params(("id"=i64, Path)),
    request_body=AdjustmentInput,
    responses(
        (status=201, body=Movement),
        (status=200, body=Movement),
        (status=404, body=crate::error::ApiErrorResponse),
        (status=409, body=crate::error::ApiErrorResponse),
        (status=422, body=crate::error::ApiErrorResponse),
        (status=503, body=crate::error::ApiErrorResponse)
    ),
    operation_id="createInventoryAdjustment",
    tag="inventory"
)]
pub async fn adjust(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    body: Result<Json<AdjustmentInput>, JsonRejection>,
) -> Result<(StatusCode, Json<Movement>), AppError> {
    let Path(warehouse_id) = path.map_err(AppError::from)?;
    positive_id(warehouse_id)?;
    let Json(input) = body.map_err(AppError::from)?;
    if input.product_id <= 0 {
        return Err(AppError::validation_field(
            "product_id",
            "must be positive",
        ));
    }
    if input.delta == 0 {
        return Err(AppError::validation_field("delta", "must not be zero"));
    }
    if !(1..=100).contains(&input.idempotency_key.len())
        || !input
            .idempotency_key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(AppError::validation_field(
            "idempotency_key",
            "must be 1 to 100 ASCII letters, digits, hyphens, or underscores",
        ));
    }

    for attempt in 0..4_u64 {
        match adjust_once(&state.pool, warehouse_id, &input).await {
            Err(AppError::DatabaseBusy) if attempt < 3 => {
                tokio::time::sleep(std::time::Duration::from_millis(
                    10 * (attempt + 1),
                ))
                .await;
            }
            result => return result,
        }
    }
    Err(AppError::DatabaseBusy)
}
async fn adjust_once(
    pool: &sqlx::SqlitePool,
    warehouse_id: i64,
    input: &AdjustmentInput,
) -> Result<(StatusCode, Json<Movement>), AppError> {
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| map_non_conflict_db_error(e, "begin stock adjustment"))?;
    if let Some(existing) = sqlx::query_as::<_, Movement>(
        "SELECT id, warehouse_id, product_id, order_id, kind, delta, idempotency_key, created_at \
            FROM inventory_movements \
            WHERE warehouse_id = ? AND idempotency_key = ?")
        .bind(warehouse_id)
        .bind(&input.idempotency_key)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| map_non_conflict_db_error(e, "load idempotency replay"))? {
        if existing.product_id != input.product_id || existing.delta != input.delta {
            return Err(AppError::IdempotencyConflict);
        }
        tx.commit().await.map_err(|e| map_non_conflict_db_error(e, "commit idempotency replay"))?;
        return Ok((StatusCode::OK, Json(existing)));
    }
    let warehouse: Option<String> =
        sqlx::query_scalar("SELECT status FROM warehouses WHERE id = ?")
            .bind(warehouse_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| {
                map_non_conflict_db_error(e, "load warehouse status")
            })?;
    match warehouse {
        None => return Err(AppError::NotFound),
        Some(status) if status != "active" => {
            return Err(AppError::ResourceInactive);
        }
        _ => {}
    }
    let product_exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM products WHERE id = ?)",
    )
    .bind(input.product_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| map_non_conflict_db_error(e, "check adjustment product"))?;
    if !product_exists {
        return Err(AppError::validation_field(
            "product_id",
            "must reference an existing product",
        ));
    }
    sqlx::query(
        "INSERT INTO inventory_balances(warehouse_id, product_id, quantity) \
            VALUES (?, ?, 0) \
            ON CONFLICT(warehouse_id, product_id) DO NOTHING",
    )
    .bind(warehouse_id)
    .bind(input.product_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| map_non_conflict_db_error(e, "ensure inventory balance"))?;
    let current: i64 = sqlx::query_scalar(
        "SELECT quantity FROM inventory_balances WHERE warehouse_id = ? AND product_id = ?",
    )
    .bind(warehouse_id)
    .bind(input.product_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| map_non_conflict_db_error(e, "load inventory balance"))?;
    let next = current.checked_add(input.delta).ok_or_else(|| {
        AppError::validation_field("delta", "would overflow inventory quantity")
    })?;
    if next < 0 {
        return Err(AppError::InsufficientStock);
    }
    sqlx::query(
        "UPDATE inventory_balances \
        SET quantity = ?, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
        WHERE warehouse_id = ? AND product_id = ?",
    )
    .bind(next)
    .bind(warehouse_id)
    .bind(input.product_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| map_non_conflict_db_error(e, "update inventory balance"))?;
    let movement = sqlx::query_as::<_, Movement>(
        "INSERT INTO inventory_movements(warehouse_id, product_id, kind, delta, idempotency_key) \
        VALUES (?, ?, 'adjustment', ?, ?) \
        RETURNING id, warehouse_id, product_id, order_id, kind, delta, idempotency_key, created_at")
        .bind(warehouse_id)
        .bind(input.product_id)
        .bind(input.delta)
        .bind(input.idempotency_key.as_str())
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| map_non_conflict_db_error(e, "record inventory movement"))?;
    tx.commit().await.map_err(|e| {
        map_non_conflict_db_error(e, "commit inventory adjustment")
    })?;
    Ok((StatusCode::CREATED, Json(movement)))
}

#[utoipa::path(
    get,
    path="/api/v1/warehouses/{id}/inventory",
    params(
        ("id"=i64, Path),
        ("page"=Option<u32>, Query),
        ("per_page"=Option<u32>, Query),
        ("product_id"=Option<i64>, Query, description="Filter balances and totals by product")
    ),
    responses(
        (status=200, body=BalancePage),
        (status=404, body=crate::error::ApiErrorResponse)
    ),
    operation_id="listInventoryBalances",
    tag="inventory"
)]
pub async fn balances(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    query: Result<Query<InventoryQuery>, QueryRejection>,
) -> Result<Json<BalancePage>, AppError> {
    let Path(warehouse_id) = path.map_err(AppError::from)?;
    positive_id(warehouse_id)?;
    let Query(query) = query.map_err(AppError::from)?;
    let p = Pagination::from_values(query.page, query.per_page)?;
    require_resource(
        &state.pool,
        ExistingResource::Warehouse,
        warehouse_id,
        "check warehouse",
    )
    .await?;
    Ok(Json(
        crate::v1::read_models::inventory_balances(
            &state.pool,
            warehouse_id,
            &p,
            query.product_id,
        )
        .await?,
    ))
}

#[utoipa::path(
    get,
    path="/api/v1/warehouses/{id}/movements",
    params(
        ("id"=i64, Path),
        ("page"=Option<u32>, Query),
        ("per_page"=Option<u32>, Query),
        ("product_id"=Option<i64>, Query),
        ("newest_first"=Option<bool>, Query)
    ),
    responses(
        (status=200, body=MovementPage),
        (status=404, body=crate::error::ApiErrorResponse)
    ),
    operation_id="listInventoryMovements",
    tag="inventory"
)]
pub async fn movements(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    query: Result<Query<MovementQuery>, QueryRejection>,
) -> Result<Json<MovementPage>, AppError> {
    let Path(warehouse_id) = path.map_err(AppError::from)?;
    positive_id(warehouse_id)?;
    let Query(query) = query.map_err(AppError::from)?;
    let p = Pagination::from_values(query.page, query.per_page)?;
    if query.product_id.is_some_and(|id| id <= 0) {
        return Err(AppError::InvalidQuery);
    }
    require_resource(
        &state.pool,
        ExistingResource::Warehouse,
        warehouse_id,
        "check warehouse",
    )
    .await?;
    Ok(Json(
        crate::v1::read_models::inventory_movements(
            &state.pool,
            warehouse_id,
            &query,
            &p,
        )
        .await?,
    ))
}
