//! Chuyển HTTP request thành validated input rồi gọi repository.

//! Axum extractors parse HTTP state, path, query, and JSON into typed values.
//! Fallible extractors use `Result` so rejections share the public `AppError` contract.

use super::model::{CategoryInput, CategoryListQuery, CategoryResponse};
use crate::{AppError, AppState, common::positive_id};
use axum::extract::Query;
use axum::extract::rejection::QueryRejection;
use axum::{
    Json,
    extract::{
        Path, State,
        rejection::{JsonRejection, PathRejection},
    },
    http::StatusCode,
};

#[utoipa::path(
    post,
    path = "/api/v1/categories",
    request_body = CategoryInput,
    responses(
        (status = 201, description = "Category created", body = CategoryResponse),
        (status = 400, description = "Invalid JSON", body = crate::error::ApiErrorResponse),
        (status = 409, description = "Category name already exists", body = crate::error::ApiErrorResponse),
        (status = 422, description = "Validation failed", body = crate::error::ApiErrorResponse),
        (status = 500, description = "Internal error", body = crate::error::ApiErrorResponse)
    ),
    operation_id = "createCategory",
    tag = "categories"
)]
pub async fn create(
    State(state): State<AppState>,
    result: Result<Json<CategoryInput>, JsonRejection>,
) -> Result<(StatusCode, Json<CategoryResponse>), AppError> {
    let Json(input) = result.map_err(AppError::from)?;
    let input = input.validate()?;
    let row = state.category_repository.create(input).await?;
    Ok((StatusCode::CREATED, Json(CategoryResponse::from(row))))
}

#[utoipa::path(
    get,
    path = "/api/v1/categories/{id}",
    params(("id" = i64, Path, description = "Category ID")),
    responses(
        (status = 200, description = "Category details", body = CategoryResponse),
        (status = 400, description = "Invalid ID", body = crate::error::ApiErrorResponse),
        (status = 404, description = "Category not found", body = crate::error::ApiErrorResponse),
        (status = 500, description = "Internal error", body = crate::error::ApiErrorResponse)
    ),
    operation_id = "getCategory",
    tag = "categories"
)]
pub async fn detail(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<Json<CategoryResponse>, AppError> {
    let Path(identifier) = path.map_err(AppError::from)?;
    positive_id(identifier)?;
    let row = state
        .category_repository
        .find_by_id(identifier)
        .await?
        .ok_or(AppError::NotFound)?;
    Ok(Json(CategoryResponse::from(row)))
}

#[utoipa::path(
    get,
    path = "/api/v1/categories",
    params(
        ("page" = Option<u32>, Query, description = "1-based page number"),
        ("per_page" = Option<u32>, Query, description = "Page size, 1 to 150"),
        ("q" = Option<String>, Query, description = "Substring search across name and description")
    ),
    responses(
        (status = 200, description = "Category page", body = super::model::CategoryPage),
        (status = 400, description = "Invalid query", body = crate::error::ApiErrorResponse),
        (status = 500, description = "Internal error", body = crate::error::ApiErrorResponse)
    ),
    operation_id = "listCategories",
    tag = "categories"
)]
pub async fn list(
    State(state): State<AppState>,
    query: Result<Query<CategoryListQuery>, QueryRejection>,
) -> Result<Json<super::model::CategoryPage>, AppError> {
    let Query(query) = query.map_err(AppError::from)?;
    let pagination =
        crate::pagination::Pagination::from_values(query.page, query.per_page)?;
    let search = query.q.map(|value| value.trim().to_owned());
    let search = search.filter(|value| !value.is_empty());
    let (rows, pagination) =
        state.category_repository.list(pagination, search).await?;
    Ok(Json(super::model::CategoryPage {
        data: rows.into_iter().map(CategoryResponse::from).collect(),
        pagination,
    }))
}

#[utoipa::path(
    put,
    path = "/api/v1/categories/{id}",
    params(("id" = i64, Path, description = "Category ID")),
    request_body = CategoryInput,
    responses(
        (status = 200, description = "Category replaced", body = CategoryResponse),
        (status = 400, description = "Invalid request", body = crate::error::ApiErrorResponse),
        (status = 404, description = "Category not found", body = crate::error::ApiErrorResponse),
        (status = 409, description = "Category name already exists", body = crate::error::ApiErrorResponse),
        (status = 422, description = "Validation failed", body = crate::error::ApiErrorResponse),
        (status = 500, description = "Internal error", body = crate::error::ApiErrorResponse)
    ),
    operation_id = "updateCategory",
    tag = "categories"
)]
pub async fn update(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    result: Result<Json<CategoryInput>, JsonRejection>,
) -> Result<Json<CategoryResponse>, AppError> {
    let Path(identifier) = path.map_err(AppError::from)?;
    positive_id(identifier)?;
    let Json(input) = result.map_err(AppError::from)?;
    let input = input.validate()?;
    let row = state
        .category_repository
        .update(identifier, input)
        .await?
        .ok_or(AppError::NotFound)?;
    Ok(Json(CategoryResponse::from(row)))
}

#[utoipa::path(
    delete,
    path = "/api/v1/categories/{id}",
    params(("id" = i64, Path, description = "Category ID")),
    responses(
        (status = 204, description = "Category deleted"),
        (status = 400, description = "Invalid ID", body = crate::error::ApiErrorResponse),
        (status = 404, description = "Category not found", body = crate::error::ApiErrorResponse),
        (status = 409, description = "Category is referenced by a product", body = crate::error::ApiErrorResponse),
        (status = 500, description = "Internal error", body = crate::error::ApiErrorResponse)
    ),
    operation_id = "deleteCategory",
    tag = "categories"
)]
pub async fn delete(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<StatusCode, AppError> {
    let Path(identifier) = path.map_err(AppError::from)?;
    positive_id(identifier)?;
    let deleted = state.category_repository.delete(identifier).await?;
    if deleted { Ok(StatusCode::NO_CONTENT) } else { Err(AppError::NotFound) }
}
