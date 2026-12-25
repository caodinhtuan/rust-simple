//! HTTP handlers for PostgreSQL-backed category CRUD.

use super::{
    model::{
        CategoryInputDto, CategoryListQuery, CategoryPage, CategoryResponse,
    },
    repository,
};
use crate::{
    AppError,
    shared::domain::categories::CategoryRecord,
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
    path = "/api/v2/categories",
    request_body = CategoryInputDto,
    responses(
        (status = 201, body = CategoryResponse),
        (status = 409, body = crate::error::ApiErrorResponse),
        (status = 422, body = crate::error::ApiErrorResponse)
    ),
    tag = "categories"
)]
pub async fn create(
    State(state): State<AppState>,
    result: Result<Json<CategoryInputDto>, JsonRejection>,
) -> Result<(StatusCode, Json<CategoryResponse>), AppError> {
    let Json(input) = result.map_err(AppError::from)?;
    let validated = input.validate()?;
    let row =
        repository::create(&state.pool, validated)
            .await
            .map_err(|error| {
                db_error::map_sqlx_error(
                    error,
                    DbOperation::Write,
                    "create category",
                )
            })?;
    Ok((
        StatusCode::CREATED,
        Json(CategoryResponse::from(CategoryRecord::from(row))),
    ))
}

#[utoipa::path(
    get,
    path = "/api/v2/categories/{id}",
    params(("id" = i64, Path)),
    responses(
        (status = 200, body = CategoryResponse),
        (status = 404, body = crate::error::ApiErrorResponse)
    ),
    tag = "categories"
)]
pub async fn detail(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<Json<CategoryResponse>, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    let row = repository::find_by_id(&state.pool, id)
        .await
        .map_err(|error| crate::internal_error("load category", error))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(CategoryResponse::from(CategoryRecord::from(row))))
}

#[utoipa::path(
    get,
    path = "/api/v2/categories",
    params(CategoryListQuery),
    responses((status = 200, body = CategoryPage)),
    tag = "categories"
)]
pub async fn list(
    State(state): State<AppState>,
    query: Result<Query<CategoryListQuery>, QueryRejection>,
) -> Result<Json<CategoryPage>, AppError> {
    let Query(query) = query.map_err(AppError::from)?;
    let pagination = Pagination::from_values(query.page, query.per_page)?;
    let search = query.q.map(|value| value.trim().to_owned());
    let search = search.filter(|value| !value.is_empty());
    let (rows, total) =
        repository::list(&state.pool, &pagination, search.as_deref())
            .await
            .map_err(|error| crate::internal_error("list categories", error))?;
    Ok(Json(CategoryPage {
        data: rows
            .into_iter()
            .map(|row| CategoryResponse::from(CategoryRecord::from(row)))
            .collect(),
        pagination: pagination.metadata(total),
    }))
}

#[utoipa::path(
    put,
    path = "/api/v2/categories/{id}",
    params(("id" = i64, Path)),
    request_body = CategoryInputDto,
    responses(
        (status = 200, body = CategoryResponse),
        (status = 404, body = crate::error::ApiErrorResponse),
        (status = 409, body = crate::error::ApiErrorResponse),
        (status = 422, body = crate::error::ApiErrorResponse)
    ),
    tag = "categories"
)]
pub async fn update(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    result: Result<Json<CategoryInputDto>, JsonRejection>,
) -> Result<Json<CategoryResponse>, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    let Json(input) = result.map_err(AppError::from)?;
    let row = repository::update(&state.pool, id, input.validate()?)
        .await
        .map_err(|error| {
            db_error::map_sqlx_error(
                error,
                DbOperation::Write,
                "update category",
            )
        })?
        .ok_or(AppError::NotFound)?;
    Ok(Json(CategoryResponse::from(CategoryRecord::from(row))))
}

#[utoipa::path(
    delete,
    path = "/api/v2/categories/{id}",
    params(
        ("id" = i64, Path)
    ),
    responses(
        (status = 204),
        (status = 404, body = crate::error::ApiErrorResponse),
        (status = 409, body = crate::error::ApiErrorResponse)
    ),
    tag = "categories"
)]
pub async fn delete(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<StatusCode, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    let deleted =
        repository::delete(&state.pool, id).await.map_err(|error| {
            db_error::map_sqlx_error(
                error,
                DbOperation::Delete,
                "delete category",
            )
        })?;
    if deleted { Ok(StatusCode::NO_CONTENT) } else { Err(AppError::NotFound) }
}
