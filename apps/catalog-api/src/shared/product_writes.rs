//! Shared product create/update orchestration for SQLite and PostgreSQL.

use crate::shared::{
    domain::products::{ProductInput, ValidatedProduct},
    models::products::{ProductResponse, ProductRow},
};
use crate::{AppError, shared::validation::positive_id};
use axum::{
    Json,
    extract::{
        Path,
        rejection::{JsonRejection, PathRejection},
    },
    http::StatusCode,
};
use std::future::Future;

pub(crate) async fn create_product<
    Validate,
    ValidateFuture,
    Create,
    CreateFuture,
    MapError,
>(
    result: Result<Json<ProductInput>, JsonRejection>,
    validate_references: Validate,
    create_row: Create,
    map_write_error: MapError,
) -> Result<(StatusCode, Json<ProductResponse>), AppError>
where
    Validate: FnOnce(i64, Option<i64>) -> ValidateFuture,
    ValidateFuture: Future<Output = Result<(), AppError>>,
    Create: FnOnce(ValidatedProduct) -> CreateFuture,
    CreateFuture: Future<Output = Result<ProductRow, sqlx::Error>>,
    MapError: FnOnce(sqlx::Error, &'static str) -> AppError,
{
    let input = validated_product(result, validate_references).await?;
    let row = create_row(input)
        .await
        .map_err(|error| map_write_error(error, "create product"))?;

    Ok((StatusCode::CREATED, Json(ProductResponse::from(row))))
}

pub(crate) async fn update_product<
    Validate,
    ValidateFuture,
    Update,
    UpdateFuture,
    MapError,
>(
    path: Result<Path<i64>, PathRejection>,
    result: Result<Json<ProductInput>, JsonRejection>,
    validate_references: Validate,
    update_row: Update,
    map_write_error: MapError,
) -> Result<ProductResponse, AppError>
where
    Validate: FnOnce(i64, Option<i64>) -> ValidateFuture,
    ValidateFuture: Future<Output = Result<(), AppError>>,
    Update: FnOnce(i64, ValidatedProduct) -> UpdateFuture,
    UpdateFuture: Future<Output = Result<Option<ProductRow>, sqlx::Error>>,
    MapError: FnOnce(sqlx::Error, &'static str) -> AppError,
{
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;

    let input = validated_product(result, validate_references).await?;
    let row = update_row(id, input)
        .await
        .map_err(|error| map_write_error(error, "update product"))?
        .ok_or(AppError::NotFound)?;

    Ok(ProductResponse::from(row))
}

async fn validated_product<Validate, ValidateFuture>(
    result: Result<Json<ProductInput>, JsonRejection>,
    validate_references: Validate,
) -> Result<ValidatedProduct, AppError>
where
    Validate: FnOnce(i64, Option<i64>) -> ValidateFuture,
    ValidateFuture: Future<Output = Result<(), AppError>>,
{
    let Json(input) = result.map_err(AppError::from)?;
    let input = input.validate()?;
    validate_references(input.category_id, input.brand_id).await?;
    Ok(input)
}
