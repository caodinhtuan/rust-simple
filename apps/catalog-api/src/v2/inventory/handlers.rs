use super::{model::*, repository};
use crate::{
    AppError,
    shared::{pagination::Pagination, validation::positive_id},
    v2::{
        app::AppState,
        db_error::{self, DbOperation},
    },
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
    path = "/api/v2/warehouses/{warehouse_id}/inventory-adjustments",
    params(("warehouse_id" = i64, Path)),
    request_body = AdjustmentInput,
    responses(
        (status = 201, body = Movement),
        (status = 200, body = Movement),
        (status = 404, body = crate::error::ApiErrorResponse),
        (status = 409, body = crate::error::ApiErrorResponse),
        (status = 422, body = crate::error::ApiErrorResponse),
        (status = 503, body = crate::error::ApiErrorResponse)
    ),
    tag = "inventory"
)]
pub async fn adjust(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    body: Result<Json<AdjustmentInput>, JsonRejection>,
) -> Result<(StatusCode, Json<Movement>), AppError> {
    let Path(warehouse_id) = path.map_err(AppError::from)?;
    positive_id(warehouse_id)?;
    let Json(input) = body.map_err(AppError::from)?;
    let input = input.validate()?;
    let (status, movement) =
        repository::adjust(&state.pool, warehouse_id, &input).await?;
    Ok((status, Json(movement)))
}

#[utoipa::path(
    get,
    path = "/api/v2/warehouses/{warehouse_id}/inventory",
    params(("warehouse_id" = i64, Path), InventoryQuery),
    responses(
        (status = 200, body = BalancePage),
        (status = 404, body = crate::error::ApiErrorResponse)
    ),
    tag = "inventory"
)]
pub async fn balances(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    query: Result<Query<InventoryQuery>, QueryRejection>,
) -> Result<Json<BalancePage>, AppError> {
    let Path(warehouse_id) = path.map_err(AppError::from)?;
    positive_id(warehouse_id)?;
    let Query(query) = query.map_err(AppError::from)?;
    let page = Pagination::from_values(query.page, query.per_page)?;
    ensure_warehouse(&state, warehouse_id).await?;
    Ok(Json(
        crate::v2::read_models::inventory_balances(
            &state.pool,
            warehouse_id,
            &page,
            query.product_id,
        )
        .await?,
    ))
}

#[utoipa::path(
    get,
    path = "/api/v2/warehouses/{warehouse_id}/movements",
    params(("warehouse_id" = i64, Path), MovementQuery),
    responses(
        (status = 200, body = MovementPage),
        (status = 404, body = crate::error::ApiErrorResponse)
    ),
    tag = "inventory"
)]
pub async fn movements(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    query: Result<Query<MovementQuery>, QueryRejection>,
) -> Result<Json<MovementPage>, AppError> {
    let Path(warehouse_id) = path.map_err(AppError::from)?;
    positive_id(warehouse_id)?;
    let Query(query) = query.map_err(AppError::from)?;
    if query.product_id.is_some_and(|id| id <= 0) {
        return Err(AppError::InvalidQuery);
    }
    let page = Pagination::from_values(query.page, query.per_page)?;
    ensure_warehouse(&state, warehouse_id).await?;
    Ok(Json(
        crate::v2::read_models::inventory_movements(
            &state.pool,
            warehouse_id,
            &query,
            &page,
        )
        .await?,
    ))
}

async fn ensure_warehouse(
    state: &AppState,
    warehouse_id: i64,
) -> Result<(), AppError> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM warehouses WHERE id = $1)",
    )
    .bind(warehouse_id)
    .fetch_one(&state.pool)
    .await
    .map_err(|error| {
        db_error::map_sqlx_error(
            error,
            DbOperation::Query,
            "check inventory warehouse",
        )
    })?;
    if exists { Ok(()) } else { Err(AppError::NotFound) }
}
