//! HTTP handlers for PostgreSQL-backed product CRUD.

use super::{
    model::{ProductInputDto, ProductListQuery, ProductPage, ProductResponse},
    repository,
};
use crate::v2::product_reads::attach_tags;
use crate::{
    AppError,
    shared::validation::positive_id,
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
    path = "/api/v2/products",
    request_body = ProductInputDto,
    responses(
        (status = 201, body = ProductResponse),
        (status = 409, body = crate::error::ApiErrorResponse),
        (status = 422, body = crate::error::ApiErrorResponse)
    ),
    tag = "products"
)]
pub async fn create(
    State(state): State<AppState>,
    result: Result<Json<ProductInputDto>, JsonRejection>,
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

#[utoipa::path(
    get,
    path = "/api/v2/products/{id}",
    params(("id" = i64, Path)),
    responses(
        (status = 200, body = ProductResponse),
        (status = 404, body = crate::error::ApiErrorResponse)
    ),
    tag = "products"
)]
pub async fn detail(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<Json<ProductResponse>, AppError> {
    let id = product_id(path)?;
    let row = repository::find_by_id(&state.pool, id)
        .await
        .map_err(|error| crate::internal_error("load product", error))?
        .ok_or(AppError::NotFound)?;
    let mut response = ProductResponse::from(row);
    attach_tags(&state.pool, std::slice::from_mut(&mut response)).await?;
    Ok(Json(response))
}

#[utoipa::path(
    get,
    path = "/api/v2/products",
    params(ProductListQuery),
    responses((status = 200, body = ProductPage)),
    tag = "products"
)]
pub async fn list(
    State(state): State<AppState>,
    query: Result<Query<ProductListQuery>, QueryRejection>,
) -> Result<Json<ProductPage>, AppError> {
    let Query(query) = query.map_err(AppError::from)?;
    Ok(Json(
        crate::v2::product_reads::list(&state.pool, query).await?,
    ))
}

#[utoipa::path(
    put,
    path = "/api/v2/products/{id}",
    params(
        ("id" = i64, Path)
    ),
    request_body = ProductInputDto,
    responses(
        (status = 200, body = ProductResponse),
        (status = 404, body = crate::error::ApiErrorResponse),
        (status = 409, body = crate::error::ApiErrorResponse),
        (status = 422, body = crate::error::ApiErrorResponse)
    ),
    tag = "products"
)]
pub async fn update(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    result: Result<Json<ProductInputDto>, JsonRejection>,
) -> Result<Json<ProductResponse>, AppError> {
    let mut response = crate::shared::product_writes::update_product(
        path,
        result,
        |category_id, brand_id| {
            validate_references(&state.pool, category_id, brand_id)
        },
        |id, input| repository::update(&state.pool, id, input),
        |error, context| {
            db_error::map_sqlx_error(error, DbOperation::Write, context)
        },
    )
    .await?;
    attach_tags(&state.pool, std::slice::from_mut(&mut response)).await?;
    Ok(Json(response))
}

#[utoipa::path(
    delete,
    path = "/api/v2/products/{id}",
    params(("id" = i64, Path)),
    responses(
        (status = 204),
        (status = 404, body = crate::error::ApiErrorResponse),
        (status = 409, body = crate::error::ApiErrorResponse)
    ),
    tag = "products"
)]
pub async fn delete(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<StatusCode, AppError> {
    let id = product_id(path)?;
    let deleted =
        repository::delete(&state.pool, id).await.map_err(|error| {
            db_error::map_sqlx_error(
                error,
                DbOperation::Delete,
                "delete product",
            )
        })?;
    if deleted { Ok(StatusCode::NO_CONTENT) } else { Err(AppError::NotFound) }
}

fn product_id(path: Result<Path<i64>, PathRejection>) -> Result<i64, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    Ok(id)
}

async fn validate_references(
    pool: &sqlx::PgPool,
    category_id: i64,
    brand_id: Option<i64>,
) -> Result<(), AppError> {
    let (category_exists, brand_exists) =
        repository::references_exist(pool, category_id, brand_id)
            .await
            .map_err(|error| {
                crate::internal_error("check product references", error)
            })?;
    if !category_exists {
        return Err(AppError::validation_field(
            "category_id",
            "must reference an existing category",
        ));
    }
    if !brand_exists {
        return Err(AppError::validation_field(
            "brand_id",
            "must reference an existing brand",
        ));
    }
    Ok(())
}
