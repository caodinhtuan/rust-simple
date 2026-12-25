//! HTTP handlers for PostgreSQL warehouse CRUD.

use super::{
    model::{WarehouseInputDto, WarehousePage, WarehouseQuery, WarehouseRow},
    repository,
};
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
    path = "/api/v2/warehouses",
    request_body = WarehouseInputDto,
    responses(
        (status = 201, body = WarehouseRow),
        (status = 409, body = crate::error::ApiErrorResponse),
        (status = 422, body = crate::error::ApiErrorResponse)
    ),
    tag = "warehouses"
)]
pub async fn create(
    State(state): State<AppState>,
    body: Result<Json<WarehouseInputDto>, JsonRejection>,
) -> Result<(StatusCode, Json<WarehouseRow>), AppError> {
    let Json(input) = body.map_err(AppError::from)?;
    let row = repository::create(&state.pool, input.validate()?)
        .await
        .map_err(|error| {
            db_error::map_sqlx_error(
                error,
                DbOperation::Write,
                "create warehouse",
            )
        })?;
    Ok((StatusCode::CREATED, Json(row)))
}

#[utoipa::path(
    get,
    path = "/api/v2/warehouses",
    params(WarehouseQuery),
    responses((status = 200, body = WarehousePage)),
    tag = "warehouses"
)]
pub async fn list(
    State(state): State<AppState>,
    query: Result<Query<WarehouseQuery>, QueryRejection>,
) -> Result<Json<WarehousePage>, AppError> {
    let Query(query) = query.map_err(AppError::from)?;
    let page = Pagination::from_values(query.page, query.per_page)?;
    if query
        .status
        .as_deref()
        .is_some_and(|status| !matches!(status, "active" | "inactive"))
    {
        return Err(AppError::InvalidQuery);
    }
    let (data, total) = repository::list(
        &state.pool,
        &page,
        query.status.as_deref(),
        query.q.as_deref(),
    )
    .await
    .map_err(|error| crate::internal_error("list warehouses", error))?;
    Ok(Json(WarehousePage {
        data,
        pagination: page.metadata(total),
    }))
}

#[utoipa::path(
    get,
    path = "/api/v2/warehouses/{id}",
    params(("id" = i64, Path)),
    responses(
        (status = 200, body = WarehouseRow),
        (status = 404, body = crate::error::ApiErrorResponse)
    ),
    tag = "warehouses"
)]
pub async fn detail(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<Json<WarehouseRow>, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    let row = repository::find_by_id(&state.pool, id)
        .await
        .map_err(|error| crate::internal_error("load warehouse", error))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(row))
}

#[utoipa::path(
    put,
    path = "/api/v2/warehouses/{id}",
    params(
        ("id" = i64, Path)
    ),
    request_body = WarehouseInputDto,
    responses(
        (status = 200, body = WarehouseRow),
        (status = 404, body = crate::error::ApiErrorResponse),
        (status = 409, body = crate::error::ApiErrorResponse),
        (status = 422, body = crate::error::ApiErrorResponse)
    ),
    tag = "warehouses"
)]
pub async fn update(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    body: Result<Json<WarehouseInputDto>, JsonRejection>,
) -> Result<Json<WarehouseRow>, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    let Json(input) = body.map_err(AppError::from)?;
    let row = repository::update(&state.pool, id, input.validate()?)
        .await
        .map_err(|error| {
            db_error::map_sqlx_error(
                error,
                DbOperation::Write,
                "update warehouse",
            )
        })?
        .ok_or(AppError::NotFound)?;
    Ok(Json(row))
}

#[utoipa::path(
    delete,
    path = "/api/v2/warehouses/{id}",
    params(
        ("id" = i64, Path)
    ),
    responses(
        (status = 204),
        (status = 404, body = crate::error::ApiErrorResponse),
        (status = 409, body = crate::error::ApiErrorResponse)
    ),
    tag = "warehouses"
)]
pub async fn delete(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<StatusCode, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    if repository::delete(&state.pool, id).await.map_err(|error| {
        db_error::map_sqlx_error(error, DbOperation::Delete, "delete warehouse")
    })? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound)
    }
}
