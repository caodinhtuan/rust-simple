//! Shared request parsing for product-tag replacement endpoints.

use crate::{AppError, shared::domain::named_entities::ReplaceTags};
use axum::{
    Json,
    extract::{
        Path,
        rejection::{JsonRejection, PathRejection},
    },
};

pub(crate) fn parse_replacement(
    path: Result<Path<i64>, PathRejection>,
    body: Result<Json<ReplaceTags>, JsonRejection>,
) -> Result<(i64, ReplaceTags), AppError> {
    let Path(product_id) = path.map_err(AppError::from)?;
    let Json(input) = body.map_err(AppError::from)?;
    crate::shared::validation::positive_id(product_id)?;
    input.validate()?;
    Ok((product_id, input))
}
