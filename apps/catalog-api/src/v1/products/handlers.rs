//! Handlers borrow the shared pool from `State`, validate typed input, then
//! await repository work; `?` returns errors through the common HTTP contract.

use super::{
    model::{ProductInput, ProductListQuery, ProductPage, ProductResponse},
    repository,
};
use crate::v1::product_reads::attach_tags as attach_product_tags;
use crate::{
    AppError, AppState,
    common::positive_id,
    db_error::{self, DbOperation},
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
    get,
    path = "/api/v1/products/{id}",
    params(("id" = i64, Path, description = "Product ID")),
    responses(
        (status = 200, description = "Product details", body = ProductResponse),
        (status = 400, description = "Invalid ID", body = crate::error::ApiErrorResponse),
        (status = 404, description = "Product not found", body = crate::error::ApiErrorResponse),
        (status = 500, description = "Internal error", body = crate::error::ApiErrorResponse)
    ),
    operation_id = "getProduct",
    tag = "products"
)]
pub async fn detail(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<Json<ProductResponse>, AppError> {
    let Path(identifier) = path.map_err(AppError::from)?;
    positive_id(identifier)?;
    let row = repository::find_by_id(&state.pool, identifier)
        .await
        .map_err(|error| crate::internal_error("load product", error))?
        .ok_or(AppError::NotFound)?;
    let mut response = ProductResponse::from(row);
    attach_product_tags(&state.pool, std::slice::from_mut(&mut response))
        .await?;
    Ok(Json(response))
}

#[utoipa::path(
    get,
    path = "/api/v1/products",
    params(
        ("page" = Option<u32>, Query, description = "1-based page number"),
        ("per_page" = Option<u32>, Query, description = "Page size, 1 to 150"),
        ("q" = Option<String>, Query, description = "Substring search across name and SKU"),
        ("category_id" = Option<i64>, Query, description = "Filter by category ID"),
        ("status" = Option<crate::products::model::ProductStatus>, Query, description = "Filter by active or inactive")
    ),
    responses(
        (status = 200, description = "Product page", body = ProductPage),
        (status = 400, description = "Invalid query", body = crate::error::ApiErrorResponse),
        (status = 500, description = "Internal error", body = crate::error::ApiErrorResponse)
    ),
    operation_id = "listProducts",
    tag = "products"
)]
pub async fn list(
    State(state): State<AppState>,
    query: Result<Query<ProductListQuery>, QueryRejection>,
) -> Result<Json<ProductPage>, AppError> {
    let Query(query) = query.map_err(AppError::from)?;
    Ok(Json(
        crate::v1::product_reads::list(&state.pool, query).await?,
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/products",
    request_body = ProductInput,
    responses(
        (status = 201, description = "Product created", body = ProductResponse),
        (status = 400, description = "Invalid JSON", body = crate::error::ApiErrorResponse),
        (status = 409, description = "SKU already exists", body = crate::error::ApiErrorResponse),
        (status = 422, description = "Validation or category failure", body = crate::error::ApiErrorResponse),
        (status = 500, description = "Internal error", body = crate::error::ApiErrorResponse)
    ),
    operation_id = "createProduct",
    tag = "products"
)]
pub async fn create(
    State(state): State<AppState>,
    result: Result<Json<ProductInput>, JsonRejection>,
) -> Result<(StatusCode, Json<ProductResponse>), AppError> {
    crate::shared::product_writes::create_product(
        result,
        |category_id, brand_id| {
            validate_references(&state.pool, category_id, brand_id)
        },
        |input| repository::create(&state.pool, input),
        |error, context| {
            db_error::map_sqlx_error(error, DbOperation::Write, context)
        },
    )
    .await
}

async fn validate_references(
    pool: &sqlx::SqlitePool,
    category_id: i64,
    brand_id: Option<i64>,
) -> Result<(), AppError> {
    let category_exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM categories WHERE id = ?)",
    )
    .bind(category_id)
    .fetch_one(pool)
    .await
    .map_err(|error| crate::internal_error("check product category", error))?;
    if !category_exists {
        return Err(AppError::validation_field(
            "category_id",
            "must reference an existing category",
        ));
    }

    if let Some(brand_id) = brand_id {
        let brand_exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM brands WHERE id = ?)",
        )
        .bind(brand_id)
        .fetch_one(pool)
        .await
        .map_err(|error| crate::internal_error("check product brand", error))?;
        if !brand_exists {
            return Err(AppError::validation_field(
                "brand_id",
                "must reference an existing brand",
            ));
        }
    }

    Ok(())
}

#[utoipa::path(
    put,
    path = "/api/v1/products/{id}",
    params(("id" = i64, Path, description = "Product ID")),
    request_body = ProductInput,
    responses(
        (status = 200, description = "Product replaced", body = ProductResponse),
        (status = 400, description = "Invalid request", body = crate::error::ApiErrorResponse),
        (status = 404, description = "Product not found", body = crate::error::ApiErrorResponse),
        (status = 409, description = "SKU already exists", body = crate::error::ApiErrorResponse),
        (status = 422, description = "Validation or category failure", body = crate::error::ApiErrorResponse),
        (status = 500, description = "Internal error", body = crate::error::ApiErrorResponse)
    ),
    operation_id = "updateProduct",
    tag = "products"
)]
pub async fn update(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    result: Result<Json<ProductInput>, JsonRejection>,
) -> Result<Json<ProductResponse>, AppError> {
    let mut response = crate::shared::product_writes::update_product(
        path,
        result,
        |category_id, brand_id| {
            validate_references(&state.pool, category_id, brand_id)
        },
        |identifier, input| repository::update(&state.pool, identifier, input),
        |error, context| {
            db_error::map_sqlx_error(error, DbOperation::Write, context)
        },
    )
    .await?;
    attach_product_tags(&state.pool, std::slice::from_mut(&mut response))
        .await?;
    Ok(Json(response))
}

#[utoipa::path(
    delete,
    path = "/api/v1/products/{id}",
    params(("id" = i64, Path, description = "Product ID")),
    responses(
        (status = 204, description = "Product deleted"),
        (status = 400, description = "Invalid ID", body = crate::error::ApiErrorResponse),
        (status = 404, description = "Product not found", body = crate::error::ApiErrorResponse),
        (status = 500, description = "Internal error", body = crate::error::ApiErrorResponse)
    ),
    operation_id = "deleteProduct",
    tag = "products"
)]
pub async fn delete(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<StatusCode, AppError> {
    let Path(identifier) = path.map_err(AppError::from)?;
    positive_id(identifier)?;
    let deleted =
        repository::delete(&state.pool, identifier)
            .await
            .map_err(|error| {
                db_error::map_sqlx_error(
                    error,
                    DbOperation::Delete,
                    "delete product",
                )
            })?;
    if deleted { Ok(StatusCode::NO_CONTENT) } else { Err(AppError::NotFound) }
}
