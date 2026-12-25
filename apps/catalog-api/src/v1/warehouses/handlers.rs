//! Warehouse CRUD: normalize code ở boundary HTTP, còn CHECK/UNIQUE bảo vệ DB.

use super::model::{Warehouse, WarehouseInput, WarehousePage, WarehouseQuery};
use crate::{
    AppError, AppState,
    common::positive_id,
    db_error::{self, DbOperation},
    internal_error,
    pagination::{Pagination, escape_like_pattern},
};
use axum::{
    Json,
    extract::{
        Path, Query, State,
        rejection::{JsonRejection, PathRejection, QueryRejection},
    },
    http::StatusCode,
};
use sqlx::{QueryBuilder, Sqlite};

#[utoipa::path(
    post,
    path="/api/v1/warehouses",
    request_body=WarehouseInput,
    responses(
        (status=201, body=Warehouse),
        (status=409, body=crate::error::ApiErrorResponse),
        (status=422, body=crate::error::ApiErrorResponse)
    ),
    operation_id="createWarehouse",
    tag="warehouses"
)]
pub async fn create(
    State(state): State<AppState>,
    body: Result<Json<WarehouseInput>, JsonRejection>,
) -> Result<(StatusCode, Json<Warehouse>), AppError> {
    let Json(input) = body.map_err(AppError::from)?;
    let input = input.validate()?;
    let row = sqlx::query_as::<_, Warehouse>(
        "INSERT INTO warehouses(code, name, status) \
        VALUES (?, ?, ?) \
        RETURNING id, code, name, status, created_at, updated_at",
    )
    .bind(input.code)
    .bind(input.name)
    .bind(input.status)
    .fetch_one(&state.pool)
    .await
    .map_err(|error| {
        db_error::map_sqlx_error(error, DbOperation::Write, "write warehouse")
    })?;
    Ok((StatusCode::CREATED, Json(row)))
}

#[utoipa::path(
    get,
    path="/api/v1/warehouses",
    params(
        ("page"=Option<u32>, Query),
        ("per_page"=Option<u32>, Query),
        ("status"=Option<String>, Query),
        ("q"=Option<String>, Query)
    ),
    responses(
        (status=200, body=WarehousePage)
    ),
    operation_id="listWarehouses",
    tag="warehouses"
)]
pub async fn list(
    State(state): State<AppState>,
    query: Result<Query<WarehouseQuery>, QueryRejection>,
) -> Result<Json<WarehousePage>, AppError> {
    let Query(query) = query.map_err(AppError::from)?;
    let pagination = Pagination::from_values(query.page, query.per_page)?;
    if query
        .status
        .as_deref()
        .is_some_and(|status| !matches!(status, "active" | "inactive"))
    {
        return Err(AppError::InvalidQuery);
    }
    let search = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let mut count = QueryBuilder::<Sqlite>::new(
        "SELECT COUNT(*) FROM warehouses WHERE TRUE",
    );
    if let Some(status) = query.status.as_deref() {
        count.push(" AND status = ").push_bind(status);
    }
    if let Some(search) = search {
        let pattern = escape_like_pattern(search);
        count
            .push(" AND (name LIKE ")
            .push_bind(pattern.clone())
            .push(" ESCAPE '!' OR code LIKE ")
            .push_bind(pattern)
            .push(" ESCAPE '!')");
    }
    let total = count
        .build_query_scalar::<i64>()
        .fetch_one(&state.pool)
        .await
        .map_err(|e| internal_error("count warehouses", e))?;

    let mut rows = QueryBuilder::<Sqlite>::new(
        "SELECT id, code, name, status, created_at, updated_at FROM warehouses WHERE TRUE",
    );
    if let Some(status) = query.status.as_deref() {
        rows.push(" AND status = ").push_bind(status);
    }
    if let Some(search) = search {
        let pattern = escape_like_pattern(search);
        rows.push(" AND (name LIKE ")
            .push_bind(pattern.clone())
            .push(" ESCAPE '!' OR code LIKE ")
            .push_bind(pattern)
            .push(" ESCAPE '!')");
    }
    let data = rows
        .push(" ORDER BY id ASC LIMIT ")
        .push_bind(i64::from(pagination.per_page))
        .push(" OFFSET ")
        .push_bind(pagination.offset())
        .build_query_as::<Warehouse>()
        .fetch_all(&state.pool)
        .await
        .map_err(|e| internal_error("list warehouses", e))?;
    Ok(Json(WarehousePage {
        data,
        pagination: pagination.metadata(total),
    }))
}

#[utoipa::path(
    get,
    path="/api/v1/warehouses/{id}",
    params(("id"=i64, Path)),
    responses(
        (status=200, body=Warehouse),
        (status=404, body=crate::error::ApiErrorResponse)
    ),
    operation_id="getWarehouse",
    tag="warehouses"
)]
pub async fn detail(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<Json<Warehouse>, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    let row = sqlx::query_as::<_, Warehouse>(
        "SELECT id, code, name, status, created_at, updated_at \
        FROM warehouses \
        WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| internal_error("load warehouse", e))?
    .ok_or(AppError::NotFound)?;
    Ok(Json(row))
}

#[utoipa::path(
    put,
    path="/api/v1/warehouses/{id}",
    params(("id"=i64, Path)),
    request_body=WarehouseInput,
    responses(
        (status=200, body=Warehouse),
        (status=404, body=crate::error::ApiErrorResponse),
        (status=409, body=crate::error::ApiErrorResponse),
        (status=422, body=crate::error::ApiErrorResponse)
    ),
    operation_id="updateWarehouse",
    tag="warehouses"
)]
pub async fn update(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    body: Result<Json<WarehouseInput>, JsonRejection>,
) -> Result<Json<Warehouse>, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    let Json(input) = body.map_err(AppError::from)?;
    let input = input.validate()?;
    let row = sqlx::query_as::<_, Warehouse>(
        "UPDATE warehouses \
        SET code = ?, name = ?, status = ?, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
        WHERE id = ? \
        RETURNING id, code, name, status, created_at, updated_at")
        .bind(input.code)
        .bind(input.name)
        .bind(input.status)
        .bind(id)
        .fetch_optional(&state.pool)
        .await
        .map_err(|error| db_error::map_sqlx_error(error, DbOperation::Write, "write warehouse"))
        ?.ok_or(AppError::NotFound)?;
    Ok(Json(row))
}

#[utoipa::path(
    delete,
    path="/api/v1/warehouses/{id}",
    params(("id"=i64, Path)),
    responses(
        (status=204),
        (status=404, body=crate::error::ApiErrorResponse),
        (status=409, body=crate::error::ApiErrorResponse)
    ),
    operation_id="deleteWarehouse",
    tag="warehouses"
)]
pub async fn delete(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<StatusCode, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    let result = sqlx::query("DELETE FROM warehouses WHERE id = ?")
        .bind(id)
        .execute(&state.pool)
        .await
        .map_err(|error| {
            db_error::map_sqlx_error(
                error,
                DbOperation::Delete,
                "delete warehouse",
            )
        })?;
    if result.rows_affected() == 1 {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound)
    }
}
